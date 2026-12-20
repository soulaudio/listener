//! `App` — the board-agnostic input/power/audio coordinator.
//!
//! Pure wiring, like [`crate::audio::AudioPlayer`]: every real decision
//! (what a decoded block sounds like, how low a battery has to get before
//! it's "critical") lives in `soul-audio-engine`/`soul-audio-core` and
//! [`crate::power::PowerService`]. `App` owns one [`AudioPlayer`], one
//! [`PowerService`], and the board's [`Power`]/[`Controls`] adapters, and
//! drives all three from a single [`App::tick`] call per scheduler period.
//!
//! ## Input mapping (PROVISIONAL)
//! [`App::map_input`] is a placeholder standing in until the real UI lands
//! (a volume HUD, menu navigation, etc. will all want a say in what a given
//! [`InputEvent`] means — a rotate during a menu is "move the selection",
//! not "change volume"). For now every event maps straight to transport,
//! unconditionally:
//! - [`InputEvent::Press`] → toggle play/pause.
//! - [`InputEvent::Rotate(n)`] → raise (`n > 0`) or lower (`n < 0`) volume
//!   by `n * AppConfig::volume_step`, clamped to `0.0..=1.0`.
//! - [`InputEvent::LongPress`] → skip to the next track.

use core::fmt::Write as _;

use heapless::String;
use soul_audio_core::{BufSource, DeckState, Progress, Quality, Sink};

use eink_ui::refresh::DirtyTracker;

use crate::audio::AudioPlayer;
use crate::display::refresh::{FrameChange, RefreshAction, RefreshDecider};
use crate::display::{Display, DisplayError};
use crate::doctor::SystemHealth;
use crate::library::{Axis, Library};
use crate::nav::Screen;
use crate::obs::{Health, HealthCheck};
use crate::ports::{Controls, InputEvent, Power, Storage};
use crate::power::{PowerConfig, PowerEvent, PowerService};
use crate::screens::browse::{self, BrowseView};
use crate::screens::grid::{self, GridView};
use crate::screens::home::{self, HomeView};
use crate::screens::now_playing::{self, NowPlayingView};
use crate::screens::settings;

/// Rows visible in a browse/grid window — what the scroll offset is computed
/// against. Matches `screens::browse::WINDOW` / `screens::grid::WINDOW`.
const LIST_WINDOW: usize = 8;

/// The scroll offset that keeps `cursor` visible given the current `scroll`, a
/// `window` of visible rows, and the total `count`. The window stays put while the
/// cursor moves inside it, shifts by the minimum to re-include the cursor when it
/// crosses an edge, and never leaves a trailing gap of empty rows past the end.
fn scroll_to_show(cursor: usize, scroll: usize, window: usize, count: usize) -> usize {
    if count == 0 || window == 0 {
        return 0;
    }
    let mut s = scroll;
    if cursor < s {
        s = cursor;
    } else if cursor >= s + window {
        s = cursor + 1 - window;
    }
    s.min(count.saturating_sub(window))
}

/// The library [`Axis`] a browse/grid root screen lists. `active_tab` collapses
/// detail sub-routes first, so only the five roots reach here (anything else reads
/// as Albums).
fn axis_for_tab(tab: Screen) -> Axis {
    match tab {
        Screen::Tracks => Axis::Songs,
        Screen::Artists => Axis::Artists,
        Screen::Playlists => Axis::Playlists,
        Screen::Genres => Axis::Genres,
        _ => Axis::Albums,
    }
}

/// How many items the cursor navigates on the screen currently showing: the axis
/// row count for a browse/grid root, the fixed nav-row count for Home, and 0 for
/// the non-list screens (Now-Playing transport, static Settings).
fn screen_item_count(screen: Screen, library: &dyn Library) -> usize {
    match screen.active_tab() {
        Screen::Home => Axis::ALL.len(),
        Screen::NowPlaying | Screen::Settings => 0,
        tab => library.count(axis_for_tab(tab)),
    }
}

/// How many action icons the header toolbar shows on `screen` — the full
/// Grid/Sort/Search/Shuffle set on Albums (browse) and Artists/Genres (grid), the
/// Grid-dropped set on Tracks/Playlists (browse), and none on the toolbar-less
/// screens (Home, Now-Playing, Settings). Mirrors the slicing in `browse`/`grid`.
fn header_icon_count(screen: Screen) -> usize {
    match screen.active_tab() {
        Screen::Albums | Screen::Artists | Screen::Genres => 4,
        Screen::Tracks | Screen::Playlists => 3,
        _ => 0,
    }
}

/// Tuning knobs for [`App::new`]: the deck's resample quality, the owned
/// [`PowerService`]'s thresholds, and the provisional volume-per-detent
/// step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppConfig {
    /// Resampler quality tier, forwarded to `AudioPlayer::new`.
    pub quality: Quality,
    /// Thresholds/tuning for the owned `PowerService`.
    pub power: PowerConfig,
    /// Volume change applied per `Rotate` detent (e.g. `0.05` == 5% per
    /// detent), clamped into `0.0..=1.0` — see the module's PROVISIONAL
    /// input mapping.
    pub volume_step: f32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            quality: Quality::Fast,
            power: PowerConfig::default(),
            volume_step: 0.05,
        }
    }
}

/// What one [`App::tick`] call did: the [`Controls`] events it drained and
/// how it mapped them, which [`PowerEvent`]s fired, and this tick's audio
/// pump result.
///
/// Returned for tests/telemetry — a driver doesn't need to inspect this to
/// function, since every effect is also reflected in `App`'s own accessors
/// (`state()`, `volume()`, `player().current()`, …); it's just convenient
/// for asserting "what happened this tick" without re-deriving it from
/// before/after state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickOutcome {
    /// Number of `Controls::poll()` events drained and handled this tick.
    pub input_events: u8,
    /// A `Press` toggled play/pause this tick.
    pub play_pause_toggled: bool,
    /// Net volume delta applied this tick (sum of every `Rotate`'s
    /// `n * volume_step`, pre-clamp) — `0.0` if no `Rotate` arrived.
    pub volume_delta: f32,
    /// A `LongPress` advanced to the next track this tick.
    pub track_advanced: bool,
    /// The list selection (cursor/scroll) moved this tick — a navigation step.
    /// The run loop treats this as a reason to render promptly (see
    /// [`firmware::step`](crate::firmware::step)); the render then commits it as an
    /// immediate, interactive partial refresh rather than waiting out the throttle.
    pub selection_moved: bool,
    /// [`PowerEvent::LowBattery`] fired this tick (playback was paused in
    /// response).
    pub low_battery: bool,
    /// [`PowerEvent::CriticalShutdown`] fired this tick (playback was
    /// stopped; the power service already requested power-off).
    pub critical_shutdown: bool,
    /// This tick's `AudioPlayer::pump` result: `Ok(progress)`, or `Err(())`
    /// if the pump itself failed (storage/open/decode/sink error) —
    /// swallowed here since `tick` has no `Result` to propagate through.
    /// Transport state still reflects every input/power effect from this
    /// same tick even when the pump errors.
    pub pump: Result<Progress, ()>,
}

/// The board-agnostic input/power/audio coordinator: owns an
/// [`AudioPlayer`], a [`PowerService`], the board's [`Power`]/[`Controls`]
/// adapters, and a [`Display`], and drives the first three from one
/// [`tick`](Self::tick) call per scheduler period (rendering is separate —
/// see [`render`](Self::render)).
pub struct App<
    S: Sink,
    St: Storage,
    Pcm: AsRef<[i32]> + AsMut<[i32]>,
    Pw: Power,
    C: Controls,
    D: Display,
    const PRELOAD: usize,
> {
    player: AudioPlayer<S, St, Pcm, PRELOAD>,
    power_svc: PowerService,
    power: Pw,
    controls: C,
    display: D,
    volume: f32,
    volume_step: f32,
    refresh: RefreshDecider,
    /// Summary of the frame currently **on the panel** — the baseline
    /// [`render`](Self::render) diffs against. Updated only when a refresh is
    /// actually performed (not when the policy skips one), so it always
    /// describes what the user is looking at rather than what was last drawn
    /// into the buffer.
    panel_frame: Option<FrameSummary>,
    /// Current UI screen + list cursor. The full back-history state machine
    /// ([`crate::nav::Nav`]) drives these; stored as two plain fields rather than a
    /// `Nav` by value (a `heapless::Vec` field here HardFaulted the board's render).
    ui_screen: Screen,
    ui_cursor: usize,
    /// First visible row of the browse/grid window — the virtualization scroll
    /// offset. Stateful so the window stays put while the cursor moves inside it and
    /// shifts only when the cursor would leave; kept in sync by
    /// [`move_selection`](Self::move_selection) and re-clamped against the live item
    /// count every [`render`](Self::render).
    ui_scroll: usize,
    /// Item count of the current screen's axis, refreshed each render from the
    /// library. Lets [`move_selection`](Self::move_selection) (which runs in `tick`,
    /// with no library handle) clamp the cursor without re-reading the catalog.
    ui_count: usize,
    /// When the **header toolbar** (not the list) has focus: the focused action-icon
    /// index into the shown set for this screen. `None` = the list has focus. Only
    /// ever `Some` on a screen that has a toolbar (see `header_icon_count`).
    ui_toolbar: Option<usize>,
}

/// The rendered-granularity summary of one frame, for deciding whether the panel
/// needs updating at all.
///
/// Fields are stored **as drawn**, not as held: `volume_pct`/`battery_pct` are
/// the integers `now_playing` actually prints, and `elapsed_s` the whole second
/// it formats. So a volume nudge too small to change the printed percentage —
/// or any sub-second progress — compares equal and costs no refresh, which is
/// the cheapest possible form of the policy.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FrameSummary {
    /// Which screen is showing — a screen switch is a content change (full refresh).
    screen: Screen,
    /// The menu/list cursor — a selection move is a minor change (fast refresh).
    cursor: usize,
    /// The focused header-toolbar icon, or `None` when the list has focus. A
    /// toolbar move is a minor, interactive change (like a cursor move).
    toolbar: Option<usize>,
    title: String<24>,
    elapsed_s: u32,
    volume_pct: u32,
    battery_pct: u16,
    playing: bool,
}

impl FrameSummary {
    /// Classify this frame against the one on the panel — the
    /// [`FrameChange`] the refresh policy consumes.
    ///
    /// The split is "would a user read this as a different screen?":
    /// **content** is the title or the transport state (a new track, play↔pause
    /// — a materially different frame, and the natural moment to clear
    /// ghosting); **minor** is the progress/volume/battery readouts moving
    /// inside an otherwise-identical frame.
    fn change_from(&self, panel: &Self) -> FrameChange {
        FrameChange {
            content: self.screen != panel.screen
                || self.title != panel.title
                || self.playing != panel.playing,
            minor: self.cursor != panel.cursor
                || self.toolbar != panel.toolbar
                || self.elapsed_s != panel.elapsed_s
                || self.volume_pct != panel.volume_pct
                || self.battery_pct != panel.battery_pct,
            // A cursor or toolbar move is user-initiated navigation — the signal the
            // refresh policy uses to commit an immediate (un-throttled) partial so
            // navigation stays responsive. Passive readout ticks leave this false.
            interactive: self.cursor != panel.cursor || self.toolbar != panel.toolbar,
        }
    }
}

impl<
        S: Sink,
        St: Storage,
        Pcm: AsRef<[i32]> + AsMut<[i32]>,
        Pw: Power,
        C: Controls,
        D: Display,
        const PRELOAD: usize,
    > App<S, St, Pcm, Pw, C, D, PRELOAD>
{
    /// Build a coordinator over `sink`/`storage` (→ an [`AudioPlayer`]),
    /// `power` (→ a [`PowerService`]), `controls`, and `display`. `scratch_fn`
    /// is forwarded to `AudioPlayer::new` — see its doc comment for what it
    /// produces and when it's called. The queue starts empty — call
    /// [`set_queue`](Self::set_queue) before the first [`tick`](Self::tick)
    /// that should produce sound. Starting volume is full scale (`1.0`).
    pub fn new(
        sink: S,
        storage: St,
        power: Pw,
        controls: C,
        display: D,
        config: AppConfig,
        scratch_fn: fn() -> Pcm,
    ) -> Self {
        Self {
            player: AudioPlayer::new(sink, storage, config.quality, scratch_fn),
            power_svc: PowerService::new(config.power),
            power,
            controls,
            display,
            volume: 1.0,
            volume_step: config.volume_step,
            refresh: RefreshDecider::new(),
            panel_frame: None,
            // Default landing screen; the board picks its own via `set_screen`.
            ui_screen: Screen::NowPlaying,
            ui_cursor: 0,
            ui_scroll: 0,
            ui_count: 0,
            ui_toolbar: None,
        }
    }

    /// (Re)define the playback queue — forwarded to
    /// `AudioPlayer::set_queue`.
    pub fn set_queue(&mut self, len: usize, start: usize) {
        self.player.set_queue(len, start);
    }

    /// Set the current UI screen, resetting the list cursor to the top. The board
    /// calls this at boot to choose its landing screen (e.g. the Albums list);
    /// navigation/controls drive it afterwards. [`render`](Self::render) routes
    /// whichever screen is current.
    pub fn set_screen(&mut self, screen: Screen) {
        self.ui_screen = screen;
        self.ui_cursor = 0;
        self.ui_scroll = 0;
        self.ui_toolbar = None;
    }

    /// Move the selection by `delta`, keeping the scroll window following it, and
    /// return whether anything moved. Works across two focus zones:
    ///
    /// * **Toolbar** (when [`ui_toolbar`] is `Some`): move between the header action
    ///   icons. `wrap` (a single button) cycles them; without `wrap` (an encoder) it
    ///   clamps, and stepping before the first icon drops focus back to the top of
    ///   the list.
    /// * **List**: move the row cursor, clamped to the axis's item count
    ///   ([`ui_count`], refreshed each render) — or, with `wrap`, cycling the ends.
    ///   Moving up from the top row enters the toolbar when the screen has one.
    ///
    /// Runs in `tick` with no library handle, so it relies on the cached count and
    /// the screen's static icon count.
    pub fn move_selection(&mut self, delta: i32, wrap: bool) -> bool {
        let icons = header_icon_count(self.ui_screen);
        if let Some(idx) = self.ui_toolbar {
            if icons == 0 {
                self.ui_toolbar = None;
                return true;
            }
            if wrap {
                let ni = (idx as i32 + delta).rem_euclid(icons as i32) as usize;
                if ni == idx {
                    return false;
                }
                self.ui_toolbar = Some(ni);
                return true;
            }
            let next = idx as i32 + delta;
            if next < 0 {
                // Before the first icon → back into the list at the top.
                self.ui_toolbar = None;
                self.ui_cursor = 0;
                self.ui_scroll = 0;
                return true;
            }
            let ni = (next as usize).min(icons - 1);
            if ni == idx {
                return false;
            }
            self.ui_toolbar = Some(ni);
            return true;
        }
        // In the list: moving up from the top enters the toolbar (if there is one).
        if delta < 0 && self.ui_cursor == 0 && icons > 0 {
            self.ui_toolbar = Some(0);
            return true;
        }
        let count = self.ui_count;
        if count == 0 {
            return false;
        }
        let n = count as i32;
        let next = if wrap {
            (self.ui_cursor as i32 + delta).rem_euclid(n)
        } else {
            (self.ui_cursor as i32 + delta).clamp(0, n - 1)
        };
        let next = next as usize;
        if next == self.ui_cursor {
            return false;
        }
        self.ui_cursor = next;
        self.ui_scroll = scroll_to_show(next, self.ui_scroll, LIST_WINDOW, count);
        true
    }

    /// Toggle focus between the list and the header toolbar — the single-button way
    /// to reach the action icons (an encoder reaches them by scrolling up past the
    /// top row). A no-op (returns `false`) on a screen with no toolbar.
    pub fn toggle_toolbar(&mut self) -> bool {
        if header_icon_count(self.ui_screen) == 0 {
            return false;
        }
        self.ui_toolbar = if self.ui_toolbar.is_some() {
            None
        } else {
            Some(0)
        };
        true
    }

    /// The current item count of the showing axis (0 until the first render).
    #[must_use]
    pub fn ui_count(&self) -> usize {
        self.ui_count
    }

    /// Drive one scheduler period:
    /// 1. Drain every pending [`Controls`] event and map it to
    ///    transport/volume (see the module's PROVISIONAL mapping).
    /// 2. Poll the [`PowerService`] and act on its events: pause on
    ///    [`PowerEvent::LowBattery`], stop on
    ///    [`PowerEvent::CriticalShutdown`] (the service itself already
    ///    requested power-off for the latter).
    /// 3. Pump the deck one block.
    ///
    /// `now_ms` drives the power service's idle/sleep timing exactly like
    /// [`PowerService::poll`] does. There is no separate `user_active`
    /// input here (PROVISIONAL): this tick treats "at least one `Controls`
    /// event arrived this tick" as the activity signal — a future UI layer
    /// that wants a finer-grained idle definition (e.g. a screen touch with
    /// no wheel motion) can still reach the same `PowerService` directly.
    pub fn tick(&mut self, now_ms: u64) -> TickOutcome {
        let mut outcome = TickOutcome {
            input_events: 0,
            play_pause_toggled: false,
            volume_delta: 0.0,
            track_advanced: false,
            selection_moved: false,
            low_battery: false,
            critical_shutdown: false,
            pump: Ok(Progress::Idle),
        };

        while let Some(event) = self.controls.poll() {
            outcome.input_events = outcome.input_events.saturating_add(1);
            self.map_input(event, &mut outcome);
        }

        let user_active = outcome.input_events > 0;
        let events = self.power_svc.poll(&mut self.power, now_ms, user_active);
        for event in events.iter().copied() {
            match event {
                PowerEvent::LowBattery => {
                    self.player.pause();
                    outcome.low_battery = true;
                }
                PowerEvent::CriticalShutdown => {
                    self.player.stop();
                    outcome.critical_shutdown = true;
                }
                _ => {}
            }
        }

        outcome.pump = self.player.pump().map_err(|_| ());
        outcome
    }

    /// Screen-aware input mapping. On **Now-Playing** the controls are transport
    /// (the old provisional behaviour): rotate = volume, press = play/pause,
    /// long-press = next. On every **list/grid** screen the same events navigate
    /// instead — rotate = move the selection, press = advance it (a single-button
    /// bring-up affordance; the real encoder build gives press a select/drill-in
    /// meaning), long-press = jump to the top. A navigation step sets
    /// [`selection_moved`](TickOutcome::selection_moved) so the loop renders it as
    /// an immediate interactive refresh. One small seam for the real UI to extend.
    fn map_input(&mut self, event: InputEvent, outcome: &mut TickOutcome) {
        let navigating = !matches!(self.ui_screen.active_tab(), Screen::NowPlaying);
        match event {
            InputEvent::Rotate(n) if navigating => {
                if self.move_selection(i32::from(n), false) {
                    outcome.selection_moved = true;
                }
            }
            InputEvent::Rotate(n) => {
                let delta = f32::from(n) * self.volume_step;
                self.volume = (self.volume + delta).clamp(0.0, 1.0);
                self.player.set_volume(self.volume);
                outcome.volume_delta += delta;
            }
            InputEvent::Press if navigating => {
                if self.move_selection(1, true) {
                    outcome.selection_moved = true;
                }
            }
            InputEvent::Press => {
                if self.player.state() == DeckState::Playing {
                    self.player.pause();
                } else {
                    self.player.play();
                }
                outcome.play_pause_toggled = true;
            }
            InputEvent::LongPress if navigating => {
                // Toggle into / out of the header toolbar (single-button access to
                // the action icons; the encoder reaches them by scrolling up).
                if self.toggle_toolbar() {
                    outcome.selection_moved = true;
                }
            }
            InputEvent::LongPress => {
                let _ = self.player.next();
                outcome.track_advanced = true;
            }
        }
    }

    /// Borrow the owned [`AudioPlayer`] (transport/queue queries, sink
    /// access).
    #[must_use]
    pub fn player(&self) -> &AudioPlayer<S, St, Pcm, PRELOAD> {
        &self.player
    }

    /// Mutably borrow the owned [`AudioPlayer`] (e.g. for a driver's own
    /// sink-side controls).
    pub fn player_mut(&mut self) -> &mut AudioPlayer<S, St, Pcm, PRELOAD> {
        &mut self.player
    }

    /// Borrow the owned [`Display`] — e.g. for a test double's own
    /// assertions/dump helpers (a driver has no comparable need: the real
    /// panel has no readback), after a [`render`](Self::render) call.
    #[must_use]
    pub fn display(&self) -> &D {
        &self.display
    }

    /// Smoothed battery state of charge, per-mille (0..=1000) — see
    /// [`PowerService::soc_permille`].
    #[must_use]
    pub fn power_soc(&self) -> u16 {
        self.power_svc.soc_permille()
    }

    /// Current output volume (0.0..=1.0), as tracked by the provisional
    /// `Rotate` mapping (there is no getter on [`Sink`]/the deck to read
    /// this back from — volume is applied one-way at the sink's output
    /// stage).
    #[must_use]
    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Current deck transport state — see `AudioPlayer::state`.
    #[must_use]
    pub fn state(&self) -> DeckState {
        self.player.state()
    }

    /// Render the Now-Playing screen — the only screen Phase 2a has — to the
    /// owned [`Display`], and commit it to the panel **only if the refresh
    /// policy says it's worth it**.
    ///
    /// Builds a [`NowPlayingView`] from the player's and power service's current
    /// state, draws it through an [`eink_ui`] `DirtyTracker` (which measures the
    /// rectangle the draw touched), then asks
    /// [`RefreshDecider`](crate::display::refresh::RefreshDecider) whether that
    /// earns a full refresh, a partial refresh of the dirty region, or nothing —
    /// see `display::refresh`'s module docs for the rules, and the returned
    /// [`RefreshAction`] for what this call actually did.
    ///
    /// # Why this is not just `full_refresh()`
    /// It used to be: every `render` ran a full-panel refresh. On this panel
    /// that waveform takes **3 s**, and `firmware::step` calls `render` on a
    /// timer — so the shipped loop asked for a 3-second flash far more often
    /// than one could complete, at ~34 mA of panel current against the battery
    /// model's budget of a fraction of that. The policy is what makes the
    /// elapsed-time readout affordable: a progress tick is a *partial* refresh
    /// (300 ms, no flash), rate-limited, and a full refresh happens only on a
    /// materially new frame or to clear accumulated ghosting.
    ///
    /// # Draw cost vs refresh cost
    /// This always redraws the frame (layout + widgets into the buffer) even
    /// when the policy then declines to commit it; only the *panel* refresh is
    /// conditional. Callers that want to skip the draw too should gate on
    /// [`firmware::RENDER_PERIOD_MS`](crate::firmware::RENDER_PERIOD_MS), which
    /// `firmware::step` does.
    ///
    /// The track title has no real metadata source yet (no tag reading
    /// exists above [`Storage`] today) — it's a placeholder `"Track N"`
    /// (1-based queue position), or `"No Track"` with nothing loaded.
    ///
    /// # Errors
    /// Whatever [`now_playing::render`] or the chosen
    /// [`EinkRefresh`](crate::display::EinkRefresh) call returns — see
    /// [`DisplayError`].
    pub fn render(
        &mut self,
        now_ms: u64,
        library: &dyn Library,
    ) -> Result<RefreshAction, DisplayError> {
        let screen = self.ui_screen;
        let playing = self.player.state() == DeckState::Playing;
        // Read power before the display is mutably borrowed by the dirty tracker below.
        let battery_permille = self.power_soc();

        // The current track's display title (placeholder until real metadata — #109).
        let mut title: String<24> = String::new();
        match self.player.current() {
            Some(pos) => {
                let _ = write!(title, "Track {}", pos.saturating_add(1));
            }
            None => {
                let _ = title.push_str("No Track");
            }
        }

        // Now-Playing-only readouts; zeroed on every other screen so a progress tick or
        // a battery/volume change doesn't needlessly refresh the menu (which doesn't show
        // them) — keeping the panel still while browsing.
        let (elapsed_s, total_s, volume_pct, battery_pct) = if screen == Screen::NowPlaying {
            let sample_rate = self
                .player
                .decode_info()
                .map(|info| info.decoded.sample_rate);
            let elapsed = frames_to_secs(self.player.position_frames(), sample_rate);
            let total = self
                .player
                .duration_frames()
                .map_or(0, |frames| frames_to_secs(frames, sample_rate));
            let vol = (self.volume.clamp(0.0, 1.0) * 100.0) as u32;
            (elapsed, total, vol, battery_permille / 10)
        } else {
            (0, 0, 0, 0)
        };

        // Refresh the showing axis's item count and keep the cursor + scroll window
        // valid against it (the list may have shrunk, or the screen just changed).
        // Done before the summary and the draw so all three agree on the geometry,
        // and so `move_selection` (which runs in `tick`, with no library) can clamp
        // against this cached `ui_count`.
        self.ui_count = screen_item_count(screen, library);
        if self.ui_count == 0 {
            self.ui_cursor = 0;
            self.ui_scroll = 0;
        } else {
            self.ui_cursor = self.ui_cursor.min(self.ui_count - 1);
            self.ui_scroll =
                scroll_to_show(self.ui_cursor, self.ui_scroll, LIST_WINDOW, self.ui_count);
        }
        // Keep the toolbar focus valid: dropped on a toolbar-less screen, clamped to
        // the icon count otherwise.
        let header_icons = header_icon_count(screen);
        if header_icons == 0 {
            self.ui_toolbar = None;
        } else if let Some(t) = self.ui_toolbar {
            self.ui_toolbar = Some(t.min(header_icons - 1));
        }

        // Summarize at RENDERED granularity (see `FrameSummary`) so a change too small to
        // print doesn't cost a refresh; a screen switch or cursor move is captured too.
        let frame = FrameSummary {
            screen,
            cursor: self.ui_cursor,
            toolbar: self.ui_toolbar,
            title: title.clone(),
            elapsed_s,
            volume_pct,
            battery_pct,
            playing,
        };
        let change = match &self.panel_frame {
            // Nothing on the panel: the decider forces a full refresh anyway,
            // but call it a content change so the two agree.
            None => FrameChange {
                content: true,
                minor: false,
                interactive: false,
            },
            Some(panel) => frame.change_from(panel),
        };

        // Draw the current screen through the dirty tracker to learn the dirty rectangle
        // a partial refresh would need. (Each screen clears the whole frame first, so
        // today that rectangle is the full panel — still a flash-free partial, and the
        // policy is already region-shaped for when per-widget redraw lands.)
        // Wall-clock for the status bar. No RTC is wired yet (tracked on #117), so
        // this is a placeholder until the board supplies real time.
        let clock = "--:--";
        let mut tracker = DirtyTracker::new(&mut self.display);
        // Route the current screen to its renderer. A drilled-in detail sub-route
        // collapses to its parent tab (`active_tab`) — per-entity detail lists are
        // a follow-up, so for now an Album/Artist/… shows its parent axis list.
        match screen.active_tab() {
            Screen::NowPlaying => {
                let view = NowPlayingView {
                    title: &title,
                    // Album/artist/cover await now-playing metadata (#109); empty for now.
                    album: "",
                    artist: "",
                    cover: None,
                    elapsed_s,
                    total_s,
                };
                now_playing::render(&mut tracker, &view)?;
            }
            Screen::Settings => {
                settings::render(&mut tracker)?;
            }
            Screen::Home => {
                // Idle (no track yet) shows the localized "nothing playing" label.
                let track_title: &str = if title.is_empty() {
                    crate::i18n::t(crate::i18n::Msg::NothingPlaying)
                } else {
                    &title
                };
                let view = HomeView {
                    time: clock,
                    battery_permille,
                    playing,
                    track_title,
                    // Album/artist/cover await now-playing metadata (#109).
                    album: "",
                    artist: "",
                    cover: None,
                    // Clamped against the nav-row count above.
                    selected: self.ui_cursor,
                };
                home::render(&mut tracker, &view)?;
            }
            tab => {
                // A browse root (`active_tab` collapsed any detail sub-route to it).
                // The cursor + scroll window were already clamped/followed against
                // this axis's count above, so just hand them to the screen.
                let axis = axis_for_tab(tab);
                if matches!(axis, Axis::Artists | Axis::Genres) {
                    let view = GridView {
                        axis,
                        library,
                        selected: self.ui_cursor,
                        scroll: self.ui_scroll,
                        header_focus: self.ui_toolbar,
                    };
                    grid::render(&mut tracker, &view)?;
                } else {
                    let view = BrowseView {
                        axis,
                        library,
                        selected: self.ui_cursor,
                        scroll: self.ui_scroll,
                        // Albums show a cover thumbnail per row; text-first lists don't.
                        covers: matches!(axis, Axis::Albums),
                        header_focus: self.ui_toolbar,
                    };
                    browse::render(&mut tracker, &view)?;
                }
            }
        }
        let dirty = tracker.into_dirty().as_rectangle();

        let action = self.refresh.decide(now_ms, change, dirty);
        match action {
            RefreshAction::None => {}
            RefreshAction::Partial(area) => self.display.partial_refresh(area)?,
            RefreshAction::Full => self.display.full_refresh()?,
        }
        // Only a performed refresh changes what the panel shows.
        if action != RefreshAction::None {
            self.panel_frame = Some(frame);
        }
        Ok(action)
    }

    /// The refresh policy's current state — ghosting accumulator and last
    /// refresh time. Exposed for tests/telemetry; a driver doesn't need it.
    #[must_use]
    pub fn refresh_state(&self) -> &RefreshDecider {
        &self.refresh
    }
}

impl<S, St, Pcm, Pw, C, D, const PRELOAD: usize> App<S, St, Pcm, Pw, C, D, PRELOAD>
where
    S: Sink + HealthCheck,
    St: Storage + HealthCheck,
    Pcm: AsRef<[i32]> + AsMut<[i32]>,
    Pw: Power + HealthCheck,
    C: Controls + HealthCheck,
    D: Display + HealthCheck,
{
    /// Boot sweep: run every unit `check()` and the integration checks, log a
    /// one-glance summary via `obs`, and return the rollup. Touches hardware.
    pub fn run_doctor(&mut self) -> SystemHealth {
        let mut sys = SystemHealth::new();

        let units = [
            (S::COMPONENT, self.player.sink_mut().check()),
            (St::COMPONENT, self.player.storage_mut().check()),
            (Pw::COMPONENT, self.power.check()),
            (C::COMPONENT, self.controls.check()),
            (D::COMPONENT, self.display.check()),
        ];
        for (name, h) in units {
            crate::obs::info!("[doctor] unit {=str}: {=u8}", name, h.rank());
            sys.push(name, h);
        }

        let integ = match self.player.storage_mut().open(0) {
            Ok(mut src) => match probe_fill_buf(&mut src) {
                Ok(true) => Health::Ok,
                Ok(false) => Health::fault(crate::diagnostics::Code::DecodeEmptyRead),
                Err(()) => Health::fault(crate::diagnostics::Code::DecodeReadFailed),
            },
            Err(_) => Health::fault(crate::diagnostics::Code::DecodeOpenFailed),
        };
        crate::obs::info!("[doctor] integ storage->decode: {=u8}", integ.rank());
        sys.push("storage->decode", integ);

        crate::obs::info!("[doctor] worst: {=u8}", sys.worst().rank());
        sys
    }

    /// Live rollup from cached `last()` values — cheap, no hardware I/O.
    pub fn system_health(&self) -> SystemHealth {
        let mut sys = SystemHealth::new();
        sys.push(S::COMPONENT, self.player.sink().last());
        sys.push(St::COMPONENT, self.player.storage().last());
        sys.push(Pw::COMPONENT, self.power.last());
        sys.push(C::COMPONENT, self.controls.last());
        sys.push(D::COMPONENT, self.display.last());
        sys
    }
}

/// Peek `src`'s leading buffer without consuming it (via [`BufSource::fill_buf`],
/// which `src` has through its `Storage::Source: BufSource` bound), reporting
/// whether a decode could proceed — the `storage->decode` integration check's
/// read probe in [`App::run_doctor`].
///
/// A free function with its own direct `Src: BufSource` bound, rather than
/// calling `fill_buf` straight on an `St::Source`-typed value in
/// `run_doctor`: Rust only extends a trait's supertrait methods (`fill_buf`
/// lives on `BufSource`'s `BufRead` supertrait) into scope for a bound
/// declared directly on the enclosing item's own type parameter — not
/// through an associated-type projection reached via a different trait's
/// (`Storage`'s) declaration two hops away. Isolating the call here, over a
/// type parameter bound right on this function, is what makes `fill_buf`
/// resolve without pulling in `embedded-io` as a direct dependency just to
/// name `BufRead` in a `use`.
fn probe_fill_buf<Src: BufSource>(src: &mut Src) -> Result<bool, ()> {
    src.fill_buf().map(|buf| !buf.is_empty()).map_err(|_| ())
}

/// Convert a per-channel source-frame count to whole seconds at
/// `sample_rate`, for [`App::render`]'s elapsed/total readout. `None` or a
/// `0` rate (nothing decoded yet) maps to `0`; a frame count that would
/// overflow `u32` seconds saturates to [`u32::MAX`] rather than wrapping or
/// panicking (display-only value — no track is ever actually this long).
fn frames_to_secs(frames: u64, sample_rate: Option<u32>) -> u32 {
    match sample_rate {
        Some(rate) if rate > 0 => u32::try_from(frames / u64::from(rate)).unwrap_or(u32::MAX),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    use soul_audio_core::{SampleFormat, SinkError, SliceSource, StreamInfo};

    use super::*;
    use crate::ports::BatteryReading;
    use crate::power::PowerProfile;

    // --- mocks --------------------------------------------------------

    /// A battery reading shared between a `MockPower` (moved into the
    /// `App`) and the test, so the test can change what the power service
    /// sees on a later tick without needing `App` to expose a `power_mut`.
    /// `Arc<Mutex<_>>` (not `Rc<RefCell<_>>`) so the whole fixture stays
    /// `Send` — every test below runs its body on a dedicated large-stack
    /// thread (see `run_on_big_stack`).
    #[derive(Clone)]
    struct SharedReading(Arc<Mutex<BatteryReading>>);

    impl SharedReading {
        fn new(reading: BatteryReading) -> Self {
            Self(Arc::new(Mutex::new(reading)))
        }

        fn set(&self, reading: BatteryReading) {
            *self.0.lock().expect("lock poisoned") = reading;
        }

        fn get(&self) -> BatteryReading {
            *self.0.lock().expect("lock poisoned")
        }
    }

    struct MockPower {
        reading: SharedReading,
    }

    impl Power for MockPower {
        fn read(&mut self) -> BatteryReading {
            self.reading.get()
        }
        fn set_charge_current_ma(&mut self, _ma: u16) {}
        fn set_clock_profile(&mut self, _profile: PowerProfile) {}
        fn request_power_off(&mut self) {}
    }

    /// An `InputEvent` queue shared between a `MockControls` (moved into
    /// the `App`) and the test, for the same reason as `SharedReading`:
    /// events get scripted *between* `tick` calls, not all up front.
    #[derive(Clone)]
    struct SharedQueue(Arc<Mutex<VecDeque<InputEvent>>>);

    impl SharedQueue {
        fn new() -> Self {
            Self(Arc::new(Mutex::new(VecDeque::new())))
        }

        fn push(&self, event: InputEvent) {
            self.0.lock().expect("lock poisoned").push_back(event);
        }
    }

    struct MockControls {
        queue: SharedQueue,
    }

    impl Controls for MockControls {
        fn poll(&mut self) -> Option<InputEvent> {
            self.queue.0.lock().expect("lock poisoned").pop_front()
        }
    }

    struct MockSink {
        info: StreamInfo,
    }

    impl Sink for MockSink {
        fn stream_info(&self) -> StreamInfo {
            self.info
        }
        fn write(&mut self, _frames: &[i32]) -> Result<(), SinkError> {
            Ok(())
        }
        fn flush(&mut self) -> Result<(), SinkError> {
            Ok(())
        }
    }

    /// Hands back the same in-memory WAV bytes for every track index — the
    /// test only needs `AudioPlayer::pump` to succeed enough to exercise
    /// transport/volume/power wiring, not distinct per-track content.
    /// A no-op [`Display`]: discards every pixel, never fails, records
    /// nothing. `App`'s own unit tests exercise transport/volume/power
    /// wiring, not rendering (that's `screens::now_playing`'s and
    /// `dap-sim`'s `ui_headless` test's job) — this is just the minimal
    /// stand-in `App::new`'s `D: Display` parameter requires.
    struct MockDisplay;

    impl embedded_graphics::draw_target::DrawTarget for MockDisplay {
        type Color = crate::display::Gray4;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, _pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = embedded_graphics::Pixel<Self::Color>>,
        {
            Ok(())
        }
    }

    impl embedded_graphics::geometry::OriginDimensions for MockDisplay {
        fn size(&self) -> embedded_graphics::geometry::Size {
            embedded_graphics::geometry::Size::new(800, 480)
        }
    }

    impl crate::display::EinkRefresh for MockDisplay {
        fn full_refresh(&mut self) -> Result<(), crate::display::DisplayError> {
            Ok(())
        }
        fn partial_refresh(
            &mut self,
            _area: crate::display::Rectangle,
        ) -> Result<(), crate::display::DisplayError> {
            Ok(())
        }
    }

    struct MockStorage {
        bytes: &'static [u8],
    }

    impl Storage for MockStorage {
        type Source = SliceSource<'static>;
        type Error = ();

        fn open(&mut self, _track: usize) -> Result<Self::Source, Self::Error> {
            Ok(SliceSource::new(self.bytes))
        }
    }

    /// Build a minimal, fully valid mono 16-bit PCM WAV in memory: `frames`
    /// silent samples at `sample_rate` Hz. Real enough for
    /// `soul_audio_core::open_seekable` to probe and decode (just not
    /// musical) — `dap-sim`'s `audio_headless` test already proves the full
    /// resample/gapless path against real music fixtures; this crate's unit
    /// tests only need the transport/volume/power wiring exercised, so a
    /// tiny silent fixture (leaked to `'static` so it satisfies
    /// `ports::Storage::Source`, which carries no lifetime) is enough.
    fn tiny_wav(sample_rate: u32, frames: u32) -> &'static [u8] {
        let channels: u16 = 1;
        let bits: u16 = 16;
        let block_align = channels * (bits / 8);
        let data_size = frames * u32::from(block_align);

        let mut v = Vec::with_capacity(44 + data_size as usize);
        v.extend_from_slice(b"RIFF");
        v.extend_from_slice(&(36 + data_size).to_le_bytes());
        v.extend_from_slice(b"WAVE");
        v.extend_from_slice(b"fmt ");
        v.extend_from_slice(&16u32.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes()); // PCM
        v.extend_from_slice(&channels.to_le_bytes());
        v.extend_from_slice(&sample_rate.to_le_bytes());
        let byte_rate = sample_rate * u32::from(block_align);
        v.extend_from_slice(&byte_rate.to_le_bytes());
        v.extend_from_slice(&block_align.to_le_bytes());
        v.extend_from_slice(&bits.to_le_bytes());
        v.extend_from_slice(b"data");
        v.extend_from_slice(&data_size.to_le_bytes());
        v.resize(v.len() + data_size as usize, 0);
        Box::leak(v.into_boxed_slice())
    }

    /// Fixture sample rate, matching the `MockSink`'s declared rate so no
    /// resampling occurs — irrelevant to what's under test here.
    const SAMPLE_RATE: u32 = 8_000;
    /// 200_000 frames (25 s @ 8 kHz) — comfortably more than any test loop
    /// below pumps through (`BLOCK` = 256 output frames/tick), so the
    /// fixture never runs out mid-test and masks a transport assertion
    /// behind an unrelated `Progress::Ended`.
    const FRAMES: u32 = 200_000;

    /// Host scratch-storage factory for the tests below — the real on-target
    /// factory (a board `StaticCell` pool) is out of scope here; a fresh
    /// `Box<[i32]>` per open is all `App`'s own transport/volume/power
    /// wiring tests need.
    fn test_scratch() -> Box<[i32]> {
        vec![0i32; soul_audio_core::decoder_scratch_len()].into_boxed_slice()
    }

    type TestApp = App<MockSink, MockStorage, Box<[i32]>, MockPower, MockControls, MockDisplay, 0>;

    fn healthy_reading(soc_permille: u16) -> BatteryReading {
        BatteryReading {
            soc_permille,
            voltage_mv: 3800,
            current_ma: -200,
            temp_centi_c: 2500,
            charger_present: false,
            charging: false,
        }
    }

    fn build_app(queue_len: usize) -> (TestApp, SharedQueue, SharedReading) {
        let queue = SharedQueue::new();
        let reading = SharedReading::new(healthy_reading(800));
        let sink = MockSink {
            info: StreamInfo {
                sample_rate: SAMPLE_RATE,
                channels: 1,
                format: SampleFormat::Int { bits: 24 },
            },
        };
        let storage = MockStorage {
            bytes: tiny_wav(SAMPLE_RATE, FRAMES),
        };
        let controls = MockControls {
            queue: queue.clone(),
        };
        let power = MockPower {
            reading: reading.clone(),
        };
        let mut app = App::new(
            sink,
            storage,
            power,
            controls,
            MockDisplay,
            AppConfig::default(),
            test_scratch,
        );
        app.set_queue(queue_len, 0);
        (app, queue, reading)
    }

    /// Run `f` on a dedicated 64 MiB-stack thread, then propagate any panic
    /// (via `join().unwrap()`) as this test's own failure.
    ///
    /// `Deck`/`Engine` embed `AnyDecoder` by value (no-alloc) in both the
    /// current slot and the preload slot, and move it through several
    /// unoptimized (debug) call frames inside `AudioPlayer::pump` — the
    /// same reason `dap-sim`'s `audio_headless` test spawns its worker with
    /// a 64 MiB stack instead of the default thread stack. Every test below
    /// calls `App::tick` (which pumps the deck), so every test needs it.
    fn run_on_big_stack(f: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(f)
            .expect("spawn worker thread")
            .join()
            .expect("worker thread panicked");
    }

    // --- tests ----------------------------------------------------------

    #[test]
    fn press_toggles_play_pause() {
        run_on_big_stack(|| {
            let (mut app, queue, _reading) = build_app(1);

            // First tick, no input: the engine auto-loads and starts playing
            // track 0 (`Deck::load` sets `Playing` unconditionally) — nothing
            // to toggle yet.
            let outcome = app.tick(0);
            assert!(!outcome.play_pause_toggled);
            assert_eq!(app.state(), DeckState::Playing);

            // Press while playing -> pause.
            queue.push(InputEvent::Press);
            let outcome = app.tick(1_000);
            assert!(outcome.play_pause_toggled);
            assert_eq!(app.state(), DeckState::Paused);

            // Press while paused -> resume.
            queue.push(InputEvent::Press);
            let outcome = app.tick(2_000);
            assert!(outcome.play_pause_toggled);
            assert_eq!(app.state(), DeckState::Playing);
        });
    }

    #[test]
    fn rotate_raises_and_lowers_volume() {
        run_on_big_stack(|| {
            let (mut app, queue, _reading) = build_app(1);
            app.tick(0);
            assert_eq!(app.volume(), 1.0, "starting volume is full scale");

            queue.push(InputEvent::Rotate(-4));
            let outcome = app.tick(1_000);
            assert!(
                outcome.volume_delta < 0.0,
                "negative rotate must lower volume"
            );
            let lowered = app.volume();
            assert!(lowered < 1.0);

            queue.push(InputEvent::Rotate(4));
            let outcome = app.tick(2_000);
            assert!(
                outcome.volume_delta > 0.0,
                "positive rotate must raise volume"
            );
            assert!(
                app.volume() > lowered,
                "volume must have gone back up from the lowered level"
            );
        });
    }

    #[test]
    fn rotate_volume_clamps_to_unit_range() {
        run_on_big_stack(|| {
            let (mut app, queue, _reading) = build_app(1);
            app.tick(0);

            // Way more negative than one detent could ever need: must clamp at
            // 0.0, not go negative.
            queue.push(InputEvent::Rotate(-100));
            app.tick(1_000);
            assert_eq!(app.volume(), 0.0);

            // Symmetric check at the top end.
            queue.push(InputEvent::Rotate(100));
            app.tick(2_000);
            assert_eq!(app.volume(), 1.0);
        });
    }

    #[test]
    fn long_press_advances_track() {
        run_on_big_stack(|| {
            let (mut app, queue, _reading) = build_app(2);

            app.tick(0);
            assert_eq!(app.player().current(), Some(0));

            queue.push(InputEvent::LongPress);
            let outcome = app.tick(1_000);
            assert!(outcome.track_advanced);
            assert_eq!(app.player().current(), Some(1));
        });
    }

    #[test]
    fn scroll_window_follows_the_cursor() {
        // Cursor inside the window: no shift.
        assert_eq!(scroll_to_show(3, 0, 8, 100), 0);
        // Cursor crossing the bottom edge: shift so it's the last visible row.
        assert_eq!(scroll_to_show(8, 0, 8, 100), 1);
        assert_eq!(scroll_to_show(20, 0, 8, 100), 13);
        // Cursor above the window: the window jumps up to it.
        assert_eq!(scroll_to_show(5, 13, 8, 100), 5);
        // Never a trailing gap: the last window clamps to count - window.
        assert_eq!(scroll_to_show(99, 0, 8, 100), 92);
        // Everything fits in one window: always 0.
        assert_eq!(scroll_to_show(4, 0, 8, 5), 0);
        // Empty list: 0.
        assert_eq!(scroll_to_show(0, 0, 8, 0), 0);
    }

    #[test]
    fn navigates_into_and_through_the_header_toolbar() {
        run_on_big_stack(|| {
            let (mut app, _queue, _reading) = build_app(1);
            let lib = crate::library::FixtureLibrary;
            app.set_screen(crate::nav::Screen::Albums);
            let _ = app.render(0, &lib); // establishes the item count

            // Single-button path: long-press toggles into the toolbar, press cycles
            // the 4 Albums action icons (wrapping), long-press toggles back out.
            assert!(app.toggle_toolbar(), "toggle into the toolbar");
            for _ in 0..4 {
                assert!(app.move_selection(1, true), "a press cycles the icons");
            }
            assert!(app.toggle_toolbar(), "toggle back to the list");

            // Encoder path: at the list top, rotate up enters the toolbar; rotating
            // left past the first icon drops focus back to the list.
            assert!(
                app.move_selection(-1, false),
                "up at the top enters the toolbar"
            );
            assert!(app.move_selection(1, false), "right -> next icon");
            assert!(app.move_selection(-1, false), "left -> previous icon");
            assert!(
                app.move_selection(-1, false),
                "left off icon 0 -> back to the list"
            );

            // A toolbar-less screen has nothing to toggle into.
            app.set_screen(crate::nav::Screen::NowPlaying);
            let _ = app.render(1, &lib);
            assert!(!app.toggle_toolbar(), "Now-Playing has no toolbar");
        });
    }

    #[test]
    fn pressing_a_list_advances_the_selection_without_transport() {
        run_on_big_stack(|| {
            let (mut app, queue, _reading) = build_app(1);
            let lib = crate::library::FixtureLibrary;
            app.set_screen(crate::nav::Screen::Albums);

            // The first render establishes the axis item count the cursor navigates.
            assert!(matches!(app.render(0, &lib), Ok(RefreshAction::Full)));
            assert_eq!(app.ui_count(), 7, "FixtureLibrary has 7 albums");

            // A press on a list advances the selection (single-button bring-up) — it
            // navigates; it must NOT toggle transport or advance the track.
            queue.push(InputEvent::Press);
            let outcome = app.tick(1_000);
            assert!(
                outcome.selection_moved,
                "press on a list moves the selection"
            );
            assert!(
                !outcome.play_pause_toggled,
                "press navigates here, not transport"
            );
            assert!(!outcome.track_advanced);

            // (That this move commits as an immediate interactive partial refresh is
            // proven end-to-end in dap-sim, where SimDisplay consumes the pixel stream
            // so the dirty tracker yields a region — StubDisplay here discards pixels,
            // so no dirty rectangle is produced. The decider's interactive path itself
            // is unit-tested in `display::refresh`.)
        });
    }

    #[test]
    fn rotate_scrolls_on_a_list_but_sets_volume_on_now_playing() {
        run_on_big_stack(|| {
            let (mut app, queue, _reading) = build_app(1);
            let lib = crate::library::FixtureLibrary;

            // On a list, a rotate detent moves the selection (no volume change).
            app.set_screen(crate::nav::Screen::Albums);
            let _ = app.render(0, &lib);
            queue.push(InputEvent::Rotate(1));
            let outcome = app.tick(1_000);
            assert!(outcome.selection_moved, "rotate on a list scrolls");
            assert_eq!(
                outcome.volume_delta, 0.0,
                "rotate on a list must not touch volume"
            );

            // On Now-Playing, the same detent is volume (the transport behaviour).
            app.set_screen(crate::nav::Screen::NowPlaying);
            let _ = app.render(2_000, &lib);
            queue.push(InputEvent::Rotate(-1));
            let outcome = app.tick(3_000);
            assert!(
                !outcome.selection_moved,
                "rotate on Now-Playing is volume, not nav"
            );
            assert!(outcome.volume_delta < 0.0, "rotate down lowers volume");
        });
    }

    #[test]
    fn low_battery_pauses_playback() {
        run_on_big_stack(|| {
            let (mut app, _queue, reading) = build_app(1);

            app.tick(0);
            assert_eq!(
                app.state(),
                DeckState::Playing,
                "must be playing before the battery drops"
            );

            let mut fired = false;
            for i in 1..60u64 {
                reading.set(healthy_reading(0));
                let outcome = app.tick(i * 1_000);
                if outcome.low_battery {
                    fired = true;
                    break;
                }
            }
            assert!(fired, "LowBattery must fire within the loop budget");
            assert_eq!(
                app.state(),
                DeckState::Paused,
                "LowBattery must pause an already-playing deck"
            );
        });
    }

    #[test]
    fn critical_battery_stops_playback() {
        run_on_big_stack(|| {
            let (mut app, _queue, reading) = build_app(1);

            app.tick(0);
            assert_eq!(app.state(), DeckState::Playing);

            let mut fired = false;
            for i in 1..100u64 {
                reading.set(healthy_reading(0));
                let outcome = app.tick(i * 1_000);
                if outcome.critical_shutdown {
                    fired = true;
                    break;
                }
            }
            assert!(fired, "CriticalShutdown must fire within the loop budget");
            assert_eq!(
                app.state(),
                DeckState::Stopped,
                "CriticalShutdown must stop an already-playing deck"
            );
        });
    }

    #[test]
    fn render_succeeds_with_or_without_a_loaded_track() {
        run_on_big_stack(|| {
            let (mut app, _queue, _reading) = build_app(1);
            let lib = crate::library::FixtureLibrary;

            // Nothing pumped yet this run -- `render` must still succeed
            // (title falls back to "No Track" per its docs) rather than
            // panicking on an absent `current()`/`decode_info()`.
            assert!(app.render(0, &lib).is_ok());

            // After a tick the engine has auto-loaded track 0; `render` must
            // still succeed with a real decode chain behind it.
            app.tick(0);
            assert!(app.render(0, &lib).is_ok());
        });
    }
}
