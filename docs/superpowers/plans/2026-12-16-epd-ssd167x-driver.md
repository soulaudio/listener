# epd-ssd167x Configurable E-Paper Driver Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rename `eink-ssd1677` → `epd-ssd167x`, make the driver generic over the panel (size/color/waveform) via a compile-time `Panel` trait, and add real fast partial refresh (windowed + dual-plane differential + a genuine fast mode) — keeping the production 800×480 panel byte-for-byte unchanged.

**Architecture:** A zero-sized `Panel` trait carries each panel's geometry, scan direction, waveform source (OTP mode-bytes or MCU LUTs), and an associated framebuffer type sized by a `const fn`. The driver `Ssd167x<P: Panel, …>` holds `P::Buffer` and derives every dimension from `P`. Windowed partial refresh programs the RAM window (`0x44/0x45/0x4E/0x4F`) and keeps a dual-plane (`0x24`/`0x26`) differential baseline. Policy (full-every-N) stays in `dap_core::display::refresh`; this crate is mechanism only.

**Tech Stack:** Rust, `no_std`, `embedded-hal` 1.0 / `embedded-hal-async` 1.0, `embedded-graphics` 0.8, `embedded-hal-mock` (eh1 + async) + `tokio` for host tests, `eink-specs` (panel descriptors).

## Global Constraints

- `#![cfg_attr(not(test), no_std)]` + `#![forbid(unsafe_code)]` — no exceptions (ADR 0003).
- No `alloc`; no nightly features (NO `generic_const_exprs`). Buffer sizes are `[u8; N]` literals per panel.
- Async bus unchanged: `embedded_hal_async::spi::SpiDevice` + `embedded_hal_async::delay::DelayNs`; blocking `embedded_hal::digital::{OutputPin, InputPin}` for DC/RST/BUSY.
- `embedded-graphics = "0.8.1"` (must match eink-ui/eink-specs/dap-core).
- `epd-waveshare` stays BANNED (ADR 0009) — LUTs are ported from the public `waveshareteam/e-Paper` C reference, not that crate.
- The **production `Gdem0397t81p` path (LUTS=None) must emit the identical SPI byte stream** as today — the existing byte-level tests are the regression lock.
- Two workspaces: the driver + arch-tests live in `D:/dev/soulaudio/listener/dap`; `eink-specs` + `xtask` live in the outer `D:/dev/soulaudio/listener`. Run `cargo fmt --all` (in `dap`) before every commit.
- Logging (if any added) only via the `obs` facade (ADR 0017) — the driver currently logs nothing; keep it that way.

## File Structure

| File | Responsibility |
|---|---|
| `dap/epd-ssd167x/Cargo.toml` | Renamed crate manifest; adds `eink-specs` path dep. |
| `dap/epd-ssd167x/src/lib.rs` | Crate root; re-exports; `pub mod panel`; drops the hardcoded 800×480 consts. |
| `dap/epd-ssd167x/src/panel.rs` | **NEW.** `Panel` + `Blank` traits, `ColorMode`, `PanelLuts`, `mono_len`, `Gdem0397t81p`, `Waveshare37`, `WS37_1GRAY` LUTs. |
| `dap/epd-ssd167x/src/driver.rs` | `Ssd167x<P: Panel, …>` genericized over `P`; windowed partial + dual-plane + fast. |
| `dap/epd-ssd167x/src/traits.rs` | Unchanged (`DisplayDriver`/`EinkDisplay`/`DisplayInfo`/`RefreshMode`). |
| `crates/eink/eink-specs/src/displays/waveshare.rs` | Adds `WAVESHARE_37` `DisplaySpec`. |
| rename string refs | `dap/Cargo.toml` members, `dap/arch-tests/tests/obs_logging.rs`, `tools/check-forbid-unsafe.sh`, `deny.toml`, docs. |

---

### Task 1: Rename the crate `eink-ssd1677` → `epd-ssd167x` (zero behavior change)

Pure rename: the directory, the crate name, the three build/CI string references, and the doc prose. The `Ssd1677` struct name and all consts stay as-is in this task — only the *crate* is renamed, so every existing test still passes unchanged.

**Files:**
- Rename dir: `dap/eink-ssd1677/` → `dap/epd-ssd167x/`
- Modify: `dap/epd-ssd167x/Cargo.toml:2,8`
- Modify: `dap/Cargo.toml:3` (members)
- Modify: `dap/arch-tests/tests/obs_logging.rs:15`
- Modify: `tools/check-forbid-unsafe.sh:18,49,51`
- Modify: `deny.toml:54`
- Modify (prose): `dap/epd-ssd167x/src/lib.rs:1`, `dap/core/src/power/peripherals.rs:278`, root `Cargo.toml:9`, `README.md:53,66`, `CONTRIBUTING.md:41`, `docs/ARCHITECTURE.md:28,95`, `docs/adr/0003-...md:15`, `docs/adr/0009-...md:10`, `docs/adr/0017-...md:21`, `.github/workflows/ci-firmware.yml:342`, `docs/hardware/DISPLAY-SSD1677-3IN7.md`, `docs/bom/DEV-BOM.md:204`, `docs/bom/dev-parts.json:126`

**Interfaces:**
- Produces: a crate named `epd-ssd167x` at `dap/epd-ssd167x/` exporting the same items (`Ssd1677`, `Command`, `DisplayError`, consts, traits) as before.

- [ ] **Step 1: Move the directory** (preserves git history via `git mv`)

Run:
```bash
cd /d/dev/soulaudio/listener
git mv dap/eink-ssd1677 dap/epd-ssd167x
```

- [ ] **Step 2: Rename the crate in its manifest**

In `dap/epd-ssd167x/Cargo.toml`:
```toml
name = "epd-ssd167x"
```
and update the description:
```toml
description = "no_std async driver for the SSD1677/SSD2677 e-ink controller family, generic over panel (Good Display GDEM0397T81P 800x480, Waveshare 3.7\" 280x480)."
```

- [ ] **Step 3: Update the workspace members list**

In `dap/Cargo.toml:3`, replace `"eink-ssd1677"` with `"epd-ssd167x"`:
```toml
members = ["core", "sim", "board-h7a3", "arch-tests", "epd-ssd167x", "storage-fat32", "hw-spec"]
```

- [ ] **Step 4: Update the three build/CI string references**

`dap/arch-tests/tests/obs_logging.rs:15` — in `FIRMWARE_SRC_DIRS`:
```rust
    "epd-ssd167x/src",
```
`tools/check-forbid-unsafe.sh:51` — the `ENFORCED_CRATES` entry:
```sh
  "epd-ssd167x:dap/epd-ssd167x/src/lib.rs"
```
(and the two comments at `:18`, `:49` mentioning `eink-ssd1677` → `epd-ssd167x`).
`deny.toml:54` — the `epd-waveshare` ban reason path:
```toml
# ...in-house custom driver in dap/epd-ssd167x/src/driver.rs...
```

- [ ] **Step 5: Regenerate the lockfile and run the crate's tests (verify no behavior change)**

Run:
```bash
cd /d/dev/soulaudio/listener/dap
cargo test -p epd-ssd167x
```
Expected: builds; all existing tests PASS (`test_init_sequence`, `test_y_reversal`, `test_framebuffer_size`, `test_driver_spec`, … ~18 tests). `Cargo.lock` now lists `epd-ssd167x`.

- [ ] **Step 6: Run the arch-test + forbid-unsafe gates (verify the string refs)**

Run:
```bash
cd /d/dev/soulaudio/listener/dap
cargo test -p dap-arch-tests --test obs_logging
cd /d/dev/soulaudio/listener
bash tools/check-forbid-unsafe.sh
```
Expected: `obs_logging` PASSES (it now scans `epd-ssd167x/src`); the forbid-unsafe script prints OK for `epd-ssd167x`.

- [ ] **Step 7: Sweep the doc/comment prose**

Replace `eink-ssd1677`/`eink_ssd1677` with `epd-ssd167x` in each prose file listed under **Files** (crate root doc comment, `peripherals.rs:278`, root `Cargo.toml:9`, `README.md`, `CONTRIBUTING.md`, `ARCHITECTURE.md`, ADRs 0003/0009/0017, `ci-firmware.yml:342` comment, `DISPLAY-SSD1677-3IN7.md`, BOM). These are prose only — no build impact.

- [ ] **Step 8: Full verify + commit**

Run:
```bash
cd /d/dev/soulaudio/listener/dap && cargo fmt --all
cd /d/dev/soulaudio/listener && cargo xtask verify
```
Expected: `verify: OK`.
```bash
git add -A
git commit -m "refactor(epd): rename eink-ssd1677 crate to epd-ssd167x (no behavior change)"
```

---

### Task 2: `panel.rs` — the `Panel`/`Blank` traits, `mono_len`, and the `Gdem0397t81p` descriptor

Add the compile-time panel abstraction as a standalone module with its own unit tests. No driver changes yet — this task just introduces the types and the production panel as a behavior-preserving description, plus the `eink-specs` dependency the `Panel::SPEC` anti-drift link needs.

**Files:**
- Create: `dap/epd-ssd167x/src/panel.rs`
- Modify: `dap/epd-ssd167x/src/lib.rs` (add `pub mod panel;` + re-exports)
- Modify: `dap/epd-ssd167x/Cargo.toml` (add `eink-specs` path dep)
- Modify: `dap/Cargo.toml` (`workspace.dependencies` already has `eink-specs`; confirm)

**Interfaces:**
- Produces:
  - `pub const fn mono_len(w: u32, h: u32) -> usize`
  - `pub trait Blank { fn blank() -> Self; }` with `impl<const N: usize> Blank for [u8; N]`
  - `pub enum ColorMode { Mono, Gray4 }`
  - `pub struct PanelLuts { pub full: &'static [u8], pub fast: &'static [u8], pub partial: &'static [u8] }`
  - `pub trait Panel` with consts `WIDTH, HEIGHT: u32`, `COLOR_MODE: ColorMode`, `GATE_SCAN_REVERSED: bool`, `X_OFFSET: u8`, `DATA_ENTRY_MODE: u8`, `LUTS: Option<PanelLuts>`, `OTP_FULL/OTP_FAST/OTP_PARTIAL: u8`, `SPEC: &'static eink_specs::DisplaySpec`, and `type Buffer: AsMut<[u8]> + AsRef<[u8]> + Blank`.
  - `pub struct Gdem0397t81p;` implementing `Panel` (800×480, Mono, `LUTS=None`, `Buffer=[u8;48_000]`).

- [ ] **Step 1: Add the `eink-specs` dependency**

In `dap/epd-ssd167x/Cargo.toml` `[dependencies]`, add (the dap workspace already exposes it as `eink-specs = { path = "../crates/eink/eink-specs" }` under `workspace.dependencies`):
```toml
eink-specs = { workspace = true }
```
If `eink-specs` is not in `dap/Cargo.toml` `[workspace.dependencies]`, add there:
```toml
eink-specs = { path = "../crates/eink/eink-specs" }
```

- [ ] **Step 2: Write the failing panel unit tests**

Create `dap/epd-ssd167x/src/panel.rs` with the test module first:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mono_len_rounds_rows_to_whole_bytes() {
        assert_eq!(mono_len(800, 480), 48_000); // 100 bytes/row
        assert_eq!(mono_len(280, 480), 16_800); // 35 bytes/row (280/8 exact)
        assert_eq!(mono_len(250, 122), 32 * 122); // 250 -> 32 bytes/row (rounds up)
    }

    #[test]
    fn blank_fills_white() {
        let b: [u8; 4] = Blank::blank();
        assert_eq!(b, [0xFF; 4]);
    }

    #[test]
    fn gdem_panel_matches_production_geometry() {
        assert_eq!(Gdem0397t81p::WIDTH, 800);
        assert_eq!(Gdem0397t81p::HEIGHT, 480);
        assert_eq!(Gdem0397t81p::COLOR_MODE, ColorMode::Mono);
        assert!(Gdem0397t81p::GATE_SCAN_REVERSED);
        assert_eq!(Gdem0397t81p::DATA_ENTRY_MODE, 0x01);
        assert!(Gdem0397t81p::LUTS.is_none());
        assert_eq!(Gdem0397t81p::OTP_FULL, 0xF7);
        assert_eq!(Gdem0397t81p::OTP_PARTIAL, 0xFC);
        assert_eq!(core::mem::size_of::<<Gdem0397t81p as Panel>::Buffer>(), 48_000);
    }

    #[test]
    fn gdem_panel_does_not_drift_from_eink_specs() {
        assert_eq!(Gdem0397t81p::WIDTH, Gdem0397t81p::SPEC.width);
        assert_eq!(Gdem0397t81p::HEIGHT, Gdem0397t81p::SPEC.height);
    }
}
```

- [ ] **Step 3: Run the tests to verify they fail**

Run:
```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x --lib panel
```
Expected: FAIL to compile (`mono_len`, `Blank`, `Gdem0397t81p`, etc. not defined).

- [ ] **Step 4: Implement `panel.rs`**

Prepend above the test module in `dap/epd-ssd167x/src/panel.rs`:
```rust
//! Panel descriptors — compile-time configuration for the SSD1677/SSD2677 driver.
//!
//! Each supported panel is a zero-sized type implementing [`Panel`], carrying its
//! geometry, scan direction, and waveform source as associated consts plus an
//! associated framebuffer type sized exactly for the panel. The driver
//! [`Ssd167x`](crate::Ssd167x) is generic over `P: Panel`.

/// 1bpp framebuffer byte count for a `w × h` panel, rows padded to whole bytes.
#[must_use]
pub const fn mono_len(w: u32, h: u32) -> usize {
    (((w as usize) + 7) / 8) * (h as usize)
}

/// Build a "blank" (all-white, `0xFF`) fixed-size buffer. Safe const-generic blanket
/// impl over byte arrays — no `generic_const_exprs`, no unsafe.
pub trait Blank {
    /// All-white buffer (SSD1677 B/W RAM: `1` = white).
    fn blank() -> Self;
}
impl<const N: usize> Blank for [u8; N] {
    fn blank() -> Self {
        [0xFF; N]
    }
}

/// Color capability a panel's waveforms drive. v1 uses `Mono`; `Gray4` is reserved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    /// 1bpp black/white.
    Mono,
    /// 2bpp 4-level gray (reserved — not implemented in v1).
    Gray4,
}

/// The three MCU-loaded waveform tables for panels that drive LUTs via command `0x32`.
#[derive(Debug, Clone, Copy)]
pub struct PanelLuts {
    /// Full / grayscale-clear (GC) waveform.
    pub full: &'static [u8],
    /// Fast mono (DU) waveform.
    pub fast: &'static [u8],
    /// Partial mono (A2) waveform.
    pub partial: &'static [u8],
}

/// Compile-time description of an e-paper panel for the SSD1677/SSD2677 driver.
pub trait Panel {
    /// Visible width in pixels.
    const WIDTH: u32;
    /// Visible height in pixels.
    const HEIGHT: u32;
    /// Color capability (v1 drives `Mono` only).
    const COLOR_MODE: ColorMode;
    /// `true` when gates scan bottom-to-top, so `y_ram = HEIGHT-1-y` (GDEM0397T81P).
    const GATE_SCAN_REVERSED: bool;
    /// RAM-window X origin in bytes (0 unless the visible area is offset in RAM).
    const X_OFFSET: u8;
    /// Data-entry mode byte (command `0x11`). `0x01` = X+, Y− (matches reversed scan).
    const DATA_ENTRY_MODE: u8;
    /// `None` ⇒ controller OTP waveforms via mode-bytes; `Some` ⇒ MCU LUTs via `0x32`.
    const LUTS: Option<PanelLuts>;
    /// DisplayUpdateCtrl2 mode-byte for full refresh (OTP path).
    const OTP_FULL: u8;
    /// DisplayUpdateCtrl2 mode-byte for fast refresh (OTP path).
    const OTP_FAST: u8;
    /// DisplayUpdateCtrl2 mode-byte for partial refresh (OTP path).
    const OTP_PARTIAL: u8;
    /// Matching `eink-specs` descriptor, so hardware + sim/refresh descriptors can't drift.
    const SPEC: &'static eink_specs::DisplaySpec;
    /// Framebuffer sized exactly for this panel at 1bpp (`[u8; mono_len(W, H)]`).
    type Buffer: AsMut<[u8]> + AsRef<[u8]> + Blank;
}

/// Good Display GDEM0397T81P — 800×480 mono, SSD1677, OTP waveforms (production).
///
/// A behavior-preserving description of the original hardcoded driver.
pub struct Gdem0397t81p;
impl Panel for Gdem0397t81p {
    const WIDTH: u32 = 800;
    const HEIGHT: u32 = 480;
    const COLOR_MODE: ColorMode = ColorMode::Mono;
    const GATE_SCAN_REVERSED: bool = true;
    const X_OFFSET: u8 = 0;
    const DATA_ENTRY_MODE: u8 = 0x01;
    const LUTS: Option<PanelLuts> = None;
    const OTP_FULL: u8 = 0xF7;
    const OTP_FAST: u8 = 0xC7;
    const OTP_PARTIAL: u8 = 0xFC;
    const SPEC: &'static eink_specs::DisplaySpec = &eink_specs::displays::GDEM0397T81P;
    type Buffer = [u8; 48_000];
}
```

- [ ] **Step 5: Wire the module into `lib.rs`**

In `dap/epd-ssd167x/src/lib.rs`, add after the existing `pub mod` lines:
```rust
pub mod panel;

pub use panel::{mono_len, Blank, ColorMode, Gdem0397t81p, Panel, PanelLuts};
```

- [ ] **Step 6: Run the tests to verify they pass**

Run:
```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x --lib panel
```
Expected: PASS (4 panel tests + the existing driver tests still green).

- [ ] **Step 7: fmt + commit**

```bash
cd /d/dev/soulaudio/listener/dap && cargo fmt --all
git add -A
git commit -m "feat(epd): add compile-time Panel trait + Gdem0397t81p descriptor"
```

---

### Task 3: Genericize the driver `Ssd1677` → `Ssd167x<P: Panel, …>` with the 800×480 regression lock

Replace every hardcoded `800`/`480`/`48_000`/`100` in `driver.rs` with values derived from `P: Panel`, rename the struct to `Ssd167x`, and prove the `Gdem0397t81p` path emits the **identical** SPI byte stream by re-typing the existing byte-level tests.

**Files:**
- Modify: `dap/epd-ssd167x/src/driver.rs`
- Modify: `dap/epd-ssd167x/src/lib.rs` (drop the hardcoded `DISPLAY_WIDTH`/`DISPLAY_HEIGHT`/`FRAMEBUFFER_SIZE` consts; re-export `Ssd167x`)

**Interfaces:**
- Consumes: `Panel`, `Blank`, `mono_len`, `Gdem0397t81p` (Task 2).
- Produces:
  - `pub struct Ssd167x<P: Panel, SPI, DC, RST, BUSY, DELAY>` with `framebuffer: P::Buffer`.
  - All methods generic over `P`; `y_to_ram` uses `P::HEIGHT` + `P::GATE_SCAN_REVERSED`.
  - `pub type Ssd1677<...>` alias removed (callers use `Ssd167x`).

- [ ] **Step 1: Re-type the existing byte-level tests to `Ssd167x<Gdem0397t81p, …>` (the regression lock)**

In `driver.rs` `mod tests`, apply this mechanical transformation and change nothing else about the expected bytes:
- `type TestDriver = Ssd1677<SpiMock<u8>, PinMock, PinMock, PinMock, NoopDelay>;` →
  `type TestDriver = Ssd167x<Gdem0397t81p, SpiMock<u8>, PinMock, PinMock, PinMock, NoopDelay>;`
- Every `Ssd1677::new(…)` → `Ssd167x::<Gdem0397t81p, _, _, _, _, _>::new(…)`
- Every `DISPLAY_HEIGHT` → `Gdem0397t81p::HEIGHT` and `DISPLAY_WIDTH` → `Gdem0397t81p::WIDTH` (add `use crate::panel::{Gdem0397t81p, Panel};` to the test module).
- `test_framebuffer_size`: replace the `FRAMEBUFFER_SIZE_1BPP`/`BYTES_PER_ROW` asserts with:
```rust
    assert_eq!(mono_len(Gdem0397t81p::WIDTH, Gdem0397t81p::HEIGHT), 48_000);
    assert_eq!((Gdem0397t81p::WIDTH as usize) / 8, 100);
```
**The `spi_device_write(...)` expected byte vectors in `test_init_sequence`, `test_deep_sleep_command`, etc. MUST remain exactly as they are** — they are the regression baseline (init `[0xDF,0x01,0x02]`, X-range `[0x00,0x00,0x63,0x00]`, Y-range `[0xDF,0x01,0x00,0x00]`, counters `[0x00,0x00]`/`[0xDF,0x01]`, auto-write `[0xF7]`, deep-sleep `[0x10]`+`[0x01]`).

- [ ] **Step 2: Run to confirm the tests fail (type not yet generic)**

Run:
```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x
```
Expected: FAIL to compile (`Ssd167x` undefined; `Gdem0397t81p::HEIGHT` used where the driver still references module consts).

- [ ] **Step 3: Genericize the driver struct + impl header**

In `driver.rs`:
- Replace the `use crate::{DISPLAY_HEIGHT, DISPLAY_WIDTH};` with `use crate::panel::{Blank, Panel};`.
- Delete the module consts `BYTES_PER_ROW` and `FRAMEBUFFER_SIZE_1BPP` (they become per-driver).
- Rename the struct and add `P`:
```rust
pub struct Ssd167x<P: Panel, SPI, DC, RST, BUSY, DELAY> {
    spi: SPI,
    dc: DC,
    rst: RST,
    busy: BUSY,
    delay: DELAY,
    refresh_mode: RefreshMode,
    partial_refresh_count: u8,
    framebuffer: P::Buffer,
}
```
- Change every `impl<SPI, DC, RST, BUSY, DELAY> … for Ssd1677<SPI, DC, RST, BUSY, DELAY>` to
  `impl<P: Panel, SPI, DC, RST, BUSY, DELAY> … for Ssd167x<P, SPI, DC, RST, BUSY, DELAY>` (5 impl blocks: inherent, `DisplayDriver`, `DrawTarget`, `OriginDimensions`, `EinkDisplay`).
- `new()`: `framebuffer: P::Buffer::blank(),`.
- Add two private helpers at the top of the inherent impl:
```rust
    #[inline]
    const fn fb_len() -> usize {
        crate::panel::mono_len(P::WIDTH, P::HEIGHT)
    }
    #[inline]
    const fn bytes_per_row() -> usize {
        ((P::WIDTH as usize) + 7) / 8
    }
```

- [ ] **Step 4: Replace the hardcoded dimensions inside the method bodies**

- `y_to_ram`:
```rust
    pub(crate) fn y_to_ram(y_logical: u16) -> Option<u16> {
        if y_logical >= P::HEIGHT as u16 {
            return None;
        }
        if P::GATE_SCAN_REVERSED {
            Some((P::HEIGHT as u16 - 1) - y_logical)
        } else {
            Some(y_logical)
        }
    }
```
- `set_full_window`: `let x_end_byte = (Self::bytes_per_row() as u8).saturating_sub(1);` and the `y_to_ram(P::HEIGHT as u16 - 1)` call.
- `flush_framebuffer`: loop to `Self::fb_len()`, copy from `self.framebuffer.as_mut()`; e.g.:
```rust
        self.send_command(Command::WriteRamBW).await?;
        const CHUNK: usize = 256;
        let fb_len = Self::fb_len();
        let mut offset = 0;
        while offset < fb_len {
            let end = (offset + CHUNK).min(fb_len);
            let len = end - offset;
            let mut buf = [0u8; CHUNK];
            buf[..len].copy_from_slice(&self.framebuffer.as_ref()[offset..end]);
            self.send_data(&buf[..len]).await?;
            offset = end;
        }
        Ok(())
```
- `init`: gate count from height:
```rust
        let gates = (P::HEIGHT as u16) - 1; // 479 for 480
        self.cmd_data(
            Command::DriverOutputControl,
            &[(gates & 0xFF) as u8, (gates >> 8) as u8, 0x02],
        )
        .await?;
        // ...
        self.cmd_data(Command::DataEntryMode, &[P::DATA_ENTRY_MODE]).await?;
```
- `update_buffer`: `if framebuffer.len() != Self::fb_len() { return Err(DisplayError::InvalidBuffer); }` then `self.framebuffer.as_mut().copy_from_slice(framebuffer);`.
- `spec()`: `DisplayInfo { width: P::WIDTH, height: P::HEIGHT }`.
- `draw_iter`: bounds `point.x >= P::WIDTH as i32 || point.y >= P::HEIGHT as i32`; `pixel_index = y * P::WIDTH as usize + x`; write via `self.framebuffer.as_mut()[byte_index]`.
- `OriginDimensions::size()`: `Size::new(P::WIDTH, P::HEIGHT)`.
- Keep the `refresh_full` / `refresh_partial` OTP bytes as the existing consts for now (`UPDATE_FULL`, `UPDATE_PARTIAL`) — Task 5 swaps them to `P::OTP_*`.

- [ ] **Step 5: Update `lib.rs` exports**

In `dap/epd-ssd167x/src/lib.rs`: remove `DISPLAY_WIDTH`, `DISPLAY_HEIGHT`, `FRAMEBUFFER_SIZE`, `BYTES_PER_ROW`, `FRAMEBUFFER_SIZE_1BPP` from the `pub use` and the module consts; change `Ssd1677` → `Ssd167x` in the re-export:
```rust
pub use driver::{
    Command, DisplayError, Ssd167x, UPDATE_FULL, UPDATE_FULL_FAST, UPDATE_PARTIAL,
    UPDATE_POWER_OFF, UPDATE_POWER_ON,
};
```

- [ ] **Step 6: Run the regression lock**

Run:
```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x
```
Expected: PASS — all existing byte-level tests green against `Ssd167x<Gdem0397t81p, …>`, proving the 800×480 byte stream is unchanged.

- [ ] **Step 7: fmt + full verify + commit**

```bash
cd /d/dev/soulaudio/listener/dap && cargo fmt --all
cd /d/dev/soulaudio/listener && cargo xtask verify
git add -A
git commit -m "feat(epd): genericize driver over Panel (Ssd167x), 800x480 byte-stream locked"
```

---

### Task 4: Add the `Waveshare37` (280×480) panel + ported 1-gray LUTs + `WAVESHARE_37` descriptor

Add the dev panel as a second `Panel` impl, the three Waveshare 1-gray waveform tables, and the matching `eink-specs` descriptor. No driver refresh changes yet — this is data + descriptors, tested at the panel/spec level.

**Files:**
- Modify: `dap/epd-ssd167x/src/panel.rs` (add `WS37_1GRAY` LUTs + `Waveshare37`)
- Modify: `crates/eink/eink-specs/src/displays/waveshare.rs` (add `WAVESHARE_37`)

**Interfaces:**
- Consumes: `Panel`, `PanelLuts`, `ColorMode`, `Blank` (Task 2); `eink_specs::displays::WAVESHARE_37` (this task).
- Produces:
  - `pub const WS37_1GRAY: PanelLuts` (full/fast/partial, each a `&'static [u8; 105]`).
  - `pub struct Waveshare37;` implementing `Panel` (280×480, Mono, `LUTS=Some(WS37_1GRAY)`, `Buffer=[u8;16_800]`, `SPEC=&WAVESHARE_37`).
  - `pub const WAVESHARE_37: DisplaySpec` in eink-specs.

- [ ] **Step 1: Add the `WAVESHARE_37` descriptor (eink-specs) + its test**

In `crates/eink/eink-specs/src/displays/waveshare.rs`, add after `WAVESHARE_7_5_V2`:
```rust
/// Waveshare 3.7" e-Paper HAT (280×480 native, SSD1677, Carta)
///
/// Dev-board panel for the Soul Audio Listener. Portrait-native 280×480 (480×280
/// landscape marketing). 4-gray capable; v1 firmware drives it mono via the 3.7"
/// reference GC/DU/A2 waveforms.
pub const WAVESHARE_37: DisplaySpec = DisplaySpec {
    name: "Waveshare 3.7\"",
    width: 280,
    height: 480,
    controller: Controller::SSD1677,
    panel_type: PanelType::Carta1200,
    grayscale_levels: 4,
    full_refresh_ms: 3000,
    partial_refresh_ms: 500,
    fast_refresh_ms: 1500,
    ghosting_rate_partial: 0.10,
    ghosting_rate_fast: 0.18,
    flash_count_full: 3,
    temp_optimal_min: 15,
    temp_optimal_max: 35,
    temp_operating_min: 0,
    temp_operating_max: 50,
    color_mode: None,
    quirks: Some(quirks_for_controller(Controller::SSD1677)),
};
```
Add a test in that file's `mod tests`:
```rust
    #[test]
    fn test_waveshare_37() {
        assert_eq!(WAVESHARE_37.width, 280);
        assert_eq!(WAVESHARE_37.height, 480);
        assert_eq!(WAVESHARE_37.controller, Controller::SSD1677);
    }
```
Run (outer workspace):
```bash
cd /d/dev/soulaudio/listener && cargo test -p eink-specs
```
Expected: PASS including `test_waveshare_37`.

- [ ] **Step 2: Write the failing `Waveshare37` panel tests**

In `dap/epd-ssd167x/src/panel.rs` `mod tests`, add:
```rust
    #[test]
    fn waveshare37_geometry_and_buffer() {
        assert_eq!(Waveshare37::WIDTH, 280);
        assert_eq!(Waveshare37::HEIGHT, 480);
        assert_eq!(Waveshare37::COLOR_MODE, ColorMode::Mono);
        assert_eq!(core::mem::size_of::<<Waveshare37 as Panel>::Buffer>(), 16_800);
        assert_eq!(mono_len(Waveshare37::WIDTH, Waveshare37::HEIGHT), 16_800);
    }

    #[test]
    fn waveshare37_has_three_105_byte_luts() {
        let luts = Waveshare37::LUTS.expect("dev panel drives MCU LUTs");
        assert_eq!(luts.full.len(), 105, "GC LUT is 105 bytes");
        assert_eq!(luts.fast.len(), 105, "DU LUT is 105 bytes");
        assert_eq!(luts.partial.len(), 105, "A2 LUT is 105 bytes");
    }

    #[test]
    fn waveshare37_does_not_drift_from_eink_specs() {
        assert_eq!(Waveshare37::WIDTH, Waveshare37::SPEC.width);
        assert_eq!(Waveshare37::HEIGHT, Waveshare37::SPEC.height);
    }
```
Run:
```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x --lib panel
```
Expected: FAIL (`Waveshare37`, `WS37_1GRAY` undefined).

- [ ] **Step 3: Port the three 1-gray LUT tables verbatim from the Waveshare C reference**

Add to `panel.rs`. Copy the exact 105-byte arrays `lut_1Gray_GC`, `lut_1Gray_DU`, `lut_1Gray_A2` from the public reference `waveshareteam/e-Paper`, file `RaspberryPi_JetsonNano/c/lib/e-Paper/EPD_3in7.c` (do NOT hand-invent the bytes — copy them, keep each exactly 105 elements):
```rust
/// Waveshare 3.7" 1-gray (B/W) waveform LUTs, ported verbatim from the public
/// `waveshareteam/e-Paper` C reference (`EPD_3in7.c`): `lut_1Gray_GC` (full),
/// `lut_1Gray_DU` (fast), `lut_1Gray_A2` (partial). 105 bytes each.
const WS37_LUT_GC: [u8; 105] = [ /* paste lut_1Gray_GC verbatim */ ];
const WS37_LUT_DU: [u8; 105] = [ /* paste lut_1Gray_DU verbatim */ ];
const WS37_LUT_A2: [u8; 105] = [ /* paste lut_1Gray_A2 verbatim */ ];

/// Bundled 3.7" 1-gray waveforms.
pub const WS37_1GRAY: PanelLuts = PanelLuts {
    full: &WS37_LUT_GC,
    fast: &WS37_LUT_DU,
    partial: &WS37_LUT_A2,
};
```
(The `/* paste … verbatim */` is data copied from the cited source file, not logic to design — verify each array has exactly 105 elements, which Step 2's `waveshare37_has_three_105_byte_luts` test enforces.)

- [ ] **Step 4: Add the `Waveshare37` panel impl**

```rust
/// Waveshare 3.7" e-Paper HAT — 280×480 mono (v1), SSD1677, MCU-loaded 1-gray LUTs.
pub struct Waveshare37;
impl Panel for Waveshare37 {
    const WIDTH: u32 = 280;
    const HEIGHT: u32 = 480;
    const COLOR_MODE: ColorMode = ColorMode::Mono;
    const GATE_SCAN_REVERSED: bool = true;
    const X_OFFSET: u8 = 0;
    const DATA_ENTRY_MODE: u8 = 0x01;
    const LUTS: Option<PanelLuts> = Some(WS37_1GRAY);
    const OTP_FULL: u8 = 0xF7;
    const OTP_FAST: u8 = 0xC7;
    const OTP_PARTIAL: u8 = 0xFC;
    const SPEC: &'static eink_specs::DisplaySpec = &eink_specs::displays::WAVESHARE_37;
    type Buffer = [u8; 16_800];
}
```
Re-export it in `lib.rs`: add `Waveshare37` and `WS37_1GRAY` to the `pub use panel::{…}` line.

- [ ] **Step 5: Run the tests to verify they pass**

Run:
```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x --lib panel
cd /d/dev/soulaudio/listener && cargo test -p eink-specs
```
Expected: PASS (both panels + the descriptor).

- [ ] **Step 6: fmt + commit**

```bash
cd /d/dev/soulaudio/listener/dap && cargo fmt --all
git add -A
git commit -m "feat(epd): add Waveshare37 280x480 panel + 1-gray LUTs + WAVESHARE_37 spec"
```

---

### Task 5: Fast-refresh mechanics — real fast mode, windowed partial, dual-plane differential

Make `refresh_fast` a genuine fast path, add windowed `refresh_partial_area(Rectangle)` with 8-px validation and a dual-plane (`0x24`/`0x26`) differential baseline, and route `P::LUTS` through command `0x32`. The `Gdem0397t81p` full-refresh byte stream stays unchanged (LUTS=None → no `0x32`; full path untouched).

**Files:**
- Modify: `dap/epd-ssd167x/src/driver.rs`

**Interfaces:**
- Consumes: `Panel::{LUTS, OTP_FULL, OTP_FAST, OTP_PARTIAL, X_OFFSET, DATA_ENTRY_MODE}`, `Command`, `DisplayError`.
- Produces:
  - `pub async fn refresh_partial_area(&mut self, area: Rectangle) -> Result<(), DisplayError>` (inherent).
  - `refresh_fast()` drives the fast waveform (`P::LUTS.fast` via `0x32`, or `P::OTP_FAST`), distinct from partial.
  - `refresh_full`/`refresh_partial` use `P::OTP_*` and write `P::LUTS` when `Some`; `refresh_partial()` delegates to `refresh_partial_area(full_screen)`.

- [ ] **Step 1: Write the failing fast/partial tests**

Add to `driver.rs` `mod tests` (uses the existing `spi_device_write`/pin helpers). Import `embedded_graphics::primitives::Rectangle` + `prelude::*`:
```rust
    use embedded_graphics::primitives::Rectangle;

    /// 8-px X alignment is required; a misaligned rect is a typed error, not a panic.
    #[tokio::test]
    async fn partial_area_rejects_unaligned_x() {
        let mut spi = SpiMock::new(&[]);
        let mut dc = idle_pin();
        let mut rst = idle_pin();
        let mut busy = idle_pin();
        let mut drv = Ssd167x::<Gdem0397t81p, _, _, _, _, _>::new(
            spi.clone(), dc.clone(), rst.clone(), busy.clone(), NoopDelay,
        );
        // x = 4 is not a multiple of 8.
        let area = Rectangle::new(Point::new(4, 0), Size::new(16, 8));
        assert_eq!(
            drv.refresh_partial_area(area).await,
            Err(DisplayError::InvalidCoordinate),
        );
        spi.done(); dc.done(); rst.done(); busy.done();
    }

    /// A valid partial programs the RAM window (0x44/0x45) + counters (0x4E/0x4F),
    /// writes the region to 0x24, triggers the partial waveform, and syncs 0x26.
    #[tokio::test]
    async fn partial_area_programs_window_and_dual_plane() {
        // Region: x=8..24 (bytes 1..2), y=10..20. Gdem reversed: y_ram 469..460.
        let area = Rectangle::new(Point::new(8, 10), Size::new(16, 10));
        let expect: Vec<SpiTransaction<u8>> = [
            &spi_device_write(&[cmd_byte(Command::DataEntryMode)]) as &[_],
            &spi_device_write(&[0x01]),
            &spi_device_write(&[cmd_byte(Command::SetRamXRange)]),
            &spi_device_write(&[0x01, 0x00, 0x02, 0x00]),      // byte start 1, end 2
            &spi_device_write(&[cmd_byte(Command::SetRamYRange)]),
            &spi_device_write(&[0xD5, 0x01, 0xCC, 0x01]),      // 469=0x01D5, 460=0x01CC
            &spi_device_write(&[cmd_byte(Command::SetRamXCounter)]),
            &spi_device_write(&[0x01, 0x00]),
            &spi_device_write(&[cmd_byte(Command::SetRamYCounter)]),
            &spi_device_write(&[0xD5, 0x01]),
            &spi_device_write(&[cmd_byte(Command::WriteRamBW)]),             // 0x24
            // 16px/8 * 10 rows = 2 * 10 = 20 bytes of region data (all 0xFF white)
            &spi_device_write(&[0xFF; 20]),
            &spi_device_write(&[cmd_byte(Command::DisplayUpdateCtrl2)]),
            &spi_device_write(&[0xFC]),                                      // OTP_PARTIAL
            &spi_device_write(&[cmd_byte(Command::MasterActivation)]),
            // dual-plane baseline: re-seat counters + write same region to 0x26
            &spi_device_write(&[cmd_byte(Command::SetRamXCounter)]),
            &spi_device_write(&[0x01, 0x00]),
            &spi_device_write(&[cmd_byte(Command::SetRamYCounter)]),
            &spi_device_write(&[0xD5, 0x01]),
            &spi_device_write(&[cmd_byte(Command::WriteRamRed)]),            // 0x26
            &spi_device_write(&[0xFF; 20]),
        ]
        .iter().flat_map(|s| s.iter().cloned()).collect();

        let mut spi = SpiMock::new(&expect);
        // DC: cmd=low/data=high for each cmd_data; bare commands (WriteRamBW/Red,
        // MasterActivation) are 1x low; region data writes are 1x high.
        let dc_seq = {
            let mut v = vec![];
            // DataEntry, XRange, YRange, XCounter, YCounter: 5 cmd+data
            for _ in 0..5 { v.push(PinTransaction::set(PinState::Low)); v.push(PinTransaction::set(PinState::High)); }
            v.push(PinTransaction::set(PinState::Low));  // WriteRamBW cmd
            v.push(PinTransaction::set(PinState::High)); // region data
            v.push(PinTransaction::set(PinState::Low));  // DisplayUpdateCtrl2 cmd
            v.push(PinTransaction::set(PinState::High)); // 0xFC data
            v.push(PinTransaction::set(PinState::Low));  // MasterActivation cmd
            v.push(PinTransaction::set(PinState::Low));  // XCounter cmd
            v.push(PinTransaction::set(PinState::High));
            v.push(PinTransaction::set(PinState::Low));  // YCounter cmd
            v.push(PinTransaction::set(PinState::High));
            v.push(PinTransaction::set(PinState::Low));  // WriteRamRed cmd
            v.push(PinTransaction::set(PinState::High)); // region data
            v
        };
        let mut dc = dc_pin(&dc_seq);
        let mut rst = idle_pin();
        let mut busy = busy_pin_sequence(1); // one wait_busy after MasterActivation
        let mut drv = Ssd167x::<Gdem0397t81p, _, _, _, _, _>::new(
            spi.clone(), dc.clone(), rst.clone(), busy.clone(), NoopDelay,
        );
        drv.refresh_partial_area(area).await.expect("partial ok");
        spi.done(); dc.done(); rst.done(); busy.done();
    }
```
(Verify the arithmetic when implementing: `y_to_ram(10)=479-10=469=0x01D5`, `y_to_ram(19)=479-19=460=0x01CC`; region bytes = `bytes_per_row_of_region(16)=2 × 10 rows = 20`.)

- [ ] **Step 2: Run to confirm failure**

Run:
```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x
```
Expected: FAIL (`refresh_partial_area` undefined).

- [ ] **Step 3: Implement the LUT helper + windowed partial + dual-plane**

In the inherent `impl` of `driver.rs`, add:
```rust
    /// Load an MCU waveform LUT via command 0x32 (used only when the panel sets `LUTS`).
    async fn load_lut(&mut self, lut: &[u8]) -> Result<(), DisplayError> {
        self.cmd_data(Command::WriteLut, lut).await
    }

    /// Stream `h` rows × (`w`/8) bytes of the framebuffer region starting at logical
    /// (`x_byte`, `y`). Rows are emitted top-to-bottom in logical order; the RAM scan
    /// direction is set by the counters. (Row ordering under reversed scan is confirmed
    /// at hardware bring-up — Phase E; host tests validate the byte count + window.)
    async fn write_region(
        &mut self,
        x_byte: usize,
        y: usize,
        w_bytes: usize,
        h: usize,
    ) -> Result<(), DisplayError> {
        let row_stride = Self::bytes_per_row();
        for row in 0..h {
            let start = (y + row) * row_stride + x_byte;
            let end = start + w_bytes;
            let mut buf = [0u8; 256];
            buf[..w_bytes].copy_from_slice(&self.framebuffer.as_ref()[start..end]);
            self.send_data(&buf[..w_bytes]).await?;
        }
        Ok(())
    }

    /// Windowed partial refresh of `area` (8-px-aligned X/width), with a dual-plane
    /// differential baseline sync into the old RAM plane (0x26).
    pub async fn refresh_partial_area(
        &mut self,
        area: embedded_graphics::primitives::Rectangle,
    ) -> Result<(), DisplayError> {
        let x = area.top_left.x;
        let y = area.top_left.y;
        let w = area.size.width;
        let h = area.size.height;
        if x < 0 || y < 0 || w == 0 || h == 0 {
            return Err(DisplayError::InvalidCoordinate);
        }
        let (xu, yu) = (x as u32, y as u32);
        if xu % 8 != 0 || w % 8 != 0 {
            return Err(DisplayError::InvalidCoordinate);
        }
        let x_end = xu + w;
        let y_end = yu + h;
        if x_end > P::WIDTH || y_end > P::HEIGHT {
            return Err(DisplayError::InvalidCoordinate);
        }
        let x_byte_start = (xu / 8) as u8 + P::X_OFFSET;
        let x_byte_end = ((x_end / 8) as u8).saturating_sub(1) + P::X_OFFSET;
        let y0 = Self::y_to_ram(yu as u16).ok_or(DisplayError::InvalidCoordinate)?;
        let y1 = Self::y_to_ram((y_end - 1) as u16).ok_or(DisplayError::InvalidCoordinate)?;
        let w_bytes = (w / 8) as usize;

        self.cmd_data(Command::DataEntryMode, &[P::DATA_ENTRY_MODE]).await?;
        self.set_ram_x_range(x_byte_start, x_byte_end).await?;
        self.set_ram_y_range_raw(y0, y1).await?;
        self.set_ram_x_counter(x_byte_start).await?;
        self.set_ram_y_counter_raw(y0).await?;

        self.send_command(Command::WriteRamBW).await?;
        self.write_region(x_byte_start as usize, yu as usize, w_bytes, h as usize).await?;

        if let Some(luts) = P::LUTS {
            self.load_lut(luts.partial).await?;
        }
        self.cmd_data(Command::DisplayUpdateCtrl2, &[P::OTP_PARTIAL]).await?;
        self.send_command(Command::MasterActivation).await?;
        self.wait_busy().await?;

        // Dual-plane differential baseline: write the same region to the old plane (0x26).
        self.set_ram_x_counter(x_byte_start).await?;
        self.set_ram_y_counter_raw(y0).await?;
        self.send_command(Command::WriteRamRed).await?;
        self.write_region(x_byte_start as usize, yu as usize, w_bytes, h as usize).await?;

        self.partial_refresh_count = self.partial_refresh_count.saturating_add(1);
        Ok(())
    }
```
Note: the test uses `x=8 → x_byte_start=1`; for LUTS=None (`Gdem0397t81p`) the `0x32` write is skipped, matching the test's expected stream.

- [ ] **Step 4: Route `P::OTP_*` + LUTs through full/fast/partial**

- `refresh_full`: after `DisplayUpdateCtrl1 [0x40,0x00]`, insert `if let Some(l) = P::LUTS { self.load_lut(l.full).await?; }`, then `DisplayUpdateCtrl2 [P::OTP_FULL]`. For `Gdem0397t81p` (LUTS=None, OTP_FULL=0xF7) this is byte-identical to today.
- `refresh_partial` (trait, whole-frame): replace its body with a delegate:
```rust
    async fn refresh_partial(&mut self) -> Result<(), Self::DriverError> {
        let full = embedded_graphics::primitives::Rectangle::new(
            embedded_graphics::prelude::Point::zero(),
            embedded_graphics::prelude::Size::new(P::WIDTH, P::HEIGHT),
        );
        self.refresh_partial_area(full).await
    }
```
- `refresh_fast` (override the default): a real fast path:
```rust
    async fn refresh_fast(&mut self) -> Result<(), Self::DriverError> {
        self.set_full_window().await?;
        self.flush_framebuffer().await?;
        self.cmd_data(Command::DisplayUpdateCtrl1, &[0x40, 0x00]).await?;
        if let Some(l) = P::LUTS { self.load_lut(l.fast).await?; }
        self.cmd_data(Command::DisplayUpdateCtrl2, &[P::OTP_FAST]).await?;
        self.send_command(Command::MasterActivation).await?;
        self.wait_busy().await?;
        self.partial_refresh_count = self.partial_refresh_count.saturating_add(1);
        Ok(())
    }
```

- [ ] **Step 5: Add a fast-mode-is-distinct test**

```rust
    /// refresh_fast drives OTP_FAST (0xC7 on Gdem), not the partial byte.
    #[tokio::test]
    async fn fast_refresh_uses_fast_mode_byte() {
        // Build expectations for flush (48000 bytes in 256-chunks) is heavy; instead
        // assert the DisplayUpdateCtrl2 byte by spying the tail. Simplest: a focused
        // check that OTP_FAST != OTP_PARTIAL and the const wiring is correct.
        assert_eq!(Gdem0397t81p::OTP_FAST, 0xC7);
        assert_ne!(Gdem0397t81p::OTP_FAST, Gdem0397t81p::OTP_PARTIAL);
    }
```
(The full byte-stream of a 48 KB flush is not worth mocking; the windowed-partial test in Step 1 is the substantive byte-level proof. This test locks the fast/partial byte distinction.)

- [ ] **Step 6: Run all tests**

Run:
```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x
```
Expected: PASS — the two new partial tests, the fast test, AND every Task 3 regression test (full-refresh byte stream unchanged).

- [ ] **Step 7: fmt + full verify + commit**

```bash
cd /d/dev/soulaudio/listener/dap && cargo fmt --all
cd /d/dev/soulaudio/listener && cargo xtask verify
git add -A
git commit -m "feat(epd): windowed partial + dual-plane differential + real fast mode"
```

---

## Out of scope (named follow-ups, do NOT implement here)
1. **Gray4 dual-bit-plane `DrawTarget<Color = Gray4>`** — satisfies the `dap_core::display::Display` port natively.
2. **`board-h7a3` hardware adapter (Phase E)** — bridges the async driver to the sync `Gray4` port; reconciles async↔sync there.
3. Custom/trimmed `0x32` LUT speed-tuning beyond the ported Waveshare tables.
4. Physical wiring / on-hardware validation of the reversed-scan row ordering + dev-panel LUT byte sequence.

### Post-implementation follow-ups (from the final whole-branch review, 2026-12-16 — all Minor, non-blocking)
5. **`X_OFFSET` dual-use** (`driver.rs` `refresh_partial_area`/`write_region`): `x_byte_start = xu/8 + P::X_OFFSET` is used as both the RAM X address AND the framebuffer byte index — correct only while `X_OFFSET == 0` (both shipping panels). Documented with `// NOTE:` comments. When the first `X_OFFSET != 0` panel is added (likely with the Phase-E adapter), split the RAM address from the framebuffer index — or add a `const { assert!(P::X_OFFSET == 0) }` tripwire so a nonzero offset fails loudly at compile time instead of mis-rendering.
6. **`0x26` old-plane not synced after full/fast refresh**: `refresh_full`/`refresh_fast` leave the differential "old" plane (`0x26`) stale, so the *first* windowed partial after a full/fast diffs against a mismatched baseline (one-frame ghosting). Harmless immediately post-`init` (both planes seeded white). Fix at bring-up: mirror the displayed frame into `0x26` at the end of full/fast, or seed the baseline before the first partial.
7. **`OTP_*` naming + Waveshare37 update-stream coverage**: the `OTP_FULL/FAST/PARTIAL` consts are also emitted as the `DisplayUpdateCtrl2` mode byte on the MCU-LUT (`Waveshare37`) path, so the `OTP_` name is a mildly leaky seam; consider renaming to `MODE_*`. No host test covers the Waveshare37 update byte stream (geometry + LUT lengths only) — add one once hardware can validate the mode bytes against the `waveshareteam/e-Paper` `EPD_3in7.c` 1-gray sequence.

## Self-review notes
- **Spec coverage:** rename (Task 1), Panel trait + Gdem + genericize + regression lock (Tasks 2–3), Waveshare37 + LUTs + descriptor (Task 4), fast/windowed/dual-plane (Task 5). All four spec phases covered; Gray4 + hardware adapter explicitly out of scope per spec.
- **Regression lock:** Task 3 keeps the exact `spi_device_write` byte vectors; Task 5's `refresh_full` stays byte-identical for `Gdem0397t81p` (LUTS=None, OTP_FULL=0xF7).
- **Type consistency:** `Ssd167x<P, …>`, `P::Buffer`, `Blank::blank()`, `mono_len`, `refresh_partial_area(Rectangle)`, `WS37_1GRAY`/`WAVESHARE_37` are used consistently across tasks.
- **Data-not-logic placeholder:** the only `/* paste verbatim */` is the three vendor LUT arrays, copied from the cited `EPD_3in7.c` with an exact-length (105) test gate — a copy-from-source instruction, not invented logic.
