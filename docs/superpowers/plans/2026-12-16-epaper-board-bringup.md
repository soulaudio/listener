# E-paper Minimal Panel Bring-up Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. NOTE: Task 3 is an on-hardware validation performed by the controller + user (flash + observe), not a subagent — see its note.

**Goal:** Drive the physically-wired Waveshare 3.7"/SSD1677 panel from `board-h7a3` to show one test pattern via a single full refresh, then deep-sleep it — validating the wiring + the `epd-ssd167x` byte sequence on real silicon.

**Architecture:** A feature-gated (`display-bringup`) `display_bringup` module on `board-h7a3`, called once from the async `main`. It owns SPI1 (async, TX-DMA, 2 MHz) + the 4 GPIOs, builds `Ssd167x<Waveshare37>`, runs `init → draw → refresh_full → sleep` (sleep unconditionally), and logs each step + the 7-item hardware checklist over RTT. No App/`Display`-port integration.

**Tech Stack:** Rust `no_std`, `#![forbid(unsafe_code)]`; embassy-stm32 0.6 (async SPI1 + DMA, GPIO); `epd-ssd167x` (async SSD1677 driver); embedded-graphics 0.8.1 (BinaryColor primitives); embedded-hal-bus 0.3 (`ExclusiveDevice`, async); embassy-time `Delay`; defmt/RTT via `dap_core::obs`.

## Global Constraints

- `board-h7a3` is `#![forbid(unsafe_code)]` — every line must be safe. (ADR 0003)
- **Flash `--release`.** A dev/debug build HardFaults this board (stack overflow building `App`); the dev profile is opt-3-pinned but release is the on-target reference.
- SPI1: mode 0, MSB-first (embassy default), **2 MHz** start (`DISPLAY_SPI_HZ`).
- **`sleep()` MUST be reached on every path** (an energised, un-slept panel after a refresh is permanently damaged — `DISPLAY-SSD1677-3IN7.md` §5). One-shot: exactly one `refresh_full()`, no refresh loop.
- Panel geometry is **280×480** (`Waveshare37`), driver colour is **`BinaryColor`** (`On` = black). Do NOT touch `StubDisplay`/`RefreshDecider`/the `Display` port — out of scope.
- embedded-graphics version is **0.8.1** (must match `epd-ssd167x`/`eink-ui`).
- Dev-board pins live ONLY in `dap_hw_spec::devboard` (ADR 0007); the existing `the_devboard_pins_the_board_uses_are_declared_in_the_profile` gate (in `dap-arch-tests`) fails the build if `main.rs` names a pin the profile omits.
- Pins (from `docs/hardware/DEV-BOARD-WIRING-PLAN.md` §3): SCK=PA5, MOSI=PA7, CS=PD14, DC=PD15, RST=PA6, BUSY=PB9. No solder-bridge change.

---

### Task 1: `DISPLAY_SPI1` pin profile in `dap_hw_spec::devboard`

**Files:**
- Modify: `dap/hw-spec/src/devboard.rs` (append after `SD_SPI_RUN_HZ`, line 83)
- Test: `dap/hw-spec/src/devboard.rs` (a `#[cfg(test)] mod tests` at end of file)

**Interfaces:**
- Produces: `pub const DISPLAY_SPI1: &[DevPin]` (signals `"SCK" "MOSI" "CS" "DC" "RST" "BUSY"`) and `pub const DISPLAY_SPI_HZ: u32 = 2_000_000;`. Consumed by `main.rs` (Task 2) via `devboard::DISPLAY_SPI1` / `devboard::DISPLAY_SPI_HZ`.

- [ ] **Step 1: Write the failing test** — append to `dap/hw-spec/src/devboard.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_spi1_declares_the_six_signals_on_their_cn7_pins() {
        assert_eq!(DevPin::lookup(DISPLAY_SPI1, "SCK"), Some("PA5"));
        assert_eq!(DevPin::lookup(DISPLAY_SPI1, "MOSI"), Some("PA7"));
        assert_eq!(DevPin::lookup(DISPLAY_SPI1, "CS"), Some("PD14"));
        assert_eq!(DevPin::lookup(DISPLAY_SPI1, "DC"), Some("PD15"));
        assert_eq!(DevPin::lookup(DISPLAY_SPI1, "RST"), Some("PA6"));
        assert_eq!(DevPin::lookup(DISPLAY_SPI1, "BUSY"), Some("PB9"));
        assert_eq!(DISPLAY_SPI1.len(), 6);
        assert_eq!(DISPLAY_SPI_HZ, 2_000_000);
    }
}
```

- [ ] **Step 2: Run it to verify it fails**

Run: `cd dap && cargo test -p dap-hw-spec display_spi1 2>&1 | tail -20`
Expected: FAIL to COMPILE — `cannot find value DISPLAY_SPI1`/`DISPLAY_SPI_HZ`.

- [ ] **Step 3: Add the profile** — insert after line 83 (`pub const SD_SPI_RUN_HZ: u32 = 8_000_000;`):

```rust

/// E-paper display (Waveshare 3.7", SSD1677) over **SPI1**, wired on the **CN7** Zio
/// header (ADR 0007: hand-wired, declared here). Write-only 4-wire: SCK/MOSI are
/// SPI1's PA5/PA7 (AF5); CS/DC/RST are plain GPIO (PD14/PD15/PA6 — PA6 is the ex-MISO
/// pin, unused as a read-less panel); BUSY is a GPIO input (PB9, active-HIGH). No
/// solder-bridge change (factory default keeps LD1 on PB0, leaving PA5 a clean SCK).
/// See `docs/hardware/DEV-BOARD-WIRING-PLAN.md` §3.
pub const DISPLAY_SPI1: &[DevPin] = &[
    DevPin { signal: "SCK",  pin: "PA5",  header: "CN7-10" },
    DevPin { signal: "MOSI", pin: "PA7",  header: "CN7-14" },
    DevPin { signal: "CS",   pin: "PD14", header: "CN7-16" },
    DevPin { signal: "DC",   pin: "PD15", header: "CN7-18" },
    DevPin { signal: "RST",  pin: "PA6",  header: "CN7-12" },
    DevPin { signal: "BUSY", pin: "PB9",  header: "CN7-4"  },
];

/// Display SPI clock, Hz. 2 MHz is conservative for the hand-wired jumper bus (the
/// SSD1677 tolerates ≤20 MHz write; a proven build ran ~2.65 Mbit/s). Refresh, not
/// clock, dominates the ~3 s full update. Raise only on a soldered link.
pub const DISPLAY_SPI_HZ: u32 = 2_000_000;
```

- [ ] **Step 4: Run the test to verify it passes**

Run: `cd dap && cargo test -p dap-hw-spec display_spi1 2>&1 | tail -20`
Expected: PASS (`test result: ok. 1 passed`).

- [ ] **Step 5: Commit**

```bash
git add dap/hw-spec/src/devboard.rs
git commit -m "feat(hw-spec): add the DISPLAY_SPI1 dev-board pin profile (CN7)"
```

---

### Task 2: `display_bringup` module + deps/feature + wire into `main`

**Files:**
- Modify: `dap/board-h7a3/Cargo.toml` (new `display-bringup` feature + deps)
- Create: `dap/board-h7a3/src/display_bringup.rs`
- Modify: `dap/board-h7a3/src/main.rs` (module decl + the `run` call + pin-log loop)

**Interfaces:**
- Consumes: `dap_hw_spec::devboard::{DISPLAY_SPI1, DISPLAY_SPI_HZ}` (Task 1); `epd_ssd167x::{Ssd167x, Waveshare37}`; embassy SPI1/GPIO/DMA peripherals from `main`'s `Peripherals`.
- Produces: `pub async fn run(spi1, sck, mosi, tx_dma, cs, dc, rst, busy)` — drives the full bring-up; returns `()` (logs outcomes over RTT, never panics).

- [ ] **Step 1: Add deps + feature** — in `dap/board-h7a3/Cargo.toml`:

Add to `[features]` (after the `bench = []` line):
```toml
# Dev-only e-paper panel bring-up (Waveshare 3.7"/SSD1677 on SPI1/CN7): init the
# panel, draw a test pattern, one full refresh, then deep-sleep. Not a shipped boot.
# Always built together with `hardware`.
display-bringup = ["hardware", "dep:epd-ssd167x", "dep:embedded-graphics"]
```

Add to `[dependencies]` (after `embedded-hal`):
```toml
# Async SSD1677 driver (Phase E display). `defmt` routes its DisplayError through RTT.
epd-ssd167x = { path = "../epd-ssd167x", features = ["defmt"], optional = true }
# BinaryColor primitives for the bring-up test pattern. Pinned to the driver's 0.8.1.
embedded-graphics = { version = "0.8.1", optional = true }
```

Change the existing `embedded-hal-bus` line to enable its async `ExclusiveDevice`:
```toml
embedded-hal-bus = { version = "0.3", features = ["async"], optional = true }
```

- [ ] **Step 2: Verify the feature resolves + compiles (empty module)** — create `dap/board-h7a3/src/display_bringup.rs` with the full module (below), then build. First, the module:

```rust
//! Dev-only e-paper panel bring-up (feature `display-bringup`). Drives the
//! Waveshare 3.7" (SSD1677) HAT on SPI1/CN7 directly from the async `main`: init →
//! draw a test pattern → one full refresh → deep-sleep. Validates the wiring + the
//! `epd-ssd167x` byte sequence on silicon; it does NOT touch the `App` display port.
//!
//! SAFETY: `sleep()` is reached on every path — an energised panel left un-slept
//! after a refresh is permanently damaged (docs/hardware/DISPLAY-SSD1677-3IN7.md §5).

use embassy_stm32::gpio::{Input, Level, Output, Pull, Speed};
use embassy_stm32::mode::Async;
use embassy_stm32::spi::{Config as SpiConfig, Spi};
use embassy_stm32::time::Hertz;
use embassy_time::Delay;
use embedded_hal_bus::spi::ExclusiveDevice;

use embedded_graphics::mono_font::{ascii::FONT_10X20, MonoTextStyle};
use embedded_graphics::pixelcolor::BinaryColor;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Line, PrimitiveStyle, PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::Text;

use epd_ssd167x::{DisplayDriver, DisplayError, Ssd167x, Waveshare37};

use dap_core::obs;
use dap_hw_spec::devboard;

/// One-shot panel bring-up. `spi1`/`sck`/`mosi`/`tx_dma` are the SPI1 peripheral +
/// PA5/PA7 + a free DMA channel; `cs`/`dc`/`rst`/`busy` are PD14/PD15/PA6/PB9.
#[allow(clippy::too_many_arguments)]
pub async fn run(
    spi1: embassy_stm32::peripherals::SPI1,
    sck: embassy_stm32::peripherals::PA5,
    mosi: embassy_stm32::peripherals::PA7,
    tx_dma: embassy_stm32::peripherals::DMA1_CH0,
    cs: embassy_stm32::peripherals::PD14,
    dc: embassy_stm32::peripherals::PD15,
    rst: embassy_stm32::peripherals::PA6,
    busy: embassy_stm32::peripherals::PB9,
) {
    for dpin in devboard::DISPLAY_SPI1 {
        obs::info!(
            "display: pin {=str} = {=str} ({=str})",
            dpin.signal,
            dpin.pin,
            dpin.header
        );
    }

    let mut cfg = SpiConfig::default();
    cfg.frequency = Hertz(devboard::DISPLAY_SPI_HZ);
    // Write-only (no MISO): SCK=PA5, MOSI=PA7, TX-DMA. Mode 0 / MSB-first = embassy default.
    let bus: Spi<'static, Async> = Spi::new_txonly(spi1, sck, mosi, tx_dma, cfg);
    let cs = Output::new(cs, Level::High, Speed::VeryHigh);
    // ExclusiveDevice::new only fails setting CS; embassy Output is Infallible.
    let dev = match ExclusiveDevice::new(bus, cs, Delay) {
        Ok(d) => d,
        Err(e) => match e {},
    };

    let dc = Output::new(dc, Level::Low, Speed::VeryHigh);
    let rst = Output::new(rst, Level::High, Speed::VeryHigh);
    let busy = Input::new(busy, Pull::None);

    let mut epd = Ssd167x::<Waveshare37, _, _, _, _, _>::new(dev, dc, rst, busy, Delay);
    obs::info!(
        "display: SPI1 @ {=u32} Hz, Waveshare37 280x480 — init",
        devboard::DISPLAY_SPI_HZ
    );

    if let Err(e) = epd.init().await {
        obs::error!("display: init failed: {}", e);
        let _ = epd.sleep().await; // nothing is energised, but keep the panel parked
        return;
    }
    obs::info!("display: init ok");

    if let Err(e) = draw_test_pattern(&mut epd) {
        obs::error!("display: draw failed: {}", e);
    }

    let refreshed = epd.refresh_full().await;
    match &refreshed {
        Ok(()) => obs::info!("display: full refresh ok (~3s) — pattern should be visible"),
        Err(e) => obs::error!("display: full refresh failed: {}", e),
    }

    // SAFETY-CRITICAL: always deep-sleep, regardless of the refresh outcome.
    match epd.sleep().await {
        Ok(()) => obs::info!("display: deep sleep (0x10<-0x03) — panel parked"),
        Err(e) => obs::error!("display: sleep failed: {}", e),
    }

    obs::info!("display: --- hardware-validate checklist (observe the panel) ---");
    obs::info!("display:  1 full-width border all 4 edges drawn (X-window fill)?");
    obs::info!("display:  2 top-LEFT 20px square (not mirrored to bottom-left)?");
    obs::info!("display:  4 border crisp (0x3C<-0x01 LUT1)?");
    obs::info!("display:  5 contrast/ghosting ok (booster 5th byte 0x80)?");
    obs::info!("display:  7 refresh={} sleep entered — stable, low-power?", refreshed.is_ok());
}

/// Draw the bring-up pattern into the driver's BinaryColor framebuffer (sync; the
/// pixels are pushed by the caller's `refresh_full`). `On` = black.
fn draw_test_pattern<D>(target: &mut D) -> Result<(), DisplayError>
where
    D: DrawTarget<Color = BinaryColor, Error = DisplayError> + OriginDimensions,
{
    let size = target.size(); // 280 x 480
    let (w, h) = (size.width as i32, size.height as i32);

    // 2-px full-perimeter border (full-width X-window fill, no edge clip).
    Rectangle::new(Point::new(0, 0), size)
        .into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(BinaryColor::On)
                .stroke_width(2)
                .build(),
        )
        .draw(target)?;

    // Two corner-to-corner diagonals (full-area addressing).
    let thin = PrimitiveStyle::with_stroke(BinaryColor::On, 1);
    Line::new(Point::new(0, 0), Point::new(w - 1, h - 1))
        .into_styled(thin)
        .draw(target)?;
    Line::new(Point::new(w - 1, 0), Point::new(0, h - 1))
        .into_styled(thin)
        .draw(target)?;

    // Asymmetric filled marker: top-LEFT only — orientation / vertical-mirror check.
    Rectangle::new(Point::new(6, 6), Size::new(20, 20))
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
        .draw(target)?;

    // Text (proves glyphs render + are not mirrored).
    let font = MonoTextStyle::new(&FONT_10X20, BinaryColor::On);
    Text::new("SOUL AUDIO", Point::new(40, h / 2 - 10), font).draw(target)?;
    Text::new("3.7\" EPD OK", Point::new(40, h / 2 + 20), font).draw(target)?;

    Ok(())
}
```

- [ ] **Step 3: Wire into `main`** — in `dap/board-h7a3/src/main.rs`:

(a) Add the module declaration next to the existing `#[cfg(feature = "bench")] mod bench;` (near line 39):
```rust
#[cfg(feature = "display-bringup")]
mod display_bringup;
```

(b) Call it once, immediately after `obs::info!("board-h7a3: boot");` (line 450), BEFORE the storage slice — so the panel test runs even if the SD is absent:
```rust
    #[cfg(feature = "display-bringup")]
    display_bringup::run(
        p.SPI1, p.PA5, p.PA7, p.DMA1_CH0, p.PD14, p.PD15, p.PA6, p.PB9,
    )
    .await;
```

- [ ] **Step 4: Build (release) + drift-gate + clippy — verify it compiles clean for the target**

Run (compile for target with the feature):
```bash
cd dap && cargo build --release -p board-h7a3 --target thumbv7em-none-eabihf --features display-bringup,bench 2>&1 | tail -6
```
Expected: `Finished \`release\``. (If embassy names the DMA channel differently for H7A3, the error names the valid channels — pick a free one; SD uses blocking SPI3, so DMA1_CH0 is free.)

Run (the drift-gate now sees the new pins in main.rs):
```bash
cd dap && cargo test -p dap-arch-tests the_devboard_pins_the_board_uses_are_declared_in_the_profile 2>&1 | tail -6
```
Expected: PASS (the DISPLAY_SPI1 profile from Task 1 declares PA5/PA7/PD14/PD15/PA6/PB9).

Run (clippy, workspace, as the pre-commit hook will):
```bash
cd dap && cargo clippy -p board-h7a3 --target thumbv7em-none-eabihf --features display-bringup,bench 2>&1 | tail -8
```
Expected: `Finished` with no warnings.

- [ ] **Step 5: Commit**

```bash
git add dap/board-h7a3/Cargo.toml dap/board-h7a3/Cargo.lock dap/board-h7a3/src/display_bringup.rs dap/board-h7a3/src/main.rs
git commit -m "feat(board-h7a3): e-paper panel bring-up over SPI1 (feature display-bringup)"
```

---

### Task 3: On-hardware validation (controller + user — NOT a subagent)

**This task runs on the physical board. No code; it flashes release and walks the checklist. A subagent cannot see the panel — the controller flashes and the user observes.**

**Files:** none (may update `docs/hardware/DISPLAY-SSD1677-DRIVER-CORRELATION.md` §5 with ✓/notes afterward).

- [ ] **Step 1: Flash release + stream RTT**

```bash
cd dap && cargo build --release -p board-h7a3 --target thumbv7em-none-eabihf --features display-bringup,bench
timeout 40 probe-rs run --chip STM32H7A3ZITxQ target/thumbv7em-none-eabihf/release/board-h7a3 2>&1 | tail -60
```
Expected RTT: `display: pin ...` ×6 → `display: init ok` → `display: full refresh ok (~3s)` → `display: deep sleep ... panel parked` → the checklist prompts. (If probe-open "USB error": unplug/replug the ST-LINK USB.)

- [ ] **Step 2: Observe the panel + record the checklist** against what is physically shown: (1) full border on all 4 edges? (2) the 20px square top-LEFT (not mirrored)? (4) border crisp? (5) contrast/ghosting acceptable? (7) image stable after sleep? Note each result.

- [ ] **Step 3: Triage.** If a failure maps to a checklist line, it points at a specific driver byte (see `DISPLAY-SSD1677-DRIVER-CORRELATION.md`: mirror→`GATE_SCAN_REVERSED`/Y path; faint→booster `0x80`→try `0xC0`; border→`0x3C`; no fill→X-window). Fixes to the DRIVER are a separate follow-up (the driver crate), not this bring-up. Record findings; do not loop blind fixes.

- [ ] **Step 4: Capture results** — update `DISPLAY-SSD1677-DRIVER-CORRELATION.md` §5 with the observed ✓/✗ + notes, and commit:
```bash
git add docs/hardware/DISPLAY-SSD1677-DRIVER-CORRELATION.md
git commit -m "docs(display): record first on-hardware SSD1677 checklist results"
```

---

## Self-Review

**1. Spec coverage:** standalone-first (Task 2 drives the driver in async `main`, no port) ✓; `DISPLAY_SPI1` profile (Task 1) ✓; async SPI1 TX-DMA 2 MHz + GPIO (Task 2 Step 2) ✓; `init→draw→refresh_full→sleep`, sleep unconditional (Task 2 module) ✓; test pattern border/diagonals/asymmetric-marker/text (Task 2 `draw_test_pattern`) ✓; feature-gated like `bench` (Task 2 Step 1/3) ✓; 7-item checklist logged + walked (Task 2 + Task 3) ✓; flash release (constraints + Task 2 Step 4 + Task 3) ✓; out-of-scope port/bridge/Gray4/geometry untouched ✓.

**2. Placeholder scan:** none — the one environment-specific value (DMA channel `DMA1_CH0`) is a concrete choice with a stated fallback if the PAC names differ.

**3. Type consistency:** `DISPLAY_SPI1`/`DISPLAY_SPI_HZ` defined in Task 1, consumed verbatim in Task 2; `Ssd167x::<Waveshare37,_,_,_,_,_>::new(dev, dc, rst, busy, Delay)` + `init`/`refresh_full`/`sleep` match the driver API in the spec's reference; `draw_test_pattern` bound `DrawTarget<Color = BinaryColor, Error = DisplayError> + OriginDimensions` matches the driver's impl.
