# E-paper minimal panel bring-up (board-h7a3 + Waveshare 3.7" / SSD1677) — Design

**Status:** approved 2026-12-16 (brainstorming). Next: implementation plan (writing-plans).

**Goal:** Prove, on real silicon, that the physically-wired Waveshare 3.7" e-Paper
HAT (SSD1677 controller, 280×480) works end to end from `board-h7a3` — correct
wiring, a correct SPI1 + GPIO bring-up, and the `epd-ssd167x` driver's SSD1677
command/byte sequence — by driving the panel to show **one test pattern via a
single full refresh**, then parking it in **deep sleep**. This is the storage
slice's `bench` analogue: a direct, feature-gated hardware probe that de-risks the
driver on silicon *before* the (much larger) App display-port integration.

## Why standalone first (the impedance mismatch)

The `epd-ssd167x` driver and `dap_core`'s `Display` port do not yet connect, and
closing the gap is a big, separate slice:

| | `epd-ssd167x` driver | `dap_core::Display` port (what `App` drives) |
|---|---|---|
| Execution | **async** (`embedded_hal_async` SPI + delay) | **sync** (`full_refresh`/`partial_refresh` return `Result` synchronously; `DrawTarget::draw_iter` is sync) |
| Colour | **`BinaryColor`** `DrawTarget` | **`Gray4`** `DrawTarget` |
| Geometry | **280×480** (`Waveshare37`) | `StubDisplay` hardcodes **800×480** (production `Gdem0397t81p`) |

Fully wiring the driver into `App::render` needs three bridges — **async→sync**
(the hard, explicitly-deferred executor bridge), **Gray4→BinaryColor**
(`Gray4Adapter` exists for this), and **geometry reconciliation**. None of that is
needed to light the panel: `board-h7a3`'s `main` is already an
`#[embassy_executor::main] async fn`, so a standalone bring-up drives the async
driver directly. That is exactly what validates the driver's byte sequence — which
is currently **doc-correct and golden-tested but never run on silicon** (the dev
board was SWD-dead when the driver was written; it is debuggable again as of
2026-12-16).

## Scope

**In scope**
- A `DISPLAY_SPI1` pin profile in `dap_hw_spec::devboard` (+ drift-gate test),
  mirroring `SD_SPI3`.
- Async SPI1 (TX-only, DMA) + GPIO bring-up on `board-h7a3`.
- A feature-gated (`display-bringup`) module that constructs `Ssd167x<Waveshare37>`,
  runs `init()` → draw test pattern → `refresh_full()` → `sleep()`, logging each
  step + the 7-item hardware checklist over RTT.
- Add `epd-ssd167x` as a `board-h7a3` dependency under the new feature.

**Out of scope (named future milestones, do NOT build here)**
- The async→sync executor bridge.
- `Gray4Adapter` into the real `Display` port / wiring the driver into `App`.
- 280×480-vs-800×480 geometry reconciliation (the `StubDisplay`/`RefreshDecider`
  `PANEL` assumption).
- The `now_playing` UI on hardware.
- The deep-sleep-when-idle / full-refresh-every-≤24 h *policy* in the run loop
  (the bring-up deep-sleeps once; the ongoing policy is the port slice's job).

## Wiring (SPI1 / CN7) — the physical build, for reference

Source: `docs/hardware/DEV-BOARD-WIRING-PLAN.md` §3. Bus: SPI1, mode 0, MSB-first,
3.3 V, write-only (4-wire). **No solder-bridge change** — factory default keeps
LD1 on PB0, leaving PA5 a clean SPI1_SCK.

| Signal | STM32 | CN7 (Zio) | Role | Wire |
|---|---|---|---|---|
| SCK/CLK | PA5 | D13 (pin 10) | SPI1_SCK (AF5) | yellow |
| MOSI/DIN | PA7 | D11 (pin 14) | SPI1_MOSI (AF5) | blue |
| CS | PD14 | D10 (pin 16) | GPIO out | orange |
| DC | PD15 | D9 (pin 18) | GPIO out (low=cmd / high=data) | green |
| RST | PA6 | D12 (pin 12) | GPIO out | white |
| BUSY | PB9 | D14 (pin 4) | GPIO **in**, active-HIGH | purple |
| VCC | — | `+` rail (CN8 pin 7) | 3.3 V | grey |
| GND | — | `−` rail (CN8 pin 11/13) | GND | brown |

## Architecture & flow

A single feature-gated module `board-h7a3/src/display_bringup.rs`, called once from
`main` (when `display-bringup` is enabled) after clocks are up. It owns the SPI1 +
GPIO peripherals, builds the driver, and runs the one-shot sequence. Afterwards the
normal loop continues (the panel is asleep; the `App` still uses `StubDisplay`).

```
run(spi1, pa5, pa7, tx_dma, cs=pd14, dc=pd15, rst=pa6, busy=pb9):
  spi_cfg.frequency = devboard::DISPLAY_SPI_HZ   // 2 MHz, mode 0 (embassy default)
  bus = Spi::new_txonly(SPI1, PA5, PA7, tx_dma, spi_cfg)     // async, DMA, no MISO
  dev = ExclusiveDevice::new(bus, Output(PD14), embassy_time::Delay)   // async SpiDevice, owns CS
  mut epd = Ssd167x::<Waveshare37,_,_,_,_,_>::new(dev, Output(PD15), Output(PA6), Input(PB9), Delay)
  epd.init().await            // HW reset → SW reset → booster → window → clear-white
  draw_test_pattern(&mut epd) // embedded-graphics into the driver's BinaryColor framebuffer
  epd.refresh_full().await    // ~3 s, BUSY-waited, 2 s safety timeout
  epd.sleep().await           // deep sleep 0x10←0x03  — ALWAYS reached (see error handling)
  // log the 7-item checklist prompts over RTT; return
```

## Components (small, independently reviewable units)

1. **`dap_hw_spec::devboard::DISPLAY_SPI1`** — `&[DevPin]` for the 6 signals above,
   plus `pub const DISPLAY_SPI_HZ: u32 = 2_000_000;`. Add the drift-gate test that
   the board actually uses these pins (mirror the SD profile's gate). ADR 0007
   requires the profile not precede real use — it is added in the same change that
   wires the pins.
2. **SPI1 async init** — `embassy_stm32::spi::Spi::new_txonly(p.SPI1, p.PA5, p.PA7,
   <tx_dma>, cfg)` (pick an available DMA channel at plan time), then
   `embedded_hal_bus::spi::ExclusiveDevice::new(bus, cs, Delay)` for the async
   `SpiDevice` (it owns CS=PD14 and asserts it per transaction).
3. **GPIO** — `Output::new(PD15, Level::Low, …)` (DC), `Output::new(PA6, Level::High,
   …)` (RST, idle-high), `Input::new(PB9, Pull::None)` (BUSY).
4. **`display_bringup::run`** — the one-shot sequence above.
5. **Dep + feature** — `epd-ssd167x` (path dep) under a new `display-bringup`
   feature on `board-h7a3`, gated like `bench`. Pulls `eink-specs` transitively.

## Test pattern

Drawn with `embedded-graphics` primitives through the driver's
`DrawTarget<Color = BinaryColor>` (recall: `BinaryColor::On` = black). Chosen so one
glance resolves coverage + orientation + mirroring:

- **2-px full-perimeter border** → full-width X-window fill, no edge clipping
  (checklist #1).
- **Two corner-to-corner diagonals** → full-area addressing.
- **One asymmetric filled marker** — a 20×20 px black square in the **top-left only**
  → orientation / vertical-mirror check (checklist #2): if it shows bottom-left the
  gate scan is double-reversed.
- **Text** `SOUL AUDIO` and `3.7" EPD OK` (embedded-graphics mono font) → text
  renders + is readable (not mirrored/garbled).

## SPI configuration

- Mode 0 (CPOL=0, CPHA=0), MSB-first (embassy default); **2 MHz** start — the panel
  tolerates ≤20 MHz but jumpers want conservative; a proven build ran ~2.65 Mbit/s.
  Raise only after first light succeeds and only on a soldered link.
- Write-only: `new_txonly` (no MISO; RST reuses the ex-MISO pin PA6 as GPIO).

## Error handling & safety (load-bearing)

- **`sleep()` is always reached.** The SSD1677 generates its own ±~20 V on-chip; a
  panel left *energised after a refresh* with no deep sleep is **permanently
  damaged** (`DISPLAY-SSD1677-3IN7.md` §5). So `run` deep-sleeps even if a refresh
  errors (structure the refresh result handling so `sleep()` runs on every path,
  then surface the error). An *un-initialised* powered panel is safe (charge pump
  off) — the danger is only post-refresh idle.
- **One-shot.** Exactly one `refresh_full()`; no refresh loop (unbounded partials
  ghost irreversibly; animation is never appropriate).
- **Bounded BUSY.** The driver polls BUSY (active-HIGH) with a 2 s timeout →
  `DisplayError::Timeout`, never an infinite hang; `run` logs and still sleeps.
- **Conservative clock** (2 MHz) for the first hand-wired link.
- Every step logs to RTT (`obs::info!`) so a failure pinpoints the stage.

## Testing & validation

- **Host:** no new host tests. The driver's emitted byte sequence is already the
  subject of the golden-SPI oracle (`dap/epd-ssd167x/tests/golden_spi.rs`); this
  slice only *uses* the driver, it does not change its bytes.
- **On-hardware:** build **`--release`** (dev-profile debug builds HardFault the
  board — see `board-h7a3`'s stack note), flash, and walk the **7-item
  hardware-validate checklist** from `docs/hardware/DISPLAY-SSD1677-DRIVER-CORRELATION.md`
  §5 against what the panel physically shows, recording the result of each:
  1. X-window 8 px/byte auto-increment (full-width row fill).
  2. Y-decrement vs WS Y-increment — no double-reversal (not vertically mirrored).
  3. Partial `0x22 ← 0xCF` — (not exercised by this full-refresh-only milestone; note as deferred).
  4. Border `0x3C ← 0x01` (LUT1) vs WS `0x03` — border appearance.
  5. Booster 5th byte `0x80` (DS Level2) vs WS `0xC0` — contrast/ghosting.
  6. Omitted `0x2C` VCOM / `0x03`/`0x04` voltages / `0x37` — OTP/POR defaults suffice?
  7. Deep-sleep `0x03` + post-BUSY settle — low-power entry + stable image.
- **Pre-flash review:** 3 passes over (a) the `DISPLAY_SPI1` profile vs the §3
  wiring table, (b) the `init → draw → refresh_full → sleep` sequence, (c) that
  `sleep()` is unconditionally reached. This is the "don't fry it" gate.

## Driver API reference (for the implementer)

- `Ssd167x::<P: Panel, SPI, DC, RST, BUSY, DELAY>::new(spi, dc, rst, busy, delay)`
  where `SPI: embedded_hal_async::spi::SpiDevice`, `DELAY:
  embedded_hal_async::delay::DelayNs`, `DC/RST: embedded_hal::digital::OutputPin`,
  `BUSY: embedded_hal::digital::InputPin` (active-HIGH).
- `async fn init(&mut self) -> Result<(), DisplayError>`
- `async fn refresh_full(&mut self) -> Result<(), DisplayError>` (~3 s)
- `async fn sleep(&mut self) -> Result<(), DisplayError>` (deep sleep `0x10←0x03`)
- Driver impls `DrawTarget<Color = BinaryColor, Error = DisplayError>` +
  `OriginDimensions` (`size = 280×480`); `BinaryColor::On` → black (bit 0),
  `BinaryColor::Off` → white (bit 1). Draw, then `refresh_full()` pushes it.
- `Waveshare37`: `WIDTH=280`, `HEIGHT=480`, `Mono`, `GATE_SCAN_REVERSED=true`,
  `DATA_ENTRY_MODE=0x01`, `LUTS=Some(WS37_1GRAY)`, `Buffer=[u8; 16_800]`.
- embassy glue: `Spi::new_txonly(SPI1, PA5, PA7, tx_dma, cfg)` →
  `ExclusiveDevice::new(bus, Output(PD14), embassy_time::Delay)`; `DELAY` =
  `embassy_time::Delay`.
