# Display Slice — Doc-Correctness Fixes + Gray4 Adapter + E2E Harness Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Correct the `epd-ssd167x` driver to the SSD1677 datasheet + working Waveshare reference, add a `Gray4`→1bpp adapter, and build a 5-layer host e2e/golden suite that encodes the documented sequences as its oracle.

**Architecture:** Fix the driver's command bytes (X-window pixel units, deep-sleep, `0x01`, partial mode, nits) and golden-lock the corrected byte streams; add a pure luma-threshold `Gray4Adapter<D>` bridging the Gray4 UI to the BinaryColor driver; add tests in five layers — framebuffer bit-packing, `MockDisplay` widget renders, a mipidsi-style `LogSpi` golden command-stream, refresh-policy/dirty-region (in `dap/sim`), and a unified UI→adapter→driver→SPI pipeline.

**Tech Stack:** Rust `no_std`, `embedded-graphics` 0.8 (+ its built-in `MockDisplay`), `embedded-hal-mock` + `tokio` (host async tests, already dev-deps of `epd-ssd167x`), `image` (PNG, already a `dap/sim` dep), the existing `SimDisplay`.

## Global Constraints

- `#![forbid(unsafe_code)]` + `#![cfg_attr(not(test), no_std)]` on `epd-ssd167x`; no `alloc`; no nightly.
- Driver bus stays async `embedded_hal_async::spi::SpiDevice`/`DelayNs` + blocking `embedded_hal::digital` DC/RST/BUSY.
- Every behavioral fix carries a cited comment (datasheet §/Waveshare fn) + a `// hardware-validate at bring-up` note — the board is SWD-dead; docs are the oracle.
- `epd-waveshare` BANNED (ADR 0009); the Waveshare C reference is documentation only.
- Run `cargo fmt --all` in `D:/dev/soulaudio/listener/dap` before every commit; pre-commit runs `clippy -D warnings` + fmt check; `cargo xtask verify` (outer root) is the final gate. Do NOT `git push` (the coordinator pushes).
- Two workspaces: `epd-ssd167x` + `dap/sim` + arch-tests in `dap/`; `cargo xtask` in the outer `D:/dev/soulaudio/listener`.
- **No new dependencies** — `MockDisplay` is built into `embedded-graphics`; `SimDisplay` (Gray4+PNG) + `image` already exist in `dap/sim`; `tokio`+`embedded-hal-mock` already in `epd-ssd167x`. (The spec floated `embedded-graphics-simulator` + `insta`; this plan omits both as redundant — `SimDisplay` covers Gray4 full-screen + PNG, and the golden SPI stream is the real lock, with PNG kept as a saved non-golden artifact like `ui_headless.rs`.)

## File Structure

| File | Responsibility |
|---|---|
| `dap/epd-ssd167x/src/driver.rs` | Correctness fixes (X-window pixels, deep-sleep, `0x01`, partial `0xCF`, nits) + updated byte-level tests. |
| `dap/epd-ssd167x/src/panel.rs` | `OTP_PARTIAL` `0xFC`→`0xCF`; `X_OFFSET` doc clarified to "RAM-X pixel offset". |
| `dap/epd-ssd167x/src/gray.rs` | **NEW.** `Gray4Adapter<D>` — `DrawTarget<Gray4>` over `DrawTarget<BinaryColor>`. |
| `dap/epd-ssd167x/src/lib.rs` | `pub mod gray;` + re-export `Gray4Adapter`; drop `UPDATE_FULL_FAST` from re-exports. |
| `dap/epd-ssd167x/tests/golden_spi.rs` | **NEW.** `LogSpi` command-stream logger + init/full/fast/partial golden streams, both panels. |
| `dap/epd-ssd167x/tests/pipeline.rs` | **NEW.** Unified UI→`Gray4Adapter`→`Ssd167x`→golden SPI e2e. |
| `dap/sim/tests/refresh_policy_headless.rs` | Extend: full-every-N, minor→partial, dirty→window, ghosting bound. |
| `dap/sim/tests/screens_render.rs` | **NEW.** Full-screen now-playing render → `SimDisplay` pixel/coverage asserts + PNG artifact. |
| `docs/hardware/DISPLAY-SSD1677-DRIVER-CORRELATION.md` | **NEW.** Cited datasheet/Waveshare↔driver correlation + hardware-validate checklist. |

---

### Task 1: Driver doc-correctness fixes + golden-lock

Correct the driver to the datasheet + Waveshare reference and update the byte-level tests to the corrected values (they become the golden lock). This is the correctness pass; the e2e layers build on it.

**Files:**
- Modify: `dap/epd-ssd167x/src/driver.rs` (helpers, `init`, `sleep`, `refresh_partial_area`, `Command`/consts, tests)
- Modify: `dap/epd-ssd167x/src/panel.rs` (`OTP_PARTIAL`, `X_OFFSET` doc)
- Modify: `dap/epd-ssd167x/src/lib.rs` (drop `UPDATE_FULL_FAST` export)

**Interfaces:**
- Produces: `set_ram_x_range(x_start_px: u16, x_end_px: u16)`, `set_ram_x_counter(x_px: u16)` (pixel units); corrected init/sleep/partial byte streams; `OTP_PARTIAL == 0xCF`.

- [ ] **Step 1: Update the byte-level test vectors FIRST (they fail → prove the fix)**

In `driver.rs` `mod tests`, change these expected vectors (and nothing else in them):
- `test_init_sequence`: `SetRamXRange` data `[0x00,0x00,0x63,0x00]` → `[0x00,0x00,0x1F,0x03]` (XEA=799); `DriverOutputControl` data `[0xDF,0x01,0x02]` → `[0xDF,0x01,0x00]`.
- `test_set_window_coordinates`: the X-range full-screen assertion `[0x00,0x00,0x63,0x00]` → `[0x00,0x00,0x1F,0x03]`; update any `x_end_byte == 99` assertion to the pixel end `P::WIDTH-1 == 799`; the partial-region X example (logical x=8..=15) now asserts RAM-X pixels `8..=15` not bytes `1..=1`.
- `test_deep_sleep_command`: `DeepSleep` data `[0x01]` → `[0x03]`.
- `partial_area_programs_window_and_dual_plane` (area x=8,y=10,w=16,h=10): `SetRamXRange` → `[0x08,0x00,0x17,0x00]` (pixels 8..23), `SetRamXCounter` (both occurrences) → `[0x08,0x00]`, `DisplayUpdateCtrl2` → `[0xCF]`. Y vectors (`[0xD5,0x01]`/`[0xCC,0x01]`) and the 20 region bytes are UNCHANGED.
- `test_refresh_flag_values`: delete the `assert_eq!(UPDATE_FULL_FAST, 0xD7, …)` line; change the partial assertion to assert `Gdem0397t81p::OTP_PARTIAL == 0xCF` (import `Panel`), not `UPDATE_PARTIAL == 0xFC`.

Run: `cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x` → FAIL (driver still emits the old bytes).

- [ ] **Step 2: X-window → pixel units**

In `driver.rs`, change the RAM-X helpers to `u16` pixel values:
```rust
    /// Set the RAM X address range, in **pixel/source units** (SSD1677 10-bit field,
    /// 0..=959). Waveshare's EPD_3in7 uses XEA = WIDTH-1 (pixels); the 10-bit range
    /// and the working reference both confirm pixels, not bytes. hardware-validate at bring-up.
    async fn set_ram_x_range(&mut self, x_start_px: u16, x_end_px: u16) -> Result<(), DisplayError> {
        self.cmd_data(
            Command::SetRamXRange,
            &[(x_start_px & 0xFF) as u8, (x_start_px >> 8) as u8,
              (x_end_px & 0xFF) as u8, (x_end_px >> 8) as u8],
        ).await
    }
    /// Set the RAM X address counter, in pixel units.
    async fn set_ram_x_counter(&mut self, x_px: u16) -> Result<(), DisplayError> {
        self.cmd_data(Command::SetRamXCounter, &[(x_px & 0xFF) as u8, (x_px >> 8) as u8]).await
    }
```
In `set_full_window`, replace the byte-end computation + calls:
```rust
    async fn set_full_window(&mut self) -> Result<(), DisplayError> {
        #[allow(clippy::arithmetic_side_effects)]
        let x_end_px = (P::WIDTH as u16) - 1; // 799 (Gdem) / 279 (Waveshare37)
        let y_start_ram = Self::y_to_ram(0).ok_or(DisplayError::InvalidCoordinate)?;
        #[allow(clippy::arithmetic_side_effects)]
        let y_end_ram = Self::y_to_ram(P::HEIGHT as u16 - 1).ok_or(DisplayError::InvalidCoordinate)?;
        self.set_ram_x_range(0, x_end_px).await?;
        self.set_ram_y_range_raw(y_start_ram, y_end_ram).await?;
        self.set_ram_x_counter(0).await?;
        self.set_ram_y_counter_raw(y_start_ram).await
    }
```
In `refresh_partial_area`, split the RAM-X (pixels, + `X_OFFSET`) from the framebuffer byte index (`x/8`, no offset) — this also resolves the prior `X_OFFSET` dual-use follow-up. Replace the `x_byte_start`/`x_byte_end` block + the two `write_region` calls' first arg:
```rust
        // RAM-X in PIXELS (+ panel RAM-window pixel offset). Framebuffer index is in
        // BYTES (x/8, no offset) — the two are now cleanly separate.
        let x_ram_start = xu as u16 + P::X_OFFSET as u16;
        #[allow(clippy::arithmetic_side_effects)]
        let x_ram_end = (x_end - 1) as u16 + P::X_OFFSET as u16;
        let x_fb_byte = (xu / 8) as usize;
        let y0 = Self::y_to_ram(yu as u16).ok_or(DisplayError::InvalidCoordinate)?;
        let y1 = Self::y_to_ram((y_end - 1) as u16).ok_or(DisplayError::InvalidCoordinate)?;
        let w_bytes = (w / 8) as usize;

        self.cmd_data(Command::DataEntryMode, &[P::DATA_ENTRY_MODE]).await?;
        self.set_ram_x_range(x_ram_start, x_ram_end).await?;
        self.set_ram_y_range_raw(y0, y1).await?;
        self.set_ram_x_counter(x_ram_start).await?;
        self.set_ram_y_counter_raw(y0).await?;
        self.send_command(Command::WriteRamBW).await?;
        self.write_region(x_fb_byte, yu as usize, w_bytes, h as usize).await?;
```
and the dual-plane (`0x26`) block below it: `set_ram_x_counter(x_ram_start)` + `write_region(x_fb_byte, …)`. Update the two `// NOTE: X_OFFSET dual-use` comments to describe the resolved split (RAM-X pixels vs framebuffer bytes).

- [ ] **Step 3: Deep-sleep `0x03`, `0x01` byte C `0x00`, partial `0xCF`, nits**

- `sleep()`: `self.cmd_data(Command::DeepSleep, &[0x03])` (was `0x01`); doc → "deep sleep (RAM NOT retained per DS §11); re-init on wake." `Command::DeepSleep` doc comment: drop "(0x01 = preserve RAM)".
- `init()` `DriverOutputControl`: data `…, 0x02]` → `…, 0x00]`; fix the comment to "GD=0,SM=0,TB=0 → 0x00 (TB=1 is Reserved per DS §8.1; Waveshare uses 0x00)".
- `panel.rs`: both `Gdem0397t81p` and `Waveshare37` `const OTP_PARTIAL: u8 = 0xCF;` (was `0xFC`); comment "DS-documented DisplayUpdateCtrl2 mode-2 display (Waveshare reuses 0xCF); replaces undocumented 0xFC. hardware-validate."
- `Command::WriteLut` doc "112 data bytes" → "105 data bytes (DS §7)".
- `Command::Nop = 0xFF` → `Nop = 0x7F` (DS NOP; it is unused, so this is a correctness nit only).
- Remove `pub const UPDATE_FULL_FAST: u8 = 0xD7;` and its `lib.rs` re-export. Grep `UPDATE_PARTIAL`/`UPDATE_FULL` usages (`rg UPDATE_ dap/epd-ssd167x/src`): the driver now uses `P::OTP_*`; if `UPDATE_PARTIAL` is unused, set its value to `0xCF` with a "see OTP_PARTIAL" note (keep the symbol since it's re-exported) — do not leave `0xFC` contradicting the panel.
- `X_OFFSET` doc in `panel.rs`: "RAM-window X origin **in pixels** (0 unless the visible area is offset in controller RAM)."

- [ ] **Step 4: Run tests + verify**

Run:
```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x
```
Expected: PASS — all byte-level tests green with the corrected vectors (init `0x44←00,00,1F,03`, `0x01←DF,01,00`; sleep `0x10←03`; partial `0x44←08,00,17,00`, `0x22←CF`). Confirm Waveshare37 isn't broken (`--lib panel` still green).

- [ ] **Step 5: fmt + full verify + commit**

```bash
cd /d/dev/soulaudio/listener/dap && cargo fmt --all
cd /d/dev/soulaudio/listener && cargo xtask verify
git add -A && git commit -m "fix(epd): correct SSD1677 sequences to datasheet+Waveshare (X-window pixels, deep-sleep, 0x01, partial 0xCF)"
```

---

### Task 2: `Gray4Adapter` — Gray4 → 1bpp bridge

**Files:**
- Create: `dap/epd-ssd167x/src/gray.rs`
- Modify: `dap/epd-ssd167x/src/lib.rs` (`pub mod gray;` + re-export)

**Interfaces:**
- Produces: `pub struct Gray4Adapter<D>`; `Gray4Adapter::new(inner)`, `inner_mut()`, `into_inner()`; `impl DrawTarget<Color = Gray4>` + `OriginDimensions` where `D: DrawTarget<Color = BinaryColor> (+ OriginDimensions)`.

- [ ] **Step 1: Write the failing tests**

Create `dap/epd-ssd167x/src/gray.rs` with the test module:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::{pixelcolor::Gray4, prelude::*};

    // A tiny BinaryColor DrawTarget double: records the last color drawn at (0,0).
    struct Probe { last: Option<BinaryColor>, size: Size }
    impl DrawTarget for Probe {
        type Color = BinaryColor; type Error = core::convert::Infallible;
        fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(&mut self, pixels: I) -> Result<(), Self::Error> {
            for Pixel(_, c) in pixels { self.last = Some(c); } Ok(())
        }
    }
    impl OriginDimensions for Probe { fn size(&self) -> Size { self.size } }

    fn draw_luma(l: u8) -> Option<BinaryColor> {
        let mut a = Gray4Adapter::new(Probe { last: None, size: Size::new(8, 8) });
        a.draw_iter(core::iter::once(Pixel(Point::new(0, 0), Gray4::new(l)))).unwrap();
        a.into_inner().last
    }

    #[test] fn dark_lumas_map_to_black() {
        assert_eq!(draw_luma(0), Some(BinaryColor::On));   // black
        assert_eq!(draw_luma(7), Some(BinaryColor::On));   // just below midpoint
    }
    #[test] fn light_lumas_map_to_white() {
        assert_eq!(draw_luma(8), Some(BinaryColor::Off));  // midpoint → white
        assert_eq!(draw_luma(15), Some(BinaryColor::Off)); // white
    }
    #[test] fn size_is_forwarded() {
        let a = Gray4Adapter::new(Probe { last: None, size: Size::new(280, 480) });
        assert_eq!(a.size(), Size::new(280, 480));
    }
}
```
Run: `cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x --lib gray` → FAIL (`Gray4Adapter` undefined).

- [ ] **Step 2: Implement the adapter**

Prepend to `gray.rs`:
```rust
//! `Gray4` → 1bpp bridge. Lets the firmware's `Gray4` UI draw through the
//! `BinaryColor` `Ssd167x` driver by thresholding luma. The Phase-E board adapter
//! composes this with the async→sync executor bridge (deferred).

use embedded_graphics::pixelcolor::{BinaryColor, Gray4};
use embedded_graphics::prelude::*;

/// Presents a `Gray4` `DrawTarget` over any `BinaryColor` `DrawTarget` (the driver),
/// thresholding luma (0..=15) at the midpoint: `< 8` → black, else white.
pub struct Gray4Adapter<D> {
    inner: D,
}

impl<D> Gray4Adapter<D> {
    /// Wrap a `BinaryColor` draw target.
    pub const fn new(inner: D) -> Self { Self { inner } }
    /// Mutable access to the wrapped target (e.g. to call the driver's refresh).
    pub fn inner_mut(&mut self) -> &mut D { &mut self.inner }
    /// Unwrap.
    pub fn into_inner(self) -> D { self.inner }
}

/// Midpoint threshold: Gray4 luma `< 8` is "ink" (black), else "paper" (white).
const THRESHOLD: u8 = 8;

impl<D> DrawTarget for Gray4Adapter<D>
where
    D: DrawTarget<Color = BinaryColor>,
{
    type Color = Gray4;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        self.inner.draw_iter(pixels.into_iter().map(|Pixel(p, g)| {
            let bw = if g.luma() < THRESHOLD { BinaryColor::On } else { BinaryColor::Off };
            Pixel(p, bw)
        }))
    }
}

impl<D> OriginDimensions for Gray4Adapter<D>
where
    D: DrawTarget<Color = BinaryColor> + OriginDimensions,
{
    fn size(&self) -> Size { self.inner.size() }
}

pub mod _docs {}
```
(Drop the empty `_docs` module if clippy dislikes it; it's only there as a placeholder — remove.) In `lib.rs`: `pub mod gray;` and `pub use gray::Gray4Adapter;`.

- [ ] **Step 3: Run + verify + commit**

```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x --lib gray && cargo fmt --all
cd /d/dev/soulaudio/listener && cargo xtask verify
git add -A && git commit -m "feat(epd): Gray4Adapter — luma-threshold Gray4->1bpp bridge"
```

---

### Task 3: Layer 1+2 — framebuffer bit-packing + `MockDisplay` widget render tests

**Files:**
- Create: `dap/epd-ssd167x/tests/render.rs`

**Interfaces:**
- Consumes: `Ssd167x`, `Gdem0397t81p`, `Waveshare37` (pub), `Gray4Adapter`; `embedded_graphics::mock_display::MockDisplay`.

- [ ] **Step 1: Write framebuffer bit-packing tests (Layer 1)**

Create `dap/epd-ssd167x/tests/render.rs`. Because the framebuffer is private, drive it through the public `DrawTarget` + `update_buffer`/flush path and assert via the golden-SPI logger is Task 4; for Layer 1 assert the *packing* via `MockDisplay`-style readback is not possible (private fb). Instead, Layer 1 asserts packing through the driver's `DrawTarget` by drawing then reading back through a `Gray4Adapter`-free path: draw into an `Ssd167x`, then flush through a capture SPI and assert the `WriteRamBW` data bytes. **Move Layer 1's byte assertions into Task 4's golden-SPI file** (they need the SPI capture), and keep this file for Layer 2 widget renders via `MockDisplay`. (If a direct framebuffer accessor is wanted later, add `#[cfg(test)] pub fn framebuffer(&self) -> &[u8]` — not required here.)

- [ ] **Step 2: Write `MockDisplay` widget render tests (Layer 2)**

```rust
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::BinaryColor, prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};

/// A filled progress-bar segment renders as a solid block of `On` pixels.
#[test]
fn progress_bar_fills_expected_block() {
    let mut d: MockDisplay<BinaryColor> = MockDisplay::new();
    Rectangle::new(Point::new(0, 0), Size::new(8, 2))
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
        .draw(&mut d)
        .unwrap();
    d.assert_pattern(&[
        "########",
        "########",
    ]);
}

/// Two list rows: a filled top row, empty gap, filled bottom row.
#[test]
fn list_rows_render_with_gap() {
    let mut d: MockDisplay<BinaryColor> = MockDisplay::new();
    Rectangle::new(Point::new(0, 0), Size::new(6, 1))
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On)).draw(&mut d).unwrap();
    Rectangle::new(Point::new(0, 2), Size::new(6, 1))
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On)).draw(&mut d).unwrap();
    d.assert_pattern(&[
        "######",
        "      ",
        "######",
    ]);
}
```
(Text-glyph assertions via `MonoTextStyleBuilder` + `Text::with_baseline(...).draw()` + `assert_pattern` follow the same shape; add one for a single character using `embedded_graphics::mono_font::ascii::FONT_6X10` if the implementer wants font coverage — keep patterns small, `MockDisplay` caps at 64×64.)

- [ ] **Step 3: Run + commit**

```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x --test render && cargo fmt --all
git add -A && git commit -m "test(epd): MockDisplay widget render assertions (progress bar, list rows)"
```

---

### Task 4: Layer 1+3 — golden SPI command-stream via `LogSpi`

**Files:**
- Create: `dap/epd-ssd167x/tests/golden_spi.rs`

**Interfaces:**
- Produces: `LogSpi` (impls `embedded_hal_async::spi::SpiDevice<u8>`), `LogDc` (impls `OutputPin`), `enum Event { Command(u8), Data(Vec<u8>) }`, shared via `Rc<RefCell<…>>` — reused by Task 5.

- [ ] **Step 1: Implement the DC-aware command logger + a first golden test**

Create `dap/epd-ssd167x/tests/golden_spi.rs`:
```rust
//! Golden SPI command-stream e2e: assert the driver's emitted command/data stream
//! matches the SSD1677 datasheet + Waveshare EPD_3in7 oracle (the corrected values).
use std::{cell::RefCell, rc::Rc};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*};
use embedded_hal::digital::{ErrorType as PinErr, OutputPin};
use embedded_hal_async::spi::{Operation, SpiDevice, ErrorType as SpiErr};
use embedded_hal_mock::eh1::delay::NoopDelay;
use embedded_hal_mock::eh1::digital::{Mock as PinMock, State, Transaction as PinTx};
use epd_ssd167x::{Gdem0397t81p, Waveshare37, Ssd167x};

#[derive(Debug, Clone, PartialEq)]
enum Event { Command(u8), Data(Vec<u8>) }

#[derive(Clone)]
struct Shared { log: Rc<RefCell<Vec<Event>>>, dc_high: Rc<RefCell<bool>> }

struct LogSpi(Shared);
#[derive(Debug)] struct NoErr;
impl embedded_hal_async::spi::Error for NoErr {
    fn kind(&self) -> embedded_hal_async::spi::ErrorKind { embedded_hal_async::spi::ErrorKind::Other }
}
impl SpiErr for LogSpi { type Error = NoErr; }
impl SpiDevice<u8> for LogSpi {
    async fn transaction(&mut self, ops: &mut [Operation<'_, u8>]) -> Result<(), NoErr> {
        for op in ops {
            if let Operation::Write(buf) = op {
                let mut log = self.0.log.borrow_mut();
                if *self.0.dc_high.borrow() {
                    // data: coalesce into the trailing Data event
                    if let Some(Event::Data(d)) = log.last_mut() { d.extend_from_slice(buf); }
                    else { log.push(Event::Data(buf.to_vec())); }
                } else {
                    for &b in buf.iter() { log.push(Event::Command(b)); }
                }
            }
        }
        Ok(())
    }
}

struct LogDc(Rc<RefCell<bool>>);
impl PinErr for LogDc { type Error = core::convert::Infallible; }
impl OutputPin for LogDc {
    fn set_low(&mut self)  -> Result<(), Self::Error> { *self.0.borrow_mut() = false; Ok(()) }
    fn set_high(&mut self) -> Result<(), Self::Error> { *self.0.borrow_mut() = true;  Ok(()) }
}

/// Build a driver whose SPI+DC feed one shared log; RST/BUSY are simple mocks.
fn driver<P: epd_ssd167x::Panel>(busy_lows: usize)
    -> (Ssd167x<P, LogSpi, LogDc, PinMock, PinMock, NoopDelay>, Rc<RefCell<Vec<Event>>>) {
    let shared = Shared { log: Rc::new(RefCell::new(vec![])), dc_high: Rc::new(RefCell::new(false)) };
    let log = shared.log.clone();
    let rst = PinMock::new(&[PinTx::set(State::High), PinTx::set(State::Low), PinTx::set(State::High)]);
    // BUSY: each wait_busy = N highs then a low; supply `busy_lows` single-low polls.
    let busy = PinMock::new(&vec![PinTx::get(State::Low); busy_lows]);
    (Ssd167x::new(LogSpi(shared.clone()), LogDc(shared.dc_high.clone()), rst, busy, NoopDelay), log)
}

fn cmd(c: u8) -> Event { Event::Command(c) }
fn data(d: &[u8]) -> Event { Event::Data(d.to_vec()) }

#[tokio::test]
async fn gdem_init_matches_oracle() {
    // SW reset + 2 auto-write BUSY waits = 3 wait_busy, 1 low each.
    let (mut drv, log) = driver::<Gdem0397t81p>(3);
    drv.init().await.unwrap();
    let got = log.borrow().clone();
    assert_eq!(got, vec![
        cmd(0x12),
        cmd(0x18), data(&[0x80]),
        cmd(0x0C), data(&[0xAE,0xC7,0xC3,0xC0,0x80]),
        cmd(0x01), data(&[0xDF,0x01,0x00]),          // byte C = 0x00 (fixed)
        cmd(0x3C), data(&[0x01]),
        cmd(0x11), data(&[0x01]),
        cmd(0x44), data(&[0x00,0x00,0x1F,0x03]),      // X 0..799 PIXELS (fixed)
        cmd(0x45), data(&[0xDF,0x01,0x00,0x00]),
        cmd(0x4E), data(&[0x00,0x00]),
        cmd(0x4F), data(&[0xDF,0x01]),
        cmd(0x46), data(&[0xF7]),
        cmd(0x47), data(&[0xF7]),
    ]);
}
```
(Verify `busy_lows` against how many `wait_busy` calls `init` makes — each `wait_busy` here consumes one `State::Low` poll; if the mock under-/over-runs, adjust the count or give BUSY a never-fails stub. The exact DC/BUSY plumbing may need a tweak on first run — iterate until the stream matches.)

- [ ] **Step 2: Add full/fast/partial + Waveshare37 golden tests**

Add `#[tokio::test]`s asserting (via the same `driver`/log helper):
- `gdem_full_refresh_tail`: after `refresh_full`, the tail is `cmd(0x24)` + a `Data` of 48_000 bytes (assert `.len()==48_000`) → `cmd(0x21),data(&[0x40,0x00])` → `cmd(0x22),data(&[0xF7])` → `cmd(0x20)`.
- `gdem_fast_uses_0xC7`: after `refresh_fast`, tail `cmd(0x22),data(&[0xC7])` + `cmd(0x20)`.
- `gdem_partial_area_window_and_dual_plane`: `refresh_partial_area(Rectangle::new(Point::new(8,10),Size::new(16,10)))` → `cmd(0x11),data(&[0x01])`, `cmd(0x44),data(&[0x08,0x00,0x17,0x00])`, `cmd(0x45),data(&[0xD5,0x01,0xCC,0x01])`, `cmd(0x4E),data(&[0x08,0x00])`, `cmd(0x4F),data(&[0xD5,0x01])`, `cmd(0x24),data(&[0xFF;20])`, `cmd(0x22),data(&[0xCF])`, `cmd(0x20)`, then dual-plane `cmd(0x4E),data(&[0x08,0x00])`,`cmd(0x4F),data(&[0xD5,0x01])`,`cmd(0x26),data(&[0xFF;20])`.
- `waveshare37_init_x_window`: `init` on `Waveshare37` emits `cmd(0x44),data(&[0x00,0x00,0x17,0x01])` (XEA=279 == Waveshare reference) and the partial/full paths additionally emit `cmd(0x32)` (LUT load, since `LUTS=Some`) before `0x22`.

These assertions ARE Layer 1 (bit-packing via the `0x24` data) + Layer 3 (command structure) against the corrected oracle.

- [ ] **Step 3: Run + commit**

```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x --test golden_spi && cargo fmt --all
git add -A && git commit -m "test(epd): golden SPI command-stream e2e vs SSD1677+Waveshare oracle"
```

---

### Task 5: Layer 5 — unified UI → `Gray4Adapter` → `Ssd167x` → golden SPI

**Files:**
- Create: `dap/epd-ssd167x/tests/pipeline.rs`

**Interfaces:**
- Consumes: `Gray4Adapter` (Task 2), the `LogSpi`/`Event` helpers (copy the small logger from `golden_spi.rs` into this file, or factor into a shared `tests/common/mod.rs`), `eink_ui` widgets (`ProgressBar`, `List`) drawn in `Gray4`.

- [ ] **Step 1: Write the unified pipeline test**

Create `dap/epd-ssd167x/tests/pipeline.rs`. In a `#[tokio::test]`: wrap an `Ssd167x<Gdem0397t81p, LogSpi, LogDc, …>` in a `Gray4Adapter`, draw a Gray4 scene (a `ProgressBar` + a couple of `List` rows from `eink_ui`, or plain `embedded_graphics` `Rectangle`s in `Gray4` if wiring `eink_ui` widgets into a test target is heavy), then `.await` `adapter.inner_mut().refresh_full()` and assert the golden stream ends with `0x22←0xF7` + `0x20`, and that the flushed `0x24` data length is 48_000. Then draw a small change, compute its dirty `Rectangle` (8-aligned), `.await refresh_partial_area(dirty)`, and assert the window commands equal the dirty rect (`0x44`/`0x45` args) and the `0x24` data length equals `(w/8)*h`.
```rust
// Sketch — fill in the eink_ui draw or embedded_graphics Gray4 primitives:
let (drv, log) = driver::<Gdem0397t81p>(/* busy lows */);
let mut ui = Gray4Adapter::new(drv);
Rectangle::new(Point::new(0,0), Size::new(64, 16))
    .into_styled(PrimitiveStyle::with_fill(Gray4::BLACK))
    .draw(&mut ui).unwrap();
ui.inner_mut().refresh_full().await.unwrap();
// assert tail of `log` == full-refresh oracle; assert the 0x24 Data.len()==48_000.
```

- [ ] **Step 2: Add a saved-PNG artifact of the firmware now-playing (non-golden)**

(This lives better in `dap/sim` — see Task 6. Keep Task 5 to the driver pipeline + SPI assertions. If a 1bpp PNG dump of the driver framebuffer is wanted, add `#[cfg(test)] pub fn framebuffer(&self) -> &[u8]` to the driver and render it with the `image` crate — optional; the golden SPI stream is the real lock.)

- [ ] **Step 3: Run + commit**

```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p epd-ssd167x --test pipeline && cargo fmt --all
git add -A && git commit -m "test(epd): unified UI->Gray4Adapter->driver->SPI pipeline e2e"
```

---

### Task 6: Layer 4+2 — refresh-policy/dirty-region + full-screen render (dap/sim)

**Files:**
- Modify: `dap/sim/tests/refresh_policy_headless.rs`
- Create: `dap/sim/tests/screens_render.rs`

**Interfaces:**
- Consumes: the real `App`/`firmware::step`, `RefreshDecider`/`RefreshAction`, `SimDisplay` (Gray4 + `save_png`), `now_playing::render`, `DirtyTracker` — all existing.

- [ ] **Step 1: Extend the refresh-policy e2e**

In `dap/sim/tests/refresh_policy_headless.rs`, add tests (mirroring the file's existing style driving `firmware::step`/`App::render`):
- `full_refresh_forced_after_max_partials`: issue `MAX_PARTIALS_BEFORE_FULL` minor changes spaced past `MIN_PARTIAL_INTERVAL_MS`; assert the (N+1)th `RefreshAction::Full` and that `SimDisplay::full_refresh_count()` incremented + `partial_refresh_count()` stopped at N.
- `dirty_rect_maps_to_partial_area`: a minor change → `RefreshAction::Partial(area)` with `SimDisplay::last_partial_refresh_area() == Some(area)` and `area` within the panel bounds.
- Keep the existing no-per-tick-flash + ghosting-bound tests green.

- [ ] **Step 2: Full-screen now-playing render test + PNG artifact**

Create `dap/sim/tests/screens_render.rs`:
```rust
use dap_core::screens::now_playing::{self, NowPlayingView};
use dap_sim::SimDisplay;
use embedded_graphics::prelude::*;

#[test]
fn now_playing_renders_non_blank_and_dumps_png() {
    let mut d = SimDisplay::new();
    let view = NowPlayingView { title: "Golden Hour", elapsed_s: 73, total_s: 212,
        volume: 60, battery_permille: 820, playing: true };
    now_playing::render(&mut d, &view).unwrap();
    assert!(d.non_blank_pixel_count() > 0, "now-playing must draw ink");
    assert!(d.coverage() > 0.0 && d.coverage() < 1.0);
    d.save_png("../target/screens_now_playing.png").unwrap(); // artifact, not a golden
}
```
(Match the real `NowPlayingView` field names/types from `dap/core/src/screens/now_playing.rs`; the implementer reads them to get the struct literal exact.)

- [ ] **Step 3: Run + commit**

```bash
cd /d/dev/soulaudio/listener/dap && cargo test -p dap-sim --test refresh_policy_headless --test screens_render && cargo fmt --all
cd /d/dev/soulaudio/listener && cargo xtask verify
git add -A && git commit -m "test(dap-sim): refresh-policy full-every-N + dirty-rect + now-playing render"
```

---

### Task 7: Cited correlation doc

**Files:**
- Create: `docs/hardware/DISPLAY-SSD1677-DRIVER-CORRELATION.md`
- Modify: `docs/hardware/DISPLAY-SSD1677-3IN7.md` (cross-link from §8)

- [ ] **Step 1: Write the correlation doc**

Create `docs/hardware/DISPLAY-SSD1677-DRIVER-CORRELATION.md` containing: (1) a per-command table — datasheet §/page, Waveshare `EPD_3in7` bytes, our *corrected* driver bytes, ✅/note; (2) the authoritative init + full/partial/fast/sleep sequences (datasheet §9 Fig 9-1 + Waveshare `EPD_3IN7_1Gray_Init`/`_Display`/`_Display_Part`); (3) the BUSY/timing model (active-high poll-to-low; our 2 s timeout; WS's 200 ms settle we omit); (4) a **"hardware-validate at bring-up" checklist**: X-window 8px/byte auto-increment, Y-decrement + `y_to_ram` vs Waveshare's Y-increment (double-reversal risk), partial `0xCF`, border LUT1 vs Waveshare LUT3, booster 5th byte `0x80` (DS Level-2) vs WS `0xC0`, omitted VCOM/`0x03`/`0x04`/`0x37`, and the deep-sleep `0x03` change. Cite sources (SSD1677 datasheet Rev 1.0 §7/§8/§9/§11; `waveshareteam/e-Paper` `EPD_3in7.c`).

- [ ] **Step 2: Cross-link + commit**

In `DISPLAY-SSD1677-3IN7.md` §8, add a line: "Full per-command datasheet↔driver correlation + the hardware-validate checklist: see `DISPLAY-SSD1677-DRIVER-CORRELATION.md`." Then:
```bash
git add -A && git commit -m "docs(hardware): SSD1677 datasheet<->driver correlation + bring-up validation checklist"
```

---

## Out of scope (named follow-ups)
- Async→sync port reconciliation + the full Phase-E `board-h7a3` adapter (the pipeline e2e `.await`s the driver directly).
- A firmware Browse screen (Phase 2b) — Layer 2/5 use the `List` widget + windowed-partial path.
- 4-gray dual-plane draw path (the adapter thresholds to mono).
- On-hardware validation of the Task 1 fixes (board SWD-dead; docs are the oracle).
- `embedded-graphics-simulator` / `insta` — omitted as redundant with `SimDisplay`+`image`; the golden SPI stream is the lock.

## Self-review notes
- **Spec coverage:** A→Task 1; B→Task 2; C L1/L2→Task 3+4, L3→Task 4, L4→Task 6, L5→Task 5; D→Task 7. Spec's `embedded-graphics-simulator`+`insta` intentionally omitted (documented above) — `SimDisplay`/`MockDisplay`/`image` cover the need; the golden SPI stream is the real correctness lock.
- **Type consistency:** `Gray4Adapter<D>`, `LogSpi`/`LogDc`/`Event`, `set_ram_x_range(u16,u16)`/`set_ram_x_counter(u16)`, `OTP_PARTIAL==0xCF` used consistently across tasks.
- **Fix↔golden consistency:** Task 1's corrected vectors (`0x44←00,00,1F,03`; `0x01←DF,01,00`; `0x10←03`; partial `0x44←08,00,17,00`/`0x22←CF`) are exactly what Task 4's golden tests assert.
- **Known soft spots (flagged in-plan):** the `LogSpi` BUSY-poll count + partial `0xCF` are the two items most likely to need an iterate-to-green pass / hardware confirmation.
