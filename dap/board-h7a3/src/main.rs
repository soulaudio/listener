//! `board-h7a3` — the STM32H7A3 firmware entry point.
//!
//! Now `#![forbid(unsafe_code)]`. The one `unsafe` block this file used to carry
//! (`HEAP.init`, for a 4 KB `embedded_alloc` arena) is gone: that heap existed
//! ONLY to satisfy a link-time `alloc` requirement leaked by the v1 `eink-system`
//! display toolkit. ui-4 moved the DAP onto the no-alloc `eink-ui` toolkit
//! (proven by `dap-sim`'s `alloc_policy` test), so the whole embedded path is
//! alloc-free and this crate needs neither an allocator nor `unsafe`.
//!
//! **Build profile:** `--release` is the measured stack/perf reference (the
//! `STACK_RESERVE_BYTES` budget and `tools/mcu-stackprobe` figures are release
//! numbers). The dev profile would otherwise construct the ~201 KiB `App` on the
//! stack and HardFault at boot, so `dap/Cargo.toml` pins `board-h7a3` + `dap-core`
//! to `opt-level = 3` in dev as well — enough for RVO to build `App` in place in
//! `APP_CELL`, so `cargo run` (debug) boots too, just larger/less-measured than release.
#![no_std]
#![no_main]
#![forbid(unsafe_code)]

use defmt_rtt as _;
use panic_probe as _;

use embassy_executor::Spawner;
use embassy_stm32::gpio::{Input, Level, Output, Pull, Speed};
use embassy_stm32::mode::Blocking;
use embassy_stm32::spi::mode::Master;
use embassy_stm32::spi::{Config as SpiConfig, Spi};
use embassy_stm32::time::Hertz;
use embassy_stm32::timer::qei::{Config as QeiConfig, Qei, QeiMode};
use embassy_time::{Delay, Duration, Timer};
use embedded_hal_bus::spi::ExclusiveDevice;
use embedded_sdmmc::{
    Block, BlockDevice, BlockIdx, SdCard, ShortFileName, TimeSource, Timestamp, VolumeIdx,
    VolumeManager,
};
use static_cell::StaticCell;

use dap_core::app::{App, AppConfig};
use dap_core::display::refresh::RefreshAction;
use dap_core::firmware;
use dap_core::obs;
use dap_core::stub::{StubPower, StubSink};
// StubDisplay is only the Display port when a dev harness (display-bringup / eink-bench)
// owns the panel; the normal build uses the real `display::BoardDisplay`.
#[cfg(any(feature = "display-bringup", feature = "eink-bench"))]
use dap_core::stub::StubDisplay;
use dap_hw_spec::devboard;
use storage_fat32::SdStorage;

#[cfg(feature = "bench")]
mod bench;

#[cfg(all(feature = "display-bringup", not(feature = "eink-bench")))]
mod display_bringup;

#[cfg(feature = "eink-bench")]
mod eink_bench;

/// Real e-ink display pipeline (normal product boot). The dev harnesses above own the
/// panel instead when their feature is on, so this is compiled out then.
#[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
mod display;

/// Real GPIO controls (B1 USER button now; rotary encoder later). Always compiled —
/// it is the `Controls` port the App holds regardless of the active display harness.
mod controls;

/// The e-ink driver (incl. its 16.8 KiB framebuffer) lives in this static, not on the
/// main-task stack — see the build site in `main`.
#[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
static EPD_CELL: StaticCell<display::BoardEpd> = StaticCell::new();

/// A fixed timestamp source for the FAT layer. FAT records a write time on every
/// file it creates/modifies; this firmware only opens files read-only, so the value
/// is never written to the card — a constant is correct and avoids pulling an RTC
/// into the storage path. Used by the real `App` storage.
struct FixedTime;
impl TimeSource for FixedTime {
    fn get_timestamp(&self) -> Timestamp {
        Timestamp {
            year_since_1970: 55,
            zero_indexed_month: 0,
            zero_indexed_day: 0,
            hours: 0,
            minutes: 0,
            seconds: 0,
        }
    }
}

// ---------------------------------------------------------------------------
// Storage: a THIN board adapter + the reused `storage-fat32` logic.
//
// The split that matters for "change configs, not logic, for production": the ONLY
// storage code specific to this dev board is `mount_sd` and the type aliases just
// below — they name this board's SPI peripheral and pins and build the SD card as a
// `BlockDevice`. Everything the firmware does with files afterwards — resolve a
// track, open it, read/seek the decodable byte stream — lives in the board-agnostic
// `storage-fat32` crate (`SdStorage`/`SdSource`) and the decoders, and is reused
// verbatim. Moving to the production board, or swapping the SPI PmodMicroSD for
// native 4-bit SDMMC, changes `mount_sd` + these aliases and nothing downstream.
// ---------------------------------------------------------------------------

/// The concrete block device for THIS board's wiring: an SPI SD card on SPI3, pins
/// from `dap_hw_spec::devboard::SD_SPI3` (CN8 SDMMC row — PC10 SCK / PC12 MOSI /
/// PC11 MISO, CS = PC9), behind an `ExclusiveDevice`. Production redefines these
/// aliases; `SdStorage<DevSdCard, FixedTime>` downstream stays identical.
type DevSpiBus = Spi<'static, Blocking, Master>;
type DevSpiDevice = ExclusiveDevice<DevSpiBus, Output<'static>, Delay>;
type DevSdCard = SdCard<DevSpiDevice, Delay>;
type DevVolumeMgr = VolumeManager<DevSdCard, FixedTime>;

/// The `VolumeManager` must outlive every `SdStorage`/`SdSource` built from it (they
/// hold `&'static` to it), so it lives in a `StaticCell` — the `APP_CELL`/`SCRATCH`
/// pattern. `TRACK_NAME`/`TRACK_NAMES` back the one discovered track name below.
static VOLUME_MGR: StaticCell<DevVolumeMgr> = StaticCell::new();
static TRACK_NAME: StaticCell<[u8; 12]> = StaticCell::new();
static TRACK_NAMES: StaticCell<[&'static str; 1]> = StaticCell::new();

/// Number of 4 KiB `CachedSource` blocks the device library caches (32 KiB static,
/// inside `LIBRARY_CELL`). The `SdSource`'s own 512 B sector buffer is NOT enough:
/// every `IndexReader` field access seeks before reading, and `SdSource`
/// invalidates its buffer on every seek — so at `N = 0` each `resolve` re-fetches a
/// sector over SPI, and an unchanged browse window is re-read in full on every
/// render. `N = 8` holds the browse working set resident, collapsing a repeated
/// 8-row window from ~650 physical reads / 20 renders to ~3 (measured by dap-core's
/// `block_cache_eliminates_repeated_window_reads`).
const LIBRARY_CACHE_BLOCKS: usize = 8;

/// The device music library, read from the card-baked `.soulidx` catalog over an
/// [`storage_fat32::SdSource`] on its index file, block-cached by
/// [`LIBRARY_CACHE_BLOCKS`]. Lives in a `StaticCell` because it outlives the main
/// loop and is borrowed into `firmware::step` every tick (an un-baked card falls
/// back to a fixture instead).
type DapLibrary = dap_core::sd_library::SdLibrary<
    storage_fat32::SdSource<DevSdCard, FixedTime>,
    LIBRARY_CACHE_BLOCKS,
>;
static LIBRARY_CELL: StaticCell<DapLibrary> = StaticCell::new();

/// The SPI clock the card is actually running at after `mount_sd` (the run clock if the
/// post-init re-clock verified, else the init clock), so the bench can disclose the real
/// number.
static ACTIVE_SD_HZ: core::sync::atomic::AtomicU32 =
    core::sync::atomic::AtomicU32::new(dap_hw_spec::devboard::SD_SPI_INIT_HZ);

/// **The board adapter.** Build the microSD block device from this board's SPI3
/// wiring and return a `&'static VolumeManager` over it. Returns `None` (after
/// logging) if the card doesn't answer over SPI, so a miswire can't HardFault the
/// board. This is the one function production overrides for different pins or a
/// different SD peripheral. 400 kHz is the SD-spec-safe init clock (slow but correct
/// for a "does it mount" bring-up; a later increment bumps the bus post-init).
/// Bounded "does a card answer on MISO?" probe, run BEFORE handing the bus to
/// embedded-sdmmc's `acquire` — which can spin forever (its internal "receive until
/// not 0xFF" waits never return when MISO reads a constant idle level, i.e. no card,
/// a dead MISO/CS wire, or a mis-ordered signal jumper). Sends CMD0 (GO_IDLE_STATE)
/// up to `TRIES` times and looks for the R1 idle token `0x01`. This is the bus
/// "timeout": it never blocks longer than `TRIES` short transfers, so a clean
/// `false` lets the boot log a wiring hint and park instead of hanging. CMD0 is
/// idempotent, so embedded-sdmmc's own acquire re-runs it cleanly afterwards.
fn card_responds(spi_dev: &mut DevSpiDevice) -> bool {
    use embedded_hal::spi::SpiDevice as _;
    const TRIES: usize = 32;
    // ~80 clocks of all-ones to let the card wake into SPI mode.
    let _ = spi_dev.transfer(&mut [0u8; 10], &[0xFF; 10]);
    for _ in 0..TRIES {
        // CMD0: 0x40 | 0, arg 0x00000000, CRC 0x95; trailing 0xFF clock R1 out in-transaction.
        let tx: [u8; 14] = [
            0x40, 0x00, 0x00, 0x00, 0x00, 0x95, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        ];
        let mut rx = [0u8; 14];
        if spi_dev.transfer(&mut rx, &tx).is_ok() && rx.iter().skip(6).any(|&b| b == 0x01) {
            return true;
        }
    }
    false
}

fn mount_sd(spi: DevSpiBus, cs: Output<'static>) -> Option<&'static DevVolumeMgr> {
    // `ExclusiveDevice::new` only fails if setting CS high fails; an embassy `Output`
    // is infallible (`Error = Infallible`), so the `Err` arm is unreachable — handled
    // with an empty match rather than `unwrap`, so there is no panic path.
    let mut spi_dev = match ExclusiveDevice::new(spi, cs, Delay) {
        Ok(dev) => dev,
        Err(e) => match e {},
    };
    // Bounded presence probe before embedded-sdmmc's (potentially-hanging) acquire.
    // A non-answering bus here is almost always a signal-jumper fault on the hand-wired
    // rig (power is separate), so name the exact pins to check.
    if !card_responds(&mut spi_dev) {
        obs::error!(
            "sd: no CMD0/R1 response after probe — card not answering on MISO. Check SPI signal \
             jumpers: CS=PC9(CN8-4) SCK=PC10(CN8-6) MISO=PC11(CN8-8) MOSI=PC12(CN8-10), and that \
             the card is seated. Power is OK if the 3V3 rail reads ~3.3 V. Parking."
        );
        return None;
    }
    let sdcard = SdCard::new(spi_dev, Delay);
    match sdcard.num_bytes() {
        Ok(bytes) => obs::info!("sd: card detected over SPI — ~{=u64} MB", bytes / 1_048_576),
        Err(e) => {
            obs::error!(
                "sd: no card over SPI — check wiring / CS / 3V3 power: {}",
                defmt::Debug2Format(&e)
            );
            return None;
        }
    }
    // Card initialised at the init clock (num_bytes ran the identification sequence).
    // Raise SPI to the run clock for throughput, then VERIFY with a raw multi-block read
    // (4 blocks — stresses sustained clocking on the hand-wired bus, not just one transfer)
    // (embedded-sdmmc keeps CRC on): a failure means the jumper wiring can't sustain it,
    // so fall back to the init clock rather than risk corrupt reads. Done BEFORE the card
    // moves into the VolumeManager (which then owns the SpiDevice). See ADR 0007 /
    // dap_hw_spec::devboard for the declared clocks.
    let mut run_cfg = SpiConfig::default();
    run_cfg.frequency = Hertz(devboard::SD_SPI_RUN_HZ);
    let mut active_hz = devboard::SD_SPI_INIT_HZ;
    if sdcard.spi(|dev| dev.bus_mut().set_config(&run_cfg)).is_ok() {
        let mut probe: [Block; 4] = core::array::from_fn(|_| Block::new());
        if sdcard.read(&mut probe, BlockIdx(0)).is_ok() {
            active_hz = devboard::SD_SPI_RUN_HZ;
            obs::info!("sd: SPI re-clocked to {=u32} Hz (verified)", active_hz);
        } else {
            let mut init_cfg = SpiConfig::default();
            init_cfg.frequency = Hertz(devboard::SD_SPI_INIT_HZ);
            let _ = sdcard.spi(|dev| dev.bus_mut().set_config(&init_cfg));
            obs::warn!(
                "sd: run clock {=u32} Hz failed verify — fell back to {=u32} Hz",
                devboard::SD_SPI_RUN_HZ,
                devboard::SD_SPI_INIT_HZ
            );
        }
    } else {
        obs::warn!("sd: SPI set_config failed; staying at init clock");
    }
    ACTIVE_SD_HZ.store(active_hz, core::sync::atomic::Ordering::Relaxed);
    Some(VOLUME_MGR.init(VolumeManager::new(sdcard, FixedTime)))
}

/// Bring-up enumeration: list the root directory over RTT (so we can see the card's
/// real contents) and capture the first readable file's 8.3 name, returned as the
/// `&'static` name list `SdStorage` resolves `open(0)` against. This is a dev
/// diagnostic — production resolves tracks through the on-card catalog (see
/// `storage-fat32`'s `SdStorage` doc), not the first file it happens to find.
fn list_and_pick_first(vm: &'static DevVolumeMgr) -> Option<&'static [&'static str]> {
    let Ok(volume) = vm.open_raw_volume(VolumeIdx(0)) else {
        obs::error!("sd: no FAT32 volume at index 0 (is the card formatted FAT32?)");
        return None;
    };
    let Ok(root) = vm.open_root_dir(volume) else {
        obs::error!("sd: could not open root directory");
        let _ = vm.close_volume(volume);
        return None;
    };

    obs::info!("sd: root directory —");
    let mut name_buf = [0u8; 12];
    let mut name_len = 0usize;
    let mut entries = 0u32;
    let _ = vm.iterate_dir(root, |entry| {
        entries += 1;
        obs::info!(
            "sd:   {=u32:03}  {}  {=u32} B",
            entries,
            defmt::Display2Format(&entry.name),
            entry.size
        );
        if name_len == 0
            && !entry.attributes.is_directory()
            && !entry.attributes.is_volume()
            && entry.size > 0
        {
            name_len = render_8_3(&entry.name, &mut name_buf);
        }
        core::ops::ControlFlow::Continue(())
    });
    obs::info!("sd: {=u32} entries in root", entries);
    let _ = vm.close_dir(root);
    let _ = vm.close_volume(volume);

    if name_len == 0 {
        return None;
    }
    // Promote the chosen name to `&'static` so it can back the `&'static` name list.
    let stored: &'static [u8; 12] = &*TRACK_NAME.init(name_buf);
    let name = core::str::from_utf8(&stored[..name_len]).ok()?;
    Some(TRACK_NAMES.init([name]))
}

/// Render an `embedded_sdmmc::ShortFileName` as `BASE.EXT` 8.3 text into `out`,
/// returning the byte length. `base_name()`/`extension()` are already space-trimmed.
fn render_8_3(name: &ShortFileName, out: &mut [u8; 12]) -> usize {
    let mut i = 0;
    for &b in name.base_name() {
        if i < 8 {
            out[i] = b;
            i += 1;
        }
    }
    let ext = name.extension();
    if !ext.is_empty() && i < out.len() {
        out[i] = b'.';
        i += 1;
        for &b in ext {
            if i < out.len() {
                out[i] = b;
                i += 1;
            }
        }
    }
    i
}

// Phase B (see docs/plans/2026-11-17-firmware-selfimproving-loop-roadmap.md):
// this board now constructs the REAL `App` -- audio + power + controls +
// display, all five ports wired -- and drives it through
// `dap_core::firmware::step`, the exact same run-loop function
// `dap-sim/tests/firmware_step.rs` drives on the host. No real hardware
// exists yet for audio/display/controls/power (SAI/I2S DMA, the e-ink SPI panel,
// the wheel/button GPIOs, the fuel-gauge I2C -- all Phase E), so those four ports
// are `dap_core::stub` placeholders for now; each is replaced by a real driver,
// independently, as hardware comes online. STORAGE is already real -- the SD card
// works, so this board wires the `storage-fat32` `SdStorage` below. This supersedes
// the old smoke test (a bare `soul_audio_core::open()` call on bogus bytes):
// `AudioPlayer::pump`'s real call chain -- `Engine::poll_open` ->
// `soul_audio_core::open_seekable` -> every format decoder behind `AnyDecoder` --
// is reachable from `main` below and now runs against the real card (the queued
// track 0 is the card's first readable file, which may not be audio -- see the
// SCRATCH note), forcing strictly MORE real code into the linked ELF.

/// Gapless preload depth -- 0 = single resident decoder; gapless comes from
/// the output ring at a track reopen (the Rockbox model), not a second
/// preloaded decoder. Matches every `dap-sim` fixture's real value (see
/// e.g. `dap/sim/tests/device_headless.rs`).
const PRELOAD: usize = 0;

/// The externalized decoder scratch `AudioPlayer`/`App` take per track open
/// (see `soul_audio_core::decoder_scratch_len`) -- a `StaticCell`-backed static,
/// the sound (no `unsafe`) way to hand out a real `&'static mut [i32]` with no
/// allocator (same pattern `dap-sim`'s `tests/static_placement.rs`'s `PLAYER_CELL`).
///
/// `AudioPlayer::pump` evaluates `scratch_fn` eagerly, as an argument to
/// `open_seekable`, once `Storage::open` succeeds. With the real `SdStorage` wired,
/// `open(0)` succeeds, so `board_scratch()` IS called -- exactly once, on the first
/// pump -- just before `open_seekable`'s format probe rejects the non-audio track 0
/// (the card's first readable file, e.g. `AUTORUN.INF`). The engine then latches that
/// failed open (`pending` stays set), so track 0 is never re-opened and
/// `board_scratch` is not called again; the board runs steadily (verified on hardware).
///
/// CAVEAT before real playback: `board_scratch` is `StaticCell::init`, which panics
/// if called twice. It survives today only because that one call is the only one; a
/// real audio track that advances or loops would open again, re-enter `scratch_fn`,
/// and panic. The scratch must become reusable across opens before playback lands --
/// as must `AudioPlayer::pump` abandoning a failed open, since it currently leaves
/// `pending` latched and the queue cannot advance past a bad track. Tracked as follow-ups.
static SCRATCH: StaticCell<[i32; soul_audio_core::decoder_scratch_len()]> = StaticCell::new();

fn board_scratch() -> &'static mut [i32] {
    SCRATCH.init([0; soul_audio_core::decoder_scratch_len()])
}

/// Park the executor forever after a fatal bring-up error, keeping the RTT link (and
/// its logged reason) alive. Diverges (`-> !`) so it satisfies a `let ... else` /
/// no-value match arm; it sleeps rather than busy-loops so the core stays idle.
async fn park() -> ! {
    loop {
        Timer::after(Duration::from_secs(3600)).await;
    }
}

/// This board's real storage port: the reused `storage-fat32` adapter over this
/// board's SPI SD card (`DevSdCard`). Production swaps the block device and keeps
/// `SdStorage` identical.
type DapStorage = SdStorage<DevSdCard, FixedTime>;

/// The real `App`, generic over the board's five ports. Storage is the real
/// `SdStorage` now (Phase E, storage slice); audio/power/controls/display remain
/// `dap_core::stub` placeholders until their drivers land.
/// The board's Display port: the real `display::BoardDisplay` in the normal build,
/// `StubDisplay` when a dev harness (display-bringup / eink-bench) owns the panel.
#[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
type DapDisplay = display::BoardDisplay;
#[cfg(any(feature = "display-bringup", feature = "eink-bench"))]
type DapDisplay = StubDisplay;

#[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
fn make_display() -> DapDisplay {
    display::BoardDisplay
}
#[cfg(any(feature = "display-bringup", feature = "eink-bench"))]
fn make_display() -> DapDisplay {
    StubDisplay
}

type Dap = App<
    StubSink,
    DapStorage,
    &'static mut [i32],
    StubPower,
    controls::BoardControls,
    DapDisplay,
    PRELOAD,
>;

/// `App` is large -- it holds an `AudioPlayer` holding a full `AnyDecoder`
/// by value -- so it is built once at boot and moved into static storage via
/// `StaticCell`, the same pattern as `SCRATCH` above and `dap-sim`'s
/// `tests/static_placement.rs`'s `PLAYER_CELL`.
///
/// `main` builds it with `StaticCell::init_with` (below), which constructs `App`
/// in-place inside `APP_CELL`'s storage — the documented guidance for a big `T`
/// (plain `init` would construct on `main`'s stack and move, relying on RVO/NRVO
/// the language does not guarantee; `init_with`'s closure removes that dependence).
///
/// Where the stack lives, MEASURED (rust-lld, `--features hardware`, `llvm-nm`
/// on the linked ELF -- not the 128 KB DTCM an earlier note here assumed):
/// `memory.x` maps a single RAM region, the 1 MB AXI SRAM, and cortex-m-rt puts
/// the stack at the top of it. So the "put the main stack in AXI SRAM, not DTCM"
/// recommendation (`dap-sim/tests/stack_highwater.rs`) is already in force here.
/// This board's real `App` -- `App<stubs, SdStorage, &'static mut [i32], PRELOAD = 0>` --
/// is ~201 KiB (206240 B, `size_of::<Dap>()` measured on hardware 2026-12-16;
/// `dap-arch-tests`' `component_footprint_roster` measures the nearly-identical
/// `StubStorage` variant), `SCRATCH` is 256 KiB, and total static storage ~457 KiB
/// leaves ~567 KiB of stack headroom. NOTE: that headroom is only usable because
/// `App` is built IN PLACE (see the `init_with` call site + `dap/Cargo.toml`'s dev
/// `opt-level = 3` override) — a debug/no-RVO build materialises all 201 KiB on the
/// stack during construction and HardFaults at boot (diagnosed 2026-12-16).
///
/// On-target runtime stack high-water is now MEASURED, not just reasoned about:
/// `tools/mcu-stackprobe` runs the real open->decode->pump path under QEMU
/// (`mps2-an500`, Cortex-M7) with stack-painting. The worst-case track-open
/// transient (Matroska-FLAC) is ~219 KiB of stack growth below the call site as
/// of the pin bump to soul-audio-core #111 + #113 (it was ~297) -- it fits the
/// ~567 KiB headroom with ~348 KiB to spare. (An earlier revision of
/// this note cited a ~1 MB figure from that harness; that was a measurement bug --
/// it counted the probe's own `main` frame by measuring depth from the top of RAM
/// instead of growth below the call site -- fixed 2026-11-19, see
/// `docs/plans/2026-11-19-flac-stack-externalization.md`.) The remaining caveat:
/// as Phase E swaps the zero-size stub ports for real drivers (an e-ink
/// framebuffer, DMA audio rings), their statics eat into that 592 KiB headroom.
/// `dap-arch-tests`' `board_static_footprint_leaves_stack_room_in_linked_axi_sram`
/// guards that the board's dominant statics (this `App` + the decoder scratch)
/// plus the `STACK_RESERVE_BYTES` stack reserve still fit the 1 MB AXI SRAM
/// `memory.x` actually links (NOT the wider 1152 KB `USER_SRAM` the region
/// budgets use) -- add any new large AXI-SRAM static to that accounting, or
/// place it in AHB SRAM1/2 instead -- now LINKED as memory.x's `AHB_SRAM`
/// region with an `.ahbram` section, though three prerequisites apply before
/// anything goes there (RCC SRAM1EN/SRAM2EN, zero-init, and this crate's
/// `forbid(unsafe_code)` vs `#[link_section]`): see memory.x and
/// `dap_core::power::peripherals`.
static APP_CELL: StaticCell<Dap> = StaticCell::new();

/// **Compile-time** memory-budget guard — best-practice enforcement (fail the
/// *build*, not just a host test): the board's dominant AXI-SRAM statics (`App`
/// by value + the decoder scratch) plus the `STACK_RESERVE_BYTES` stack reserve
/// must fit the single linked 1 MB AXI-SRAM region. This is the compile-time twin of
/// `dap-arch-tests`' runtime `board_static_footprint_leaves_stack_room_in_linked_axi_sram`
/// guard: with it, a footprint regression that would leave too little stack
/// can't even *link* the firmware. Add any new large AXI-SRAM static to this sum
/// (or place it in the now-linked AHB SRAM1/2 -- see memory.x's prerequisites).
const AXI_SRAM_BYTES: usize = 1024 * 1024;
/// Stack headroom kept clear above the board's statics, in bytes.
///
/// **352 KiB — measured, not assumed**: `tools/mcu-stackprobe/check-tick-qemu.sh`
/// enforces this budget against the whole-firmware-tick worst case (decode-open
/// plus `App::render` in one tick). This was 256 KiB, which was *below* both the
/// isolated decode transient and the whole-tick figure — so the compile-time
/// guard below would have permitted statics that the real stack runs into.
/// Corrected 2026-11-21; keep in lockstep with `check-tick-qemu.sh` and
/// `dap-arch-tests`' `BOARD_STACK_RESERVE`.
///
/// Ratcheted 480 -> 416 -> 352 KiB on 2026-11-22: first by the pin bump to
/// soul-audio-core #111 + #113 (which took the tick 414 -> 308 KiB), then once
/// the probe's compiler was pinned. The intermediate 416 existed because the
/// measurement appeared irreproducible — CI read 308 KiB where a local run read
/// 393 — so it covered the higher figure. That spread turned out to be the
/// rustc version alone (1.95.0 vs 1.100.0, reproducible to the byte once
/// matched), so `tools/mcu-stackprobe/rust-toolchain.toml` now pins it and the
/// reserve can sit against the real number.
///
/// Note which way this cuts — lowering the reserve *frees* 128 KiB of AXI-SRAM
/// for statics, so it loosens the assert below rather than tightening it. That
/// is the intended direction (the placement doc's Phase E wants that room for a
/// framebuffer and DMA rings), but it means this constant must only ever be
/// lowered against a fresh measurement, never to make a static fit.
/// See `docs/plans/2026-11-21-memory-architecture-and-placement.md`.
const STACK_RESERVE_BYTES: usize = 352 * 1024;
const _: () = assert!(
    core::mem::size_of::<Dap>()
        + soul_audio_core::decoder_scratch_len() * core::mem::size_of::<i32>()
        + display::SHARED_FB_BYTES
        + STACK_RESERVE_BYTES
        <= AXI_SRAM_BYTES,
    "board static footprint (App + decoder scratch + display framebuffer) + the 352 KiB stack \
     reserve exceeds the 1 MB AXI-SRAM — shrink a buffer or move a static to AHB SRAM1/2/3",
);
// The assert above counts every AXI-SRAM static that is `size_of`-visible from
// Rust: the `App` (`Dap`), the decoder scratch pool, and the display
// framebuffer (`SHARED_FB`, which the #108 display pipeline added — the earlier
// assert was blind to it). The ONE static it still cannot count is the
// `#[embassy_executor::main]` task POOL — the generated static arena holding the
// main future (its across-await locals), whose size is a compiler-internal fact
// with no `size_of` handle. `cargo xtask memory` reads the real linked `.bss`
// and is therefore the authoritative whole-statics budget gate (CI job
// `mcu-memory-budget`); this compile-time assert is the cheap always-on lower
// bound that fails the *build* on a dominant-static regression.

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    // STM32H7 power supply — MUST match the board's hardware or the core locks out the
    // debugger. The NUCLEO-H7A3ZI-Q is wired "Internal SMPS only" (direct SMPS, LDO
    // bypassed) by default [UM2408 §7.4.8, Table 10, Fig 14 — the "-Q" suffix = SMPS].
    // `PWR_CR3` is write-once per power-on; a config that doesn't match the hardware
    // collapses VCORE a few µs after boot, leaving VDD at 3.3 V but the core dead
    // ("Unable to get core ID") — recoverable only via a BOOT0 ROM-bootloader mass-erase.
    // embassy's default is `SupplyConfig::LDO`, which is WRONG for this board and bricked
    // first silicon exactly this way. ST's rule: direct-SMPS board ⇒ PWR_DIRECT_SMPS_SUPPLY
    // ⇒ embassy `SupplyConfig::DirectSMPS`. See ADR 0016 + docs/hardware/BOARD-H7A3-REFERENCE.md.
    let mut config = embassy_stm32::Config::default();
    config.rcc.supply_config = embassy_stm32::rcc::SupplyConfig::DirectSMPS;
    // SPI3 (storage) kernel clock. The default mux points SPI123 at PLL1_Q, which this
    // firmware doesn't run (it stays on HSI) — so SPI3 init panics "pll1_q not running".
    // Source SPI123 from the always-on CKPER = HSI (64 MHz) instead: no PLL, no overclock,
    // and ample for the 400 kHz SD bring-up. (Move to a PLL source if audio later needs
    // higher SPI throughput.)
    config.rcc.mux.spi123sel = embassy_stm32::rcc::mux::Saisel::PER;
    config.rcc.mux.persel = embassy_stm32::rcc::mux::Persel::HSI;
    let p = embassy_stm32::init(config);
    obs::info!("board-h7a3: boot");

    // --- E-paper panel bring-up (feature `display-bringup`): drive the SSD1677 on
    // SPI1/CN7 directly, show a test pattern, deep-sleep. Runs first so it works even
    // with no SD card. Consumes SPI1 + PA5/PA7/PA6/PD14/PD15/PB9 (all distinct from
    // the SD's SPI3/PC9-12); blocking SPI, so no DMA channel. ---
    #[cfg(all(feature = "display-bringup", not(feature = "eink-bench")))]
    display_bringup::run(p.SPI1, p.PA5, p.PA7, p.PD14, p.PD15, p.PA6, p.PB9).await;

    // E-ink benchmark runner (feature `eink-bench`): times the refresh modes over RTT,
    // then falls through to the normal boot (SD is a different bus, no conflict).
    #[cfg(feature = "eink-bench")]
    eink_bench::run(p.SPI1, p.PA5, p.PA7, p.PD14, p.PD15, p.PA6, p.PB9).await;

    // Real e-ink panel (normal boot): init the SSD1677 on SPI1/CN7 now. The main loop
    // renders the App's now_playing onto it. A non-responding panel degrades to
    // "no display" (logged) rather than failing the boot — storage is what's required.
    // The driver holds a 16.8 KiB framebuffer by value; keep it OFF the main-task stack
    // (in a StaticCell) so the per-tick render/decode stack has that headroom — a
    // local `epd` on the stack tipped the stack budget and HardFaulted the render.
    #[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
    let mut epd: Option<&'static mut display::BoardEpd> =
        match display::build(p.SPI1, p.PA5, p.PA7, p.PD14, p.PD15, p.PA6, p.PB9).await {
            Some(e) => {
                obs::info!("board-h7a3: e-ink panel initialised (SSD1677 on SPI1/CN7)");
                Some(EPD_CELL.init(e))
            }
            None => {
                obs::warn!("board-h7a3: e-ink panel did not respond — running without display");
                None
            }
        };

    // Loading screen: the moment the panel is up — before the slower SD mount + boot
    // doctor below — paint the Soul mark so the user sees the device coming up, not a
    // blank panel. One full refresh; the panel is bistable, so it then holds the image
    // with no power until the boot screens or the app loop redraw over it.
    #[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
    if let Some(epd) = epd.as_deref_mut() {
        let mut d = display::BoardDisplay;
        let _ = dap_core::screens::loading::render(&mut d);
        display::present(epd, RefreshAction::Full).await;
        obs::info!("board-h7a3: loading screen shown");
    }

    // --- Storage slice bring-up: probe the PmodMicroSD over SPI3 ---
    // Pins are declared once in the dev-board profile `dap_hw_spec::devboard::SD_SPI3`
    // (ADR 0007: the NUCLEO board has no `.ato`, so its hand-wiring lives in one gated
    // place). The whole bus sits on the black CN8 Zio header (SDMMC row) so every jumper
    // grips: SPI3's alternate SCK/MISO/MOSI = PC10/PC11/PC12 (SDMMC_D2/D3/CK, broken out
    // directly on CN8 with no solder bridge), CS a plain GPIO on PC9. The embassy singletons
    // below MUST match the profile — `the_devboard_pins_the_board_uses_are_declared_in_the_profile`
    // fails the build if they drift. [See docs/hardware/BOARD-H7A3-REFERENCE.md.]
    for dpin in devboard::SD_SPI3 {
        obs::info!(
            "board-h7a3: sd pin {=str} = {=str} ({=str})",
            dpin.signal,
            dpin.pin,
            dpin.header
        );
    }
    // 400 kHz = SD init-safe clock. `new_blocking` arg order is (peri, sck, mosi, miso, config).
    let mut spi_cfg = SpiConfig::default();
    spi_cfg.frequency = Hertz(devboard::SD_SPI_INIT_HZ);
    let spi = Spi::new_blocking(p.SPI3, p.PC10, p.PC12, p.PC11, spi_cfg);
    let cs = Output::new(p.PC9, Level::High, Speed::VeryHigh);
    obs::info!(
        "board-h7a3: SPI3 @ {=u32} Hz init on CN8 (PC10 SCK / PC12 MOSI / PC11 MISO), CS = PC9 — probing microSD",
        devboard::SD_SPI_INIT_HZ
    );

    // Build the real storage port: mount the card, resolve the first track's name, and
    // construct the reused `storage-fat32` SdStorage. Storage is now REQUIRED (the App
    // is generic over `SdStorage`), so a mount/format/empty-card failure is logged and
    // the board parks — there is nothing to play without a card. `mount_sd` and
    // `list_and_pick_first` already log the specific failure before we park.
    let Some(vm) = mount_sd(spi, cs) else {
        obs::error!("board-h7a3: no SD card — storage is required; parking");
        park().await
    };

    // Dev-only storage benchmark (feature `bench`): TTFB + sustained throughput over RTT,
    // reading the largest file via the shared `&'static` VolumeManager. Run HERE, before
    // `SdStorage::new` holds volume 0 open (embedded-sdmmc won't open a volume twice); the
    // bench opens/reads/closes its own. The SPI is already at the active clock (mount_sd
    // re-clocked and verified it), disclosed to the bench via ACTIVE_SD_HZ.
    #[cfg(feature = "bench")]
    bench::run(vm, ACTIVE_SD_HZ.load(core::sync::atomic::Ordering::Relaxed));

    let Some(names) = list_and_pick_first(vm) else {
        obs::error!("board-h7a3: no readable files on card — parking");
        park().await
    };
    let storage = match SdStorage::new(vm, VolumeIdx(0), names) {
        Ok(s) => s,
        Err(e) => {
            obs::error!("sd: SdStorage::new failed: {}", defmt::Debug2Format(&e));
            park().await
        }
    };

    // Open the card-baked `.soulidx` catalog NOW, while `storage` is still ours (the
    // `&self` borrow ends here, before `storage` moves into the App below). An
    // un-baked card has no `.soulidx` → `Err`, handled with a fixture fallback later.
    let index_source = storage.open_index_source();

    // Controls input (the real GPIO `Controls` port, replacing `StubControls`): the
    // HW-040 rotary encoder on TIM3 quadrature mode (A = PC6/CH1, B = PC7/CH2) with
    // its active-low switch on PB15, plus the active-HIGH on-board B1 on PC13. All
    // pins are declared in `dap_hw_spec::devboard::CONTROLS` (ADR 0007 drift gate).
    // Rotate moves the list selection; a press advances / a long press toggles the
    // header toolbar (`App::map_input`). Internal pull-ups on the encoder A/B are
    // robust whether or not the HW-040 board carries its own; the switch (active-low)
    // and B1 (active-high) pulls match their polarity.
    for dpin in devboard::CONTROLS {
        obs::info!(
            "board-h7a3: controls pin {=str} = {=str} ({=str})",
            dpin.signal,
            dpin.pin,
            dpin.header
        );
    }
    let qei_cfg = QeiConfig {
        ch1_pull: Pull::Up,
        ch2_pull: Pull::Up,
        mode: QeiMode::Mode3, // x4 counting (both edges of both channels)
        auto_reload: u16::MAX,
    };
    let qei = Qei::new(p.TIM3, p.PC6, p.PC7, qei_cfg);
    let board_controls = controls::BoardControls::new(
        qei,
        Input::new(p.PB15, Pull::Up),   // encoder switch, active-low
        Input::new(p.PC13, Pull::Down), // on-board B1, active-high
    );

    // `init_with` (not `init`) so the large `App` is constructed in-place inside
    // `APP_CELL`'s storage rather than built on `main`'s stack and moved — the
    // documented `StaticCell` guidance for big `T` ("If T is big, [init] is likely
    // to cause stack overflows. Consider init_with instead"). The real `SdStorage`
    // (small, holds a `&'static VolumeManager`) is moved into the closure.
    let app: &'static mut Dap = APP_CELL.init_with(move || {
        App::new(
            StubSink,
            storage,
            StubPower,
            board_controls,
            make_display(),
            AppConfig::default(),
            board_scratch,
        )
    });
    obs::info!("board-h7a3: App constructed (real SD storage + stub audio/power/controls/display)");

    // Boot doctor: run every unit health check + the storage->decode integration check
    // and log the one-glance summary. This replaces the old ad-hoc storage probe —
    // `run_doctor` exercises the same SPI -> FAT32 -> SdSource path, now structured.
    let health = app.run_doctor();
    obs::info!(
        "board-h7a3: boot doctor worst={=u8} (0=ok,1=degraded,2=failed)",
        health.worst().rank()
    );

    // Healthcheck UX: if the doctor found trouble, surface it on the panel with a
    // diagnostic code the user can quote to support (the Soul Audio Player app reads
    // the full SD report — a follow-up once the storage port grows a write path).
    // `diagnostic_code` is `None` when everything is Ok, so a healthy boot skips this
    // entirely. We hold the screen briefly, then continue in best-effort mode rather
    // than bricking — a failed check can still leave the device partly usable, and the
    // user already has the code on screen.
    #[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
    if let Some(code) = health.diagnostic_code() {
        obs::warn!("board-h7a3: boot health {}", code.as_str());
        if let Some(epd) = epd.as_deref_mut() {
            let mut d = display::BoardDisplay;
            let view = dap_core::screens::health::HealthView {
                code: code.as_str(),
                failed: health.worst().rank() >= 2,
            };
            let _ = dap_core::screens::health::render(&mut d, &view);
            display::present(epd, RefreshAction::Full).await;
            Timer::after(Duration::from_secs(4)).await;
        }
    }

    // Queue track 0 against the real SD storage. `open(0)` now succeeds (the card has
    // files), so the engine's poll_open/open/provide chain runs for real each tick; if
    // track 0 is not a decodable audio file the decode errors and `App::tick` swallows
    // it into `TickOutcome::pump` — the transport still ticks. The boot doctor above
    // already confirmed the storage->decode handoff.
    app.set_queue(1, 0);
    obs::info!("board-h7a3: queue armed");

    let mut last_render_ms: Option<u64> = None;
    let mut now_ms: u64 = 0;
    const PERIOD_MS: u64 = 20;

    // The music library the UI reads: the real SD-baked `.soulidx` catalog if the
    // card is baked, else a built-in fixture so an un-baked card still shows a
    // browsable list rather than a blank panel.
    let fixture = dap_core::library::FixtureLibrary;
    let sd_library: Option<&'static DapLibrary> = match index_source {
        Ok(src) => {
            obs::info!("board-h7a3: .soulidx catalog opened — browsing the SD library");
            let lib: &'static DapLibrary =
                LIBRARY_CELL.init(dap_core::sd_library::SdLibrary::new(src));
            Some(lib)
        }
        Err(e) => {
            obs::warn!(
                "board-h7a3: no .soulidx catalog ({}) — browsing the built-in fixture library",
                defmt::Debug2Format(&e)
            );
            None
        }
    };
    let library: &dyn dap_core::library::Library = match sd_library {
        Some(lib) => lib,
        None => &fixture,
    };

    // Land on the Albums list so the panel opens straight into the routed library
    // browse view (the clearest on-device proof of the data path) rather than the
    // empty now-playing screen.
    app.set_screen(dap_core::nav::Screen::Albums);

    loop {
        // The one run-loop step this board and `dap-sim`'s
        // `tests/firmware_step.rs` both call -- see `dap_core::firmware`'s
        // module docs ("test what you ship").
        let outcome = firmware::step(app, now_ms, &mut last_render_ms, library);

        if outcome.tick.play_pause_toggled {
            obs::info!("board-h7a3: play/pause toggled");
        }
        if outcome.tick.track_advanced {
            obs::info!("board-h7a3: track advanced");
        }
        if outcome.tick.low_battery {
            obs::info!("board-h7a3: low battery");
        }
        if outcome.tick.critical_shutdown {
            obs::info!("board-h7a3: critical shutdown");
        }
        // The refresh policy (dap_core::display::refresh) decides whether a
        // redrawn frame is worth committing to the panel at all, so log which of
        // the three outcomes happened rather than just "refreshed" — on real
        // hardware the distinction is a 3 s full flash vs a 300 ms partial vs
        // nothing.
        match outcome.render {
            Some(Ok(RefreshAction::Full)) => obs::info!("board-h7a3: display full refresh"),
            Some(Ok(RefreshAction::Partial(_))) => {
                obs::info!("board-h7a3: display partial refresh")
            }
            Some(Ok(RefreshAction::None)) => {
                obs::info!("board-h7a3: frame redrawn, panel unchanged")
            }
            Some(Err(_)) => obs::info!("board-h7a3: display refresh failed"),
            None => {}
        }

        // Commit the rendered frame to the real panel (normal build). `firmware::step`
        // already drew now_playing into `BoardDisplay`'s shared framebuffer and chose
        // the RefreshAction; `present` blits it into the driver and runs the waveform.
        #[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
        if let (Some(epd), Some(Ok(action))) = (epd.as_deref_mut(), outcome.render) {
            display::present(epd, action).await;
        }

        if now_ms.is_multiple_of(5_000) {
            obs::info!(
                "board-h7a3: heartbeat t={=u64}ms volume={=f32} soc_permille={=u16}",
                now_ms,
                app.volume(),
                app.power_soc()
            );
        }

        now_ms = now_ms.saturating_add(PERIOD_MS);
        Timer::after(Duration::from_millis(PERIOD_MS)).await;
    }
}
