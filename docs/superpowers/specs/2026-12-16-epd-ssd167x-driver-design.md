# `epd-ssd167x` — configurable SSD1677/SSD2677 e-paper driver (design)

**Status:** approved design, ready for an implementation plan.
**Date:** 2026-12-16.
**Supersedes the v1 driver:** renames + genericizes the current `dap/eink-ssd1677` crate.

## Goal

Rename `eink-ssd1677` → **`epd-ssd167x`**, make the driver generic over the panel
(size, color mode, waveform/LUT) via a compile-time `Panel` trait, and add **real
fast partial refresh** (windowed + dual-plane differential + a genuine fast mode) —
while keeping the production 800×480 panel **byte-for-byte unchanged**. All mono in
v1. `no_std`, async SPI, and `#![forbid(unsafe_code)]` preserved.

## Why

The current driver is hardcoded to the production Good Display **GDEM0397T81P
(800×480, mono)** — wrong resolution for the dev Waveshare **3.7″ (280×480)** panel,
and its "partial" repaints the whole frame (no windowing, no dual-plane, `refresh_fast`
is a no-op alias, the `0x32` custom-LUT command is defined but never sent). To drive
the dev panel *and* get the fast partial refresh a DAP UI needs (stepping progress
bar, scroll-on-action lists at ~2–3 Hz), the driver must become panel-generic and
implement the standard SSD16xx fast-refresh machinery. The firmware above it is
already written for region-partial updates (`RefreshDecider` → `RefreshAction::Partial(Rectangle)`,
`DirtyTracker` yielding dirty rects), so this fills in the back half of an
already-correct design.

## Global constraints (every task inherits these)

- `#![cfg_attr(not(test), no_std)]` + `#![forbid(unsafe_code)]` (ADR 0003).
- Async bus: `embedded_hal_async::spi::SpiDevice` + `embedded_hal_async::delay::DelayNs`;
  blocking `embedded_hal::digital::{OutputPin, InputPin}` for DC/RST/BUSY (unchanged shape).
- No heap / no `alloc`; no nightly features (no `generic_const_exprs`).
- Structured logging only via the `obs` facade if any logging is added (ADR 0017).
- `epd-waveshare` remains BANNED (ADR 0009) — use only as a command/LUT reference.
- `dap/` is its own Cargo workspace — run cargo with `cd dap` first.

## Research basis

Three cited research passes (2026-12-16) back this design; findings live in
`docs/hardware/DISPLAY-SSD1677-3IN7.md` §8 and the specs here. Driver abstraction is
modeled on **`epdsi`** (Rust, already supports SSD1677) + **`ssd1306`** (`DisplaySize`
associated-buffer pattern); fast refresh on **Adafruit_SSD1677 / GxEPD2 / Waveshare /
papyrix-reader / open-x4** (all SSD1677-specific).

---

## Architecture

### 1. The `Panel` trait (compile-time, ZST, const-only)

Lives in the driver crate (e.g. `src/panel.rs`). A zero-sized type per panel carrying
only associated consts + the framebuffer type — no methods, no runtime cost.

```rust
/// Color capability a panel's waveforms support.
pub enum ColorMode { Mono, Gray4 }   // v1 uses Mono; Gray4 reserved for the follow-up.

/// The three waveform tables for a panel that drives LUTs from the MCU (0x32).
/// `None` on `Panel::LUTS` means "use the controller's OTP waveforms via mode-bytes".
pub struct PanelLuts {
    pub full:    &'static [u8],   // GC — full/grayscale-clear
    pub fast:    &'static [u8],   // DU — fast mono, whole frame
    pub partial: &'static [u8],   // A2 — partial mono
}

pub trait Panel {
    const WIDTH: u32;
    const HEIGHT: u32;
    const COLOR_MODE: ColorMode;
    /// Gate scan direction. `true` = Y reversed (`HEIGHT-1-y`), matching GDEM0397T81P today.
    const GATE_SCAN_REVERSED: bool;
    /// RAM-window X origin for panels whose visible area is offset in controller RAM.
    const X_OFFSET: u32;
    /// Data-entry mode byte written to command `0x11` (`0x03` = X inc / Y inc today).
    const DATA_ENTRY_MODE: u8;
    /// `None` ⇒ OTP waveforms selected by mode-byte to `0x22`; `Some` ⇒ MCU-loaded LUTs via `0x32`.
    const LUTS: Option<PanelLuts>;
    /// Mode-bytes for the OTP path (ignored when `LUTS` is `Some`). Panel-specific.
    const OTP_FULL: u8;      // GDEM0397T81P: 0xF7 (current UPDATE_FULL — regression-locked)
    const OTP_FAST: u8;      // fast mode-byte; GDEM0397T81P fast is unused today (the 0xD7 const is test-only), so 0xC7 (Waveshare ref) is NOT regression-critical
    const OTP_PARTIAL: u8;   // GDEM0397T81P: 0xFC (current UPDATE_PARTIAL — regression-locked)
    /// Framebuffer, sized exactly for this panel at 1bpp. `Blank` builds `[0xFF; N]` (white).
    type Buffer: AsMut<[u8]> + Blank;
}
```

`Blank` is a tiny local safe trait (`fn blank() -> Self`) with a blanket
`impl<const N: usize> Blank for [u8; N]` returning `[0xFF; N]` (the panel's white) — no
`generic_const_exprs`, no unsafe. A `const fn mono_len(w: u32, h: u32) -> usize =
((w as usize + 7) / 8) * h as usize` computes each panel's byte count (row-aligned so
sub-8-multiple widths never truncate; 280 is clean = 35 bytes/row).

### 2. The two panels

```rust
pub struct Gdem0397t81p;   // production — behavior-preserving
impl Panel for Gdem0397t81p {
    const WIDTH: u32 = 800;  const HEIGHT: u32 = 480;
    const COLOR_MODE: ColorMode = ColorMode::Mono;
    const GATE_SCAN_REVERSED: bool = true;     // keeps today's y_to_ram
    const X_OFFSET: u32 = 0;  const DATA_ENTRY_MODE: u8 = 0x03;
    const LUTS: Option<PanelLuts> = None;       // OTP — byte-identical to today
    const OTP_FULL: u8 = 0xF7; const OTP_FAST: u8 = 0xC7; const OTP_PARTIAL: u8 = 0xFC;
    type Buffer = [u8; 48_000];                 // (800/8)*480
}

pub struct Waveshare37;    // dev — Waveshare 3.7" 280×480
impl Panel for Waveshare37 {
    const WIDTH: u32 = 280;  const HEIGHT: u32 = 480;
    const COLOR_MODE: ColorMode = ColorMode::Mono;   // v1 mono; 4-gray is the follow-up
    const GATE_SCAN_REVERSED: bool = true;
    const X_OFFSET: u32 = 0;  const DATA_ENTRY_MODE: u8 = 0x03;
    const LUTS: Option<PanelLuts> = Some(WS37_1GRAY); // 3.7" needs 0x32 LUTs (GC/DU/A2)
    const OTP_FULL: u8 = 0xF7; const OTP_FAST: u8 = 0xC7; const OTP_PARTIAL: u8 = 0xFC;
    type Buffer = [u8; 16_800];                 // (280/8)*480
}
```

The Waveshare mono LUT tables (`WS37_1GRAY.{full,fast,partial}`) are ported from the
public **`waveshareteam/e-Paper` C reference** (`EPD_3in7.c`: `lut_1Gray_GC` /
`lut_1Gray_DU` / `lut_1Gray_A2`, 105-byte tables) — a command/LUT *reference*, not a
dependency; `epd-waveshare` stays banned (ADR 0009).

Each `Panel` also exposes `const SPEC: &'static eink_specs::DisplaySpec` pointing at
its matching descriptor (`GDEM0397T81P`, and a new `WAVESHARE_37` added to `eink-specs`)
so the hardware driver and the sim/refresh-policy descriptors can't drift.

### 3. The generic driver

```rust
pub struct Ssd167x<P: Panel, SPI, DC, RST, BUSY, DELAY> {
    framebuffer: P::Buffer,   // was [u8; FRAMEBUFFER_SIZE_1BPP]
    // ... spi, dc, rst, busy, delay, _panel: PhantomData<P>
}
```

Every `DISPLAY_WIDTH`/`DISPLAY_HEIGHT`/`FRAMEBUFFER_SIZE_1BPP` module const is replaced
by `P::WIDTH`/`P::HEIGHT`/`P::Buffer`. `y_to_ram` becomes
`if P::GATE_SCAN_REVERSED { P::HEIGHT-1-y } else { y }` and applies `P::X_OFFSET`. The
`init()` gate-count bytes derive from `P::HEIGHT-1` (today's hardcoded `0xDF,0x01`=479
is the `P::HEIGHT=480` case). SSD2677 is register-compatible — documented, not a separate type.

The struct is renamed `Ssd1677` → `Ssd167x`; the `Command` enum, `DisplayError`, update
flags, and the self-contained driver traits (`DisplayDriver`/`EinkDisplay`/`DisplayInfo`/
`RefreshMode`) are retained.

### 4. Fast-refresh mechanics

- **`refresh_full()` / `refresh_fast()`** — whole-frame. If `P::LUTS` is `Some`, write
  `.full`/`.fast` via `0x32`; else select the OTP byte (`P::OTP_FULL`/`P::OTP_FAST`) to
  `0x22`. Then `0x20` (Master Activation), BUSY-wait. `refresh_fast` becomes a *real*
  fast path, not today's alias to partial.
- **`refresh_partial(area: Rectangle)`** — windowed:
  1. `0x11` = `P::DATA_ENTRY_MODE`;
  2. `0x44` RAM-X range, `0x45` RAM-Y range (X start/end in **bytes**, Y-reversed per `P`);
  3. `0x4E`/`0x4F` cursor;
  4. write only the region's bytes to `0x24`;
  5. partial waveform (`P::LUTS.partial` via `0x32`, or `P::OTP_PARTIAL` to `0x22`);
  6. `0x20`, BUSY-wait.
  **X and width are validated to 8-px byte alignment** — out-of-alignment or
  out-of-bounds returns a typed `DisplayError` (no panic; callers round via the
  `DirtyTracker`/an align helper). Y and height are per-line.
- **Dual-plane differential** — the SSD16xx clean-partial mechanism: new frame →
  `0x24` (`WriteRamBW`), and the just-shown frame is synced into `0x26` (`WriteRamRed`)
  as the comparison baseline. Skipping the old-plane sync is the #1 ghosting bug
  (confirmed across Adafruit/GxEPD2/Waveshare/papyrix), so it is part of every refresh.
- **Policy stays in `dap_core::display::refresh`** — the driver is mechanism only
  (`full`/`fast`/`partial`); the full-every-N / min-interval / coalesce-unchanged
  decisions remain in `RefreshDecider` (already present, panel-coupled via `eink_specs`).

### 5. Color + buffer (v1)

Both panels present `DrawTarget<Color = BinaryColor>` (1bpp), exactly as today. Buffer
is the associated `type Buffer = [u8; N]` with `N = mono_len(W, H)`. **Gray4
(dual-bit-plane `0x24`/`0x26` + a 4-gray LUT + a `DrawTarget<Color = Gray4>` impl) is an
explicit follow-up**, not v1 — the dynamic DAP UI is mono anyway, and 4-gray is the slow
~3 s full-refresh path.

---

## Rename — the exact edit set (keep every gate green)

**Will break the build/CI if missed (code/config):**
- Directory `dap/eink-ssd1677/` → `dap/epd-ssd167x/`.
- `dap/epd-ssd167x/Cargo.toml` `name = "epd-ssd167x"` (+ update `description`).
- `dap/Cargo.toml` `members` entry `"eink-ssd1677"` → `"epd-ssd167x"`.
- `dap/Cargo.lock` package name (regenerated by cargo).
- `dap/arch-tests/tests/obs_logging.rs:15` — `"eink-ssd1677/src"` → `"epd-ssd167x/src"` (ADR 0017 scan path).
- `tools/check-forbid-unsafe.sh:51` — `"eink-ssd1677:dap/eink-ssd1677/src/lib.rs"` → new path (ADR 0003 gate) + comments L18/L49.
- `deny.toml:54` — the `epd-waveshare` ban reason string references `dap/eink-ssd1677/src/driver.rs`.

**Doc/comment prose sweep:** `dap/epd-ssd167x/src/lib.rs:1`; `dap/core/src/power/peripherals.rs:278`;
root `Cargo.toml:9`; `README.md:53,66`; `CONTRIBUTING.md:41`; `docs/ARCHITECTURE.md:28,95`;
ADRs `0003:15`, `0009:10`, `0017:21`; `.github/workflows/ci-firmware.yml:342` (comment);
`docs/hardware/DISPLAY-SSD1677-3IN7.md`; `docs/bom/{DEV-BOM.md,dev-parts.json}`; and the
older plans/specs that name the crate.

**Gates that must stay green (no behavior change intended):**
- ADR 0009 `epd-waveshare` ban (`deny.toml`, `arch-tests/src/adr.rs` `BANNED_DEPS`,
  `ci-firmware.yml` `cargo tree | grep`).
- ADR 0003 `forbid(unsafe)` list (`check-forbid-unsafe.sh`).
- ADR 0017 obs-logging scan (`obs_logging.rs`).
- `firmware_layering.rs` — `display => ["ports"]`, and the load-bearing `("display",
  "trait Display")` pairing in `core/src/display.rs` (untouched by the driver rename).
- `budget.rs` — `FRAMEBUFFER_BUDGET = 800*480*2/8` (Gray4 production budget) and
  `seams.rs` display↔power numbers (untouched; driver change doesn't move these).

---

## Testing

- **Regression lock (non-negotiable):** re-target the existing byte-level unit tests
  (`driver.rs` test module) over a `Panel` type param, and assert the **`Gdem0397t81p`
  panel emits the identical command/data byte stream** (init sequence, full refresh,
  BUSY polling, Y-reversal, deep-sleep) as the current driver. The 800×480 path must be
  provably unchanged.
- **New `Waveshare37` tests:** dimensions (`spec()`/`size()` = 280×480), `Buffer` length
  (16 800), Y-reversal + `X_OFFSET`, and that `LUTS=Some` drives a `0x32` write.
- **Windowed partial:** for a given `Rectangle`, assert the `0x44/0x45/0x4E/0x4F` bytes;
  assert 8-px X/width validation returns a typed error (not a panic) on misalignment;
  assert only the region's bytes are written to `0x24` and the old-plane `0x26` sync occurs.
- **Fast mode:** assert `refresh_fast` drives the fast waveform (OTP byte or `LUTS.fast`),
  distinct from `refresh_partial`.
- Harness unchanged: `embedded-hal-mock` (eh1 + async) + `tokio` for async tests;
  `no_std` + `forbid(unsafe)` retained; `cargo fmt --all` before done.

## Out of scope (named follow-ups)

1. **Gray4 draw target** — dual-bit-plane framebuffer + 4-gray LUT + `DrawTarget<Color =
   Gray4>` so the driver satisfies the `dap_core::display::Display` port natively.
2. **`board-h7a3` hardware adapter (Phase E)** — wraps the async `Ssd167x` into the sync
   `Display`/`EinkRefresh` port; this is where the async-driver ↔ sync-port reconciliation
   is decided. Not touched here.
3. Custom `0x32` LUT *speed-tuning* beyond the ported Waveshare tables (trimmed/A2+
   waveforms) — only if OTP/stock LUTs ghost unacceptably.
4. Physical wiring / bring-up.

## Open decisions resolved
- Name = `epd-ssd167x` (controller-family; SSD2677 is a register-compatible doc note).
- Config = compile-time type-level `Panel` trait (not a runtime descriptor struct).
- v1 = Core fast-refresh, **mono only**; Gray4 deferred.
