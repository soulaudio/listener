# Display slice — doc-correctness fixes + e2e quality harness + Gray4 adapter (design)

**Status:** approved design, ready for an implementation plan.
**Date:** 2026-12-16.
**Builds on:** the `epd-ssd167x` driver (spec `2026-12-16-epd-ssd167x-driver-design.md`, landed).

## Goal

Turn the `epd-ssd167x` display slice into a **correctness-gated, extensively-tested** vertical: (1) correct the driver's command sequences to match the SSD1677 datasheet + the working Waveshare `EPD_3IN7` reference (several divergences were carried verbatim from the salvaged v1 driver and were never hardware-validated); (2) add a `Gray4`→1bpp adapter so the Gray4 UI can drive the BinaryColor driver host-side; (3) build a 5-layer host e2e/golden test suite that encodes the authoritative documented sequences as its oracle; (4) derive the datasheet + Waveshare knowledge into the slice as a cited correlation doc.

## Why

A deep documentation correlation (SSD1677 datasheet Rev 1.0 §7/§8/§9 + Waveshare `EPD_3IN7.c`) found that the driver — faithful to v1, and faithfully preserved by the genericization's regression lock — **diverges from both authoritative sources on several commands**, most importantly the RAM-X window being encoded in **byte units** where the datasheet range (0–959 sources) and the *working* Waveshare reference (`XEA = WIDTH−1`) both require **pixel units**. The board is dead, so nothing has been hardware-validated; the documentation is therefore the oracle. "Extensive e2e + correlate docs" thus means: golden tests that assert the *documented* sequences, driver fixes to match them, and a cited doc recording the correlation and the residual hardware-validate items.

## Global constraints (every task inherits these)

- `#![forbid(unsafe_code)]` + `#![cfg_attr(not(test), no_std)]` on the driver + adapter crates; no `alloc`; no nightly.
- `embedded-graphics 0.8`; driver bus stays async `SpiDevice`/`DelayNs` + blocking DC/RST/BUSY.
- `epd-waveshare` BANNED (ADR 0009) — the Waveshare `waveshareteam/e-Paper` C reference is a documentation source, not a dependency.
- Every behavioral fix carries a cited rationale (datasheet §/Waveshare function) and a `// hardware-validate at bring-up` note — the board is dead; docs are the oracle, not silicon.
- Logging only via the `obs` facade (ADR 0017); keep the driver log-free.
- Two workspaces: driver/adapter + arch-tests in `dap/`; `dap/sim` + `eink-ui` + `eink-specs`. Run `cargo fmt --all` (in `dap`) before commits. Keep arch gates + `cargo xtask verify` green.

## Research basis (cited)

Three 2026-12-16 research passes back this design:
- **SSD1677 datasheet↔Waveshare↔driver correlation** — per-command table + the ~11 divergences; findings §A below. Sources: SSD1677 datasheet Rev 1.0 (`files.waveshare.com/upload/2/2a/SSD1677_1.0.pdf`) §7 command table, §8 descriptions, §9 Fig 9-1 flow, §11 electrical; Waveshare `waveshareteam/e-Paper` `EPD_3in7.c` (`EPD_3IN7_1Gray_Init`/`_Display`/`_Display_Part`, `Load_LUT`, `Sleep`, LUTs).
- **Rust host e2e / golden-test patterns** — the 5-layer suite; the mipidsi `LogSpi` command-stream logger; `MockDisplay`/`SimulatorDisplay`/`insta`. Sources in §C.
- **Display-slice host-testability map** — the two verticals, the color-model gap, the existing `ui_headless.rs`/`refresh_policy_headless.rs` templates, `SimDisplay` (Gray4 + PNG), `now_playing` renderer, the `List` widget.

---

## A. Driver correctness fixes

Each change is to `dap/epd-ssd167x/src/{driver.rs,panel.rs}`, with a cited comment + a hardware-validate note. The driver's byte-level tests are updated to the corrected values (they become the golden lock).

### A1 — 🔴 RAM-X window in PIXEL units (the load-bearing fix)
The SSD1677 `0x44`/`0x4E` X fields are 10-bit (0–959 = 960 sources − 1) → **pixels**. Waveshare (280-wide) sets `0x44 ← 00,00,17,01` (XEA = 279 = WIDTH−1) and writes `WIDTH/8` bytes; it works, proving pixel-unit windows with 8-px/byte RAM auto-increment. Our driver encodes XEA in bytes (`WIDTH/8−1` = 99 for 800), so the X window spans only ~1/8 of each row.
- `set_ram_x_range` / `set_ram_x_counter` change to take **u16 pixel** values and emit the low+high bytes (`[x&0xFF, x>>8]`) — today they take `u8` and hardcode the high byte `0x00`, which cannot express 799.
- `set_full_window`: X range `0 ..= P::WIDTH-1` (pixels); X counter `0` (+`P::X_OFFSET` in pixels when nonzero). Y range/counter are already pixel-correct (479), unchanged.
- `refresh_partial_area`: RAM-X start = `x` (pixel, 8-aligned), end = `x + w − 1` (pixel); X counter = `x`. **Framebuffer region indexing stays in bytes** (`x/8`, `w/8` bytes/row). The 8-px alignment validation is unchanged.
- Expected post-fix bytes: Gdem `0x44 ← 00,00,1F,03` (XEA=799); Waveshare37 `0x44 ← 00,00,17,01` (XEA=279, == Waveshare).

### A2 — 🟠 Deep-sleep `0x10 ← 0x03`
Datasheet documents only `A[1:0]`=`00` (normal) / `11` (deep sleep) = `0x03`; Waveshare uses `0x03`. Our `0x01` is undocumented (an SSD1680 convention) and the "preserves RAM" comment contradicts §11 ("cannot retain RAM"). Change `sleep()` data byte `0x01`→`0x03`; fix the comment to "deep sleep; RAM not retained."

### A3 — 🟠 `0x01` byte C → `0x00`
Today `[0xDF,0x01,0x02]`; `0x02` = SM=1,TB=0, and the comment's claimed "TB=1" is **Reserved** (§8.1). Waveshare uses `0x00` (GD=0,SM=0,TB=0). Change byte C `0x02`→`0x00`; fix the comment. (Gate count `0xDF,0x01` = 479 unchanged.)

### A4 — 🟡 Partial `0x22 ← 0xCF`
`0xFC` is not in the datasheet's documented DisplayUpdateCtrl2 set `{80,01,C0,91,99,B1,B9,C7,CF,F7,FF}`. Use `0xCF` (en clk + analog, DISPLAY mode 2, dis) — the value Waveshare reuses for its 1-gray refresh — replacing `OTP_PARTIAL`'s `0xFC`. Cite + hardware-validate. (Full `0xF7` and fast `0xC7` are already documented — unchanged.)

### A5 — 🟢 Dead code + doc nits
- Remove `UPDATE_FULL_FAST = 0xD7` (undocumented, unused — `refresh_fast` emits `OTP_FAST=0xC7`) and the `test_refresh_flag_values` assertion on it.
- `Command::WriteLut` doc comment "112 data bytes" → **105** (datasheet §7; our LUTs are 105 B).
- `Command::Nop = 0xFF` → `0x7F` (datasheet NOP), or remove (unused). Keep whichever keeps clippy clean; prefer the correct `0x7F`.
- Leave the `0x46`/`0x47` BW/RED labels as-is with a `// NOTE:` that §7 and §9 of the datasheet disagree on the naming (a datasheet self-contradiction) — functionally both planes fill white with `0xF7`; do not "fix" into a regression.

### A6 — update the byte-level tests to the corrected oracle
`test_init_sequence` (`0x44`→`00,00,1F,03`, `0x01`→`DF,01,00`), `test_set_window_coordinates` (X in pixels), `test_deep_sleep_command` (`0x10`→`03`), `partial_area_programs_window_and_dual_plane` (X window/counter in pixels; `0x22`→`CF`), `test_refresh_flag_values` (drop `0xD7`; partial `0xCF`). These updated assertions ARE the golden lock going forward.

---

## B. `Gray4Adapter` — Gray4 → 1bpp bridge

New module `dap/epd-ssd167x/src/gray.rs`:
```rust
/// Presents a `Gray4` DrawTarget over any BinaryColor DrawTarget (the driver),
/// thresholding luma → black/white so the Gray4 UI can drive the 1bpp driver.
pub struct Gray4Adapter<D> { inner: D }
impl<D> Gray4Adapter<D> { pub fn new(inner: D) -> Self; pub fn inner_mut(&mut self) -> &mut D; pub fn into_inner(self) -> D; }
impl<D: DrawTarget<Color = BinaryColor>> DrawTarget for Gray4Adapter<D> {
    type Color = Gray4; type Error = D::Error;
    // luma() < THRESHOLD → BinaryColor::On (black); else Off (white).
}
impl<D: OriginDimensions> OriginDimensions for Gray4Adapter<D> { /* forward size */ }
```
- Threshold: `Gray4::luma()` (0–15) `< 8` → black (`On`), else white (`Off`) — a simple midpoint; documented as the v1 quantizer (dithering is a later refinement).
- Pure, `no_std`, no-unsafe, host-testable, and production-reusable: the deferred Phase-E board adapter composes `Gray4Adapter` + the async→sync executor bridge (that reconciliation stays out of scope).
- Unit tests: luma threshold at boundaries (7→black, 8→white), white/black extremes, bounds forwarding.

---

## C. The 5-layer host e2e suite

Layered by value-per-maintenance (mipidsi/epd-waveshare/embedded-graphics precedents).

**Layer 1 — Framebuffer bit-packing unit tests** (`epd-ssd167x`, inline). Draw `embedded-graphics` primitives (`Rectangle` fill, a `Line`, text via a mono font) into `Ssd167x<Gdem0397t81p,…>` and `<Waveshare37,…>` via `draw_iter`, assert exact 1bpp bytes (MSB-first, 1=white/0=black) at known offsets, both panels, incl. the row-stride boundary. Pattern: epd-waveshare `graphics.rs`.

**Layer 2 — Render→pixel assertions** (`epd-ssd167x` for widgets; `dap/sim` for full screens).
- Small widgets via `embedded_graphics::mock_display::MockDisplay::assert_pattern` (ASCII-art): a `ProgressBar`, `List` rows, and text glyphs drawn in `BinaryColor` — self-documenting, visual-diff on failure.
- Full now-playing via `SimulatorDisplay<Gray4>` (headless) — assert coverage + key-band pixels. (Reuses the existing `SimDisplay` where it already fits.)

**Layer 3 — Golden SPI command-stream e2e** (`epd-ssd167x/tests/`). Implement a mipidsi-style DC-aware logger:
```rust
enum Event { Command(u8), Data(Vec<u8>) }   // writes while DC=low → Command; DC=high → Data (coalesced)
struct LogSpi { log: Rc<RefCell<Vec<Event>>>, dc: Rc<RefCell<bool>> }  // impls embedded_hal_async::spi::SpiDevice
```
Drive `init` / `refresh_full` / `refresh_fast` / `refresh_partial_area(rect)` on both panels and assert the `Event` stream matches the **corrected** oracle (A1–A6) — commands as named opcodes, data coalesced per phase (readable for the 48 KB flush: assert `Data.len()` + head bytes, not every byte). Keep `embedded-hal-mock` only for the short BUSY-pin expectations. This is where the datasheet/Waveshare oracle (§D) is encoded as assertions.

**Layer 4 — Refresh-policy + dirty-region e2e** (`dap/sim/tests/`, extend `refresh_policy_headless.rs`). Full-every-N (`MAX_PARTIALS_BEFORE_FULL`), first-frame-full, minor→`Partial`, content→`Full`, ghosting bound, min-interval throttle, and the dirty-rect→window mapping (the dirty `Rectangle` the `RefreshDecider` emits maps to the driver window — asserted structurally through the unified pipeline in Layer 5).

**Layer 5 — Unified pipeline e2e** (`epd-ssd167x/tests/`, the D2 payoff). In a `#[tokio::test]`: render a `NowPlayingView` + a `List`/`ProgressBar` scene through `DirtyTracker` into `Gray4Adapter<Ssd167x<Panel, LogSpi, …>>` (sync `DrawTarget` draws), then `.await` `driver.refresh_full()` / `driver.refresh_partial_area(dirty)` → assert the golden `Event` stream (window == dirty rect, data length == rect bytes). One unbroken UI-widgets→driver→SPI test. Optional: `insta` `assert_binary_snapshot!` of a now-playing PNG (0-tolerance, 1–2 screens only).

---

## D. Cited correlation doc

`docs/hardware/DISPLAY-SSD1677-DRIVER-CORRELATION.md`: the per-command datasheet §7/§9 + Waveshare `EPD_3IN7` oracle vs our (corrected) driver bytes, the authoritative init/full/partial/fast sequences (quoted), the BUSY/timing model, and a "residual hardware-validate at bring-up" checklist (X-window 8px/byte increment, Y-reversal double-remap vs Waveshare's Y-increment, partial `0xCF`, border LUT1 vs Waveshare LUT3, booster 5th byte, omitted VCOM/voltages). Cross-link from `DISPLAY-SSD1677-3IN7.md` §8.

---

## Testing strategy summary
- Driver-level (Layers 1,2-widgets,3,5 + adapter) live in `epd-ssd167x` (has `tokio`, `embedded-hal-mock`); add dev-deps `embedded-graphics-simulator` (`default-features=false`, headless) + `insta`.
- Firmware UI + refresh-policy (Layer 2-fullscreen, Layer 4) live in `dap/sim` (has `image`, the `App`, the existing templates).
- All host `std` tests; the crates stay `no_std` for non-test builds. `cargo fmt`/clippy `-D warnings`/`cargo xtask verify` stay green.

## Out of scope (named follow-ups)
- **Async→sync port reconciliation + the full Phase-E `board-h7a3` adapter** — the unified e2e `.await`s the driver's async methods inside a `#[tokio::test]`; wiring `Gray4Adapter` into the sync `dap_core::display::EinkRefresh` port (executor bridge) stays Phase-E.
- **A firmware Browse screen** (Phase 2b) — Layer 2/5 exercise the `List` widget + windowed-partial path, not a new screen.
- **4-gray draw path** (driver is mono) — the `Gray4Adapter` thresholds; true 2-bit dual-plane is the earlier-named follow-up.
- **On-hardware validation** of every A-fix — gated on a working board (current one is SWD-dead).

## Open decisions resolved
- Divergences: **fix to docs + golden-lock** (not document-and-defer).
- E2E reach: **build `Gray4Adapter`** for one unified UI→driver→SPI pipeline e2e.
- Partial mode byte: `0xCF` (documented; Waveshare-reused), replacing undocumented `0xFC`.
- Quantizer: midpoint luma threshold (`<8`→black); dithering deferred.
