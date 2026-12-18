//! Headless, hardware-free proof that the **shipped run loop** refreshes the
//! e-ink panel sparingly — driving the real `dap_core::firmware::step` (the one
//! loop `board-h7a3` runs) over simulated playback and asserting on the refresh
//! calls `SimDisplay` counts.
//!
//! `dap_core::display::refresh`'s own unit tests prove the *policy* in
//! isolation; these prove the *wiring*. The distinction matters here, because
//! the bug this guards against was entirely in the wiring: the policy didn't
//! exist, and `App::render` called `full_refresh()` unconditionally while
//! `firmware::step` called `render` every second. On this panel a full refresh
//! is 3 s at ~34 mA, so the shipped loop asked for a continuous panel flash —
//! and no test noticed, because every test asserted `render().is_ok()` rather
//! than what it cost.

use std::path::{Path, PathBuf};

use embedded_graphics::prelude::*;

use dap_core::app::{App, AppConfig};
use dap_core::display::refresh::{
    RefreshAction, MAX_PARTIALS_BEFORE_FULL, MIN_PARTIAL_INTERVAL_MS,
};
use dap_core::firmware;
use dap_core::ports::InputEvent;
use dap_sim::{
    sac_scratch, BatteryKeyframe, SimBattery, SimControls, SimDisplay, SimSink, SimStorage,
};

const PRELOAD: usize = 0;

/// Simulated run length and tick rate. Ten minutes at 20 ms/tick crosses many
/// `RENDER_PERIOD_MS` boundaries, so what's measured is the loop's steady-state
/// refresh appetite rather than a start-up transient.
const RUN_MS: u64 = 10 * 60 * 1_000;
const TICK_MS: u64 = 20;

fn tone_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../soul-audio-core/testdata/tone.wav")
}

fn antiphase_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../soul-audio-core/testdata/antiphase.wav")
}

type Dap = App<SimSink, SimStorage, Box<[i32]>, SimBattery, SimControls, SimDisplay, PRELOAD>;

fn app_with(controls: SimControls) -> Dap {
    let mut app: Dap = App::new(
        SimSink::new(),
        SimStorage::new([tone_path(), antiphase_path()]),
        SimBattery::new([BatteryKeyframe::new(0, 823, 2_500, false)]),
        controls,
        SimDisplay::new(),
        AppConfig::default(),
        sac_scratch,
    );
    app.set_queue(2, 0);
    app
}

/// Generous worker stack — same reason as every other dap-sim headless test:
/// `Deck`/`Engine` embed `AnyDecoder` by value across several unoptimized debug
/// frames inside `AudioPlayer::pump`.
fn on_worker(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(f)
        .expect("spawn worker thread")
        .join()
        .expect("worker thread panicked");
}

#[test]
fn the_shipped_run_loop_never_flashes_the_panel_per_tick() {
    on_worker(run_loop_scenario);
}

fn run_loop_scenario() {
    let mut app = app_with(SimControls::new([(0, InputEvent::Press)]));

    let mut last_render_ms: Option<u64> = None;
    let mut steps = 0u64;
    let mut now_ms = 0;
    while now_ms < RUN_MS {
        let outcome = firmware::step(
            &mut app,
            now_ms,
            &mut last_render_ms,
            &dap_core::library::FixtureLibrary,
        );
        if let Some(result) = outcome.render {
            result.expect("SimDisplay must never fail a refresh");
        }
        steps += 1;
        now_ms += TICK_MS;
    }

    let d = app.display();
    let fulls = u64::from(d.full_refresh_count());
    let partials = u64::from(d.partial_refresh_count());
    let minutes = RUN_MS / 60_000;

    println!("{steps} steps over {minutes} min: {fulls} full + {partials} partial refreshes");

    // --- the regression this file exists for -----------------------------
    //
    // The old loop ran one FULL refresh per render, and rendered every second:
    // ~600 full-panel flashes over ten minutes, each a 3 s / ~34 mA waveform.
    // Pin an order-of-magnitude bound rather than an exact count, so the gate
    // survives cadence tuning but not a return to flash-per-tick.
    let old_behaviour_fulls = RUN_MS / 1_000;
    assert!(
        fulls * 20 < old_behaviour_fulls,
        "{fulls} full refreshes over {minutes} min — the old always-full-every-second \
         behaviour would have been ~{old_behaviour_fulls}, and the policy must stay far \
         below it"
    );

    // No refresh may happen more often than the throttle allows, plus slack for
    // content changes (a track change bypasses the throttle by design, and this
    // scenario has two tracks plus the boot frame).
    let throttle_ceiling = RUN_MS / MIN_PARTIAL_INTERVAL_MS + 8;
    let total = fulls + partials;
    assert!(
        total <= throttle_ceiling,
        "{total} refreshes over {minutes} min exceeds the {throttle_ceiling} the \
         {MIN_PARTIAL_INTERVAL_MS} ms throttle should allow (plus content-change slack)"
    );

    // The ghosting contract, observed end-to-end.
    assert!(
        partials <= fulls * u64::from(MAX_PARTIALS_BEFORE_FULL),
        "{partials} partials against {fulls} fulls exceeds the {MAX_PARTIALS_BEFORE_FULL}:1 \
         ghosting bound"
    );

    // The panel really was driven: a policy that never refreshes at all would
    // satisfy every bound above. Only the boot frame and the track changes are
    // guaranteed here — dap-sim's audio fixtures are short clips (a few seconds
    // each), so playback ends early in this ten-minute window and the progress
    // readout stops advancing. That is why the *partial* path is asserted
    // deterministically in the next test rather than inferred from this one.
    assert!(
        fulls >= 1,
        "the first frame must have been committed to a blank panel"
    );
    assert!(
        last_render_ms.is_some(),
        "firmware::step never rendered at all over {steps} steps"
    );
    // (That the redraw cadence never outpaces the commit throttle is a
    // compile-time const gate in dap-arch-tests' `seams.rs`, not an assertion
    // here — both operands are constants.)
}

/// The partial-refresh path, end to end and deterministically: a **minor**
/// change (the volume readout moving) must commit as a `partial_refresh` of the
/// dirty rectangle — never as a full-panel flash — and must respect the
/// throttle. This is the "no full refresh on a 1-field change" property the
/// enforcement roster asks for, asserted against the real `App` + `SimDisplay`
/// wiring rather than against the policy in isolation.
#[test]
fn a_minor_change_commits_as_a_partial_refresh_not_a_full_one() {
    on_worker(minor_change_scenario);
}

fn minor_change_scenario() {
    let mut app = app_with(SimControls::new([(0, InputEvent::Press)]));

    // Warm up until playback is established. This matters: the FIRST tick
    // auto-loads track 0, which changes the title from "No Track" to "Track 1"
    // — a content change, correctly a full refresh. The interesting case is a
    // frame that differs from the panel's in a minor field ONLY, so the title
    // and transport state have to settle first.
    for i in 0..60u64 {
        app.tick(i);
    }
    let baseline_track = app.player().current();
    assert!(
        baseline_track.is_some(),
        "the scripted Press must have started playback"
    );

    // Baseline: commit the settled frame. (Full because the panel is blank.)
    assert_eq!(
        app.render(0, &dap_core::library::FixtureLibrary)
            .expect("render must succeed"),
        RefreshAction::Full,
        "the first frame must be committed fully — there is no prior image"
    );
    assert_eq!(app.display().full_refresh_count(), 1);
    assert_eq!(app.display().partial_refresh_count(), 0);

    // An identical frame, past the throttle, must still commit nothing.
    assert_eq!(
        app.render(MIN_PARTIAL_INTERVAL_MS, &dap_core::library::FixtureLibrary)
            .expect("render"),
        RefreshAction::None,
        "nothing changed, so nothing may be pushed"
    );

    // Now advance playback until the elapsed readout moves — one whole second
    // of decoded audio, the canonical "1-field change". `pump` decodes a fixed
    // block per tick, so this is a bounded loop; the guard keeps the test
    // honest if a fixture ever ends mid-way and swaps tracks (which would be a
    // content change, not the case under test).
    let mut action = RefreshAction::None;
    let mut ticks = 0u64;
    while ticks < 1_000 {
        app.tick(ticks);
        ticks += 1;
        assert_eq!(
            app.player().current(),
            baseline_track,
            "the track must not change during this scenario — that would be a content \
             change, not the 1-field change under test (fixture too short?)"
        );
        action = app
            .render(
                MIN_PARTIAL_INTERVAL_MS * 2,
                &dap_core::library::FixtureLibrary,
            )
            .expect("render must succeed");
        if action != RefreshAction::None {
            break;
        }
    }

    // **The roster's property**: that 1-field change committed as a partial
    // refresh, and cost no full-panel flash.
    assert!(
        matches!(action, RefreshAction::Partial(_)),
        "the elapsed readout advancing must commit as a partial refresh, got {action:?} \
         after {ticks} ticks"
    );
    assert_eq!(
        app.display().full_refresh_count(),
        1,
        "a 1-field change must NOT cost a full-panel flash"
    );
    assert_eq!(app.display().partial_refresh_count(), 1);

    // And the driver was handed a real area to push.
    let area = app
        .display()
        .last_partial_refresh_area()
        .expect("partial_refresh must have recorded its area");
    assert!(
        area.size.width > 0 && area.size.height > 0,
        "the partial-refresh area must be non-empty, got {area:?}"
    );

    // Re-rendering an unchanged frame costs nothing at all, however long we wait.
    assert_eq!(
        app.render(
            MIN_PARTIAL_INTERVAL_MS * 10,
            &dap_core::library::FixtureLibrary
        )
        .expect("render must succeed"),
        RefreshAction::None,
        "an identical frame must never be re-committed"
    );
    assert_eq!(app.display().full_refresh_count(), 1);
    assert_eq!(app.display().partial_refresh_count(), 1);
}

// --- the ghosting bound, end to end -------------------------------------
//
// `display::refresh`'s own unit tests
// (`ghosting_stays_bounded_and_a_full_refresh_clears_it`,
// `a_minor_change_never_triggers_a_full_refresh`) already prove
// `MAX_PARTIALS_BEFORE_FULL` against `RefreshDecider` in isolation. The two
// tests below prove the same property through the real `App` wiring: that
// `App::render` actually threads `MAX_PARTIALS_BEFORE_FULL` consecutive
// minor changes into `SimDisplay::partial_refresh` calls, and the next one
// into a real `full_refresh`.
//
// That needs `MAX_PARTIALS_BEFORE_FULL` (10) consecutive whole-second
// elapsed-time changes with no track boundary in between (a track change is
// a **content** change, which would fully refresh immediately and reset the
// accumulator -- not the minor-change chain under test). Every fixture under
// `soul-audio-core/testdata` is 2-4 s long, nowhere near enough. Rather than
// add a new checked-in multi-minute fixture, this synthesizes one.

/// A minimal, valid mono 16-bit PCM WAV -- all silence, long enough that
/// `MAX_PARTIALS_BEFORE_FULL + 1` consecutive whole-second elapsed-time
/// changes can be observed without ever reaching the track's end -- written
/// to a fresh temp file (real decode needs a real file; `SimStorage` only
/// opens paths) and returned as a path `SimStorage` can open.
fn long_silence_wav_path() -> PathBuf {
    const SAMPLE_RATE: u32 = 8_000;
    /// Generous relative to what the scenario below actually consumes (a
    /// couple of real seconds per minor change, times 11 changes) -- the
    /// margin matters more than the file size for a temp fixture.
    const SECONDS: u32 = 600;

    let channels: u16 = 1;
    let bits: u16 = 16;
    let block_align = channels * (bits / 8);
    let frames = SAMPLE_RATE * SECONDS;
    let data_size = frames * u32::from(block_align);

    let mut bytes = Vec::with_capacity(44 + data_size as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_size).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    let byte_rate = SAMPLE_RATE * u32::from(block_align);
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&bits.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_size.to_le_bytes());
    bytes.resize(bytes.len() + data_size as usize, 0);

    let path = std::env::temp_dir().join(format!(
        "refresh_policy_headless_long_silence_{}_{:?}.wav",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&path, &bytes).expect("write synthetic long-silence WAV fixture");
    path
}

/// Build an `App` over one long synthetic silent track at `path` (see
/// [`long_silence_wav_path`]) -- for the ghosting-bound scenario below, which
/// needs many consecutive minor changes with no track boundary.
fn app_with_long_track(controls: SimControls, path: &Path) -> Dap {
    let mut app: Dap = App::new(
        SimSink::new(),
        SimStorage::new([path]),
        SimBattery::new([BatteryKeyframe::new(0, 823, 2_500, false)]),
        controls,
        SimDisplay::new(),
        AppConfig::default(),
        sac_scratch,
    );
    app.set_queue(1, 0);
    app
}

/// Spacing between consecutive `render` calls below -- past
/// `MIN_PARTIAL_INTERVAL_MS` so every minor change the throttle allows is
/// actually attempted rather than skipped for arriving too soon.
const RENDER_GAP_MS: u64 = MIN_PARTIAL_INTERVAL_MS * 2;

/// Tick `app` forward (on a monotonic `clock_ms`, separate from the
/// `render_at` timestamp handed to `render`) until a render at `render_at`
/// reports something other than [`RefreshAction::None`], or the budget runs
/// out. Asserts the track never changes underneath this loop -- that would
/// be a content change, not the minor-change chain under test.
fn tick_until_rendered(
    app: &mut Dap,
    clock_ms: &mut u64,
    render_at: u64,
    baseline_track: Option<usize>,
) -> RefreshAction {
    let mut action = RefreshAction::None;
    for _ in 0..5_000u32 {
        *clock_ms += 1;
        app.tick(*clock_ms);
        assert_eq!(
            app.player().current(),
            baseline_track,
            "the track must not change during this scenario -- that would be a \
             content change, not the minor-change chain under test (synthetic \
             fixture too short?)"
        );
        action = app
            .render(render_at, &dap_core::library::FixtureLibrary)
            .expect("render must succeed");
        if action != RefreshAction::None {
            break;
        }
    }
    action
}

/// **The roster's ghosting-bound property, proven end to end**: exactly
/// `MAX_PARTIALS_BEFORE_FULL` consecutive minor changes must each commit as a
/// partial refresh, and the next one after that must force a full refresh --
/// clearing the ghosting budget for the next cycle -- all observed through
/// `SimDisplay`'s own counters rather than `RefreshDecider`'s internal state.
#[ignore = "slow (~146s): drives the real decode path ~2000 pumps to reach N=10 \
partials-then-full. The full-every-N policy is proven fast by dap_core::display::refresh \
unit tests + the cheap wiring tests in this file; run on demand with `cargo test -- --ignored`."]
#[test]
fn full_refresh_forced_after_max_partials() {
    on_worker(full_refresh_forced_after_max_partials_scenario);
}

fn full_refresh_forced_after_max_partials_scenario() {
    let wav_path = long_silence_wav_path();
    let mut app = app_with_long_track(SimControls::new([(0, InputEvent::Press)]), &wav_path);

    let mut clock_ms = 0u64;
    for _ in 0..60u64 {
        clock_ms += 1;
        app.tick(clock_ms);
    }
    let baseline_track = app.player().current();
    assert!(
        baseline_track.is_some(),
        "the scripted Press must have started playback"
    );

    // Baseline: the first-ever render is always full -- there is no prior
    // image to partially update.
    assert_eq!(
        app.render(0, &dap_core::library::FixtureLibrary)
            .expect("render must succeed"),
        RefreshAction::Full,
        "the first frame must be committed fully"
    );
    assert_eq!(app.display().full_refresh_count(), 1);
    assert_eq!(app.display().partial_refresh_count(), 0);

    let mut render_at = 0u64;
    for n in 1..=MAX_PARTIALS_BEFORE_FULL {
        render_at += RENDER_GAP_MS;
        let action = tick_until_rendered(&mut app, &mut clock_ms, render_at, baseline_track);
        assert!(
            matches!(action, RefreshAction::Partial(_)),
            "minor change #{n} must commit as a partial refresh, got {action:?}"
        );
        assert_eq!(
            app.display().full_refresh_count(),
            1,
            "minor change #{n} must not have cost a full-panel flash"
        );
        assert_eq!(app.display().partial_refresh_count(), n);
    }

    // The (N+1)th minor change: the ghosting budget (`MAX_PARTIALS_BEFORE_FULL`)
    // is spent, so this one must force a full refresh -- and the partial
    // counter must stay exactly where it was, since this refresh was full.
    render_at += RENDER_GAP_MS;
    let action = tick_until_rendered(&mut app, &mut clock_ms, render_at, baseline_track);
    assert_eq!(
        action,
        RefreshAction::Full,
        "the {}th minor change must force a full refresh once the ghosting budget \
         is spent, got {action:?}",
        MAX_PARTIALS_BEFORE_FULL + 1
    );
    assert_eq!(app.display().full_refresh_count(), 2);
    assert_eq!(
        app.display().partial_refresh_count(),
        MAX_PARTIALS_BEFORE_FULL,
        "the partial count must not move -- this refresh was full, not partial"
    );

    // Best-effort cleanup of the synthetic fixture -- drop `app` first so its
    // open file handle (if any) is released before the removal, matching
    // `dap-sim`'s own `save_png_round_trips_black_and_white` test's convention.
    drop(app);
    let _ = std::fs::remove_file(&wav_path);
}

/// The dirty rectangle a [`RefreshAction::Partial`] carries must be exactly
/// what reaches [`dap_sim::SimDisplay::partial_refresh`] -- the thing a real
/// driver would actually push to the panel -- and it must lie within the
/// panel's own bounds (a partial-refresh request outside the panel is
/// nonsensical for any driver to act on).
#[test]
fn dirty_rect_maps_to_partial_area() {
    on_worker(dirty_rect_maps_to_partial_area_scenario);
}

fn dirty_rect_maps_to_partial_area_scenario() {
    let mut app = app_with(SimControls::new([(0, InputEvent::Press)]));

    let mut clock_ms = 0u64;
    for _ in 0..60u64 {
        clock_ms += 1;
        app.tick(clock_ms);
    }
    let baseline_track = app.player().current();
    assert!(
        baseline_track.is_some(),
        "the scripted Press must have started playback"
    );

    assert_eq!(
        app.render(0, &dap_core::library::FixtureLibrary)
            .expect("render must succeed"),
        RefreshAction::Full,
        "the first frame must be committed fully"
    );

    let action = tick_until_rendered(
        &mut app,
        &mut clock_ms,
        MIN_PARTIAL_INTERVAL_MS * 2,
        baseline_track,
    );
    let RefreshAction::Partial(area) = action else {
        panic!("the elapsed readout advancing must commit as a partial refresh, got {action:?}");
    };

    assert_eq!(
        app.display().last_partial_refresh_area(),
        Some(area),
        "the area RefreshAction::Partial carries must be exactly what SimDisplay \
         recorded"
    );
    assert!(
        area.size.width > 0 && area.size.height > 0,
        "the partial-refresh area must be non-empty, got {area:?}"
    );

    let panel = app.display().bounding_box();
    assert_eq!(
        area.intersection(&panel),
        area,
        "the partial-refresh area {area:?} must lie entirely within the panel \
         bounds {panel:?}"
    );
}

/// Navigating a list (moving the selection) must refresh **immediately** as a
/// partial: a cursor move is an interactive change, so it bypasses the
/// passive-update throttle. Proven end-to-end through the real `SimDisplay`
/// (which, unlike the stub, consumes the pixel stream so the dirty tracker yields
/// a region) — the responsiveness half of "scroll the library".
#[test]
fn navigating_a_list_commits_an_immediate_partial() {
    on_worker(navigating_a_list_scenario);
}

fn navigating_a_list_scenario() {
    // The scripted press is parked at `u64::MAX` so it never fires — this test
    // drives the cursor directly via `move_selection`, not through input.
    let mut app = app_with(SimControls::new([(u64::MAX, InputEvent::Press)]));
    let lib = dap_core::library::FixtureLibrary;

    // Warm up so the track title settles (the opening tick auto-loads track 0),
    // then land on the Albums list.
    app.tick(0);
    app.set_screen(dap_core::nav::Screen::Albums);

    // Baseline: the first render on this screen is a full commit.
    assert_eq!(
        app.render(100, &lib).expect("render must succeed"),
        RefreshAction::Full,
        "the first frame on a screen is committed fully"
    );
    assert_eq!(app.ui_count(), 7, "FixtureLibrary has 7 albums");

    // Move the selection, then render well inside the 10 s throttle window: it must
    // STILL commit, as a flash-free partial, because navigation is interactive.
    assert!(app.move_selection(1, false), "the cursor must advance");
    let action = app.render(200, &lib).expect("render must succeed");
    assert!(
        matches!(action, RefreshAction::Partial(_)),
        "a navigation step must commit immediately as a partial, got {action:?}"
    );

    // Nothing moved since, so the identical frame is not re-committed.
    assert_eq!(
        app.render(300, &lib).expect("render must succeed"),
        RefreshAction::None,
        "an unchanged frame must not be re-committed"
    );
}
