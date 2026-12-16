# Dev-board display: Waveshare 3.7″ e‑Paper HAT (SSD1677, 480×280)

Authoritative facts + the long‑term‑sensible wiring for driving the Waveshare 3.7″
e‑Paper HAT from the NUCLEO‑H7A3ZI‑Q dev board. Every spec is cited (§ Sources).
This is the **dev** display; the **production** panel is the GDEM0397T81P (800×480,
same SSD1677/SSD2677 family) — see `hardware/elec/src/display.ato`.

## 1. Panel + controller
- **Model:** Waveshare "3.7inch e‑Paper HAT" (PCB breakout version — the onboard
  regulator/level‑shifter version, not the bare FPC panel).
- **Resolution:** 480×280 px (landscape marketing number). **Controller native
  geometry is 280 wide × 480 tall (portrait)** — Waveshare's driver + the Rust
  `epd-waveshare::epd3in7` use `WIDTH=280 / HEIGHT=480`. **Firmware frame‑buffer math
  must use 280×480 internally**; landscape is a rotation.
- **Controller:** SSD1677 (Solomon Systech) — embeds booster, regulators, oscillator,
  temperature sensor, and the waveform LUT OTP. Max panel it drives: 960×680.
- **Grayscale:** 4 gray levels (2‑bit) NATIVE on the base HAT (not a separate SKU).
  Matches the firmware's `Gray4` `Display` port — but the current `epd-ssd167x`
  driver writes 1‑bit B/W (`BinaryColor`); a 4‑gray path is a follow‑up.
- **⚠ Don't confuse** with the "3.7inch e‑Paper HAT+ (G)" — that's a *different*
  416×240 4‑colour panel, same marketing name.
- Active area 47.32 × 81.12 mm; pitch 0.169 mm.

## 2. Interface — 8 signals, write‑only 4‑wire SPI
`VCC, GND, DIN(MOSI), CLK(SCK), CS, DC, RST, BUSY`. **No MISO** (write‑only; the
SSD1677 has an SPI read mode but the HAT/drivers never use it).
- `CS#` active‑low, `RST` active‑low, `DC` low=command / high=data (hold the level
  for the whole byte), `BUSY` output **active‑HIGH** (busy=high, idle=low).
- BS1 strap selects 4‑wire (separate DC) vs 3‑wire 9‑bit SPI; the HAT ships **4‑wire**
  (a solder jumper near the connector is labelled 3‑line/4‑line — leave it 4‑line).
- Waveshare's own STM32 demo wiring (STM32F103): DIN→PA7, CLK→PA5, CS→PA4, DC→PA2,
  RST→PA1, BUSY→PA3 — i.e. **SPI1 + 4 GPIO**.

## 3. Electrical
- **Supply: 3.3 V** (HAT V2.1+ has a TXS0108E level shifter + RT9193‑33 LDO and also
  tolerates 5 V; at 3.3 V the shifter is pass‑through — **no series resistors, no
  level shifting needed** from the 3.3 V MCU).
- **No external high voltage:** the SSD1677 generates VGH/VGL/VSH/VSL/VCOM (±~20 V)
  on‑chip via its charge pump. Supply only VCC + GND.
- Current: idle ≈0 (sleep 1–40 µA), refresh ≈50 mW (operating VCI ~2 mA).
- Logic levels: VDDIO 2.2–3.7 V → 3.3 V CMOS is in spec.

## 4. SPI timing
- **Max SCK 20 MHz (write mode)** (2.5 MHz read, irrelevant). **Mode 0 (CPOL=0,
  CPHA=0), MSB‑first.** Practical over jumper leads: **~2–4 MHz** (a proven build ran
  ~2.65 Mbit/s; clock isn't the bottleneck — refresh is seconds‑scale).

## 5. Drive / refresh model — and the power‑safety rule
- Full refresh ≈3 s, partial ≈0.3 s. Reset pulse: high 30 ms → low 3 ms → high 30 ms.
- **BUSY is active‑HIGH**: poll until it goes low after every command that drives the
  panel, then a short settle delay.
- **⚠ POWER SAFETY (long‑term, load‑bearing):** *never leave the panel powered without
  refreshing.* An idle panel left energised sits in a high‑voltage state that
  **permanently damages** it. The firmware MUST put the SSD1677 into **deep sleep
  (`0x10`)** when idle. Also: a **full refresh at least every 24 h** and a periodic full
  refresh between partials (unbounded partial refreshes degrade the image
  irreversibly). Recommended min refresh interval ~180 s.
- Temperature: the internal sensor selects the waveform LUT; the panel won't update if
  the sensed temperature has no matching LUT range (operating 0–55 °C).

## 6. Wiring to the NUCLEO‑H7A3ZI‑Q — the long‑term‑sensible plan
**Bus choice: SPI1** (not sharing storage's SPI3). Rationale: the production schematic
(`main.ato`: "SPI1: MOSI + SCLK") already puts the display on **SPI1**, so using SPI1
on the dev board keeps the firmware's SPI→slice mapping identical dev↔production. A
separate bus also avoids the CS/baud‑rate juggling that bus‑sharing with the SD card
would require (both are mode 0, so sharing is *possible* — not chosen).

| Signal | MCU pin (candidate) | NUCLEO location | Kind | Caveat |
|--------|---------------------|-----------------|------|--------|
| SCK  | PA5 (SPI1_SCK, AF5) | D13 / CN7 | SPI AF | ✅ clean in factory default — LD1 green is on PB0 (SB65 OFF/SB54 ON); **leave SBs default**, no change needed (do NOT set SB65 ON — that moves the LED *onto* PA5). See `DEV-BOARD-WIRING-PLAN.md` §3. |
| MOSI/DIN | PA7 (SPI1_MOSI, AF5) | D11 / CN7 pin 14 | SPI AF | directly connected on the H7A3ZI‑Q |
| CS   | a free GPIO | black Zio | GPIO out | SpiDevice‑managed; active low |
| DC   | a free GPIO | black Zio | GPIO out | low=cmd / high=data |
| RST  | a free GPIO | black Zio | GPIO out | active low |
| BUSY | a free GPIO | black Zio | GPIO in | active HIGH |
| VCC  | 3V3 | CN7/CN8 | power | 3.3 V |
| GND  | GND | CN7/CN8 | power | — |

- **SPI clock:** start at ~4 MHz, mode 0, MSB‑first (well under the 20 MHz ceiling; raise
  only on a soldered connection).
- **CS/DC/RST/BUSY holes are now assigned** (see `DEV-BOARD-WIRING-PLAN.md` §3):
  CS=PD14 (D10), DC=PD15 (D9), RST=PA6 (D12, ex-MISO), BUSY=PB9 (D14) — all on CN7
  alongside SCK=PA5/D13 + MOSI=PA7/D11, one contiguous bundle. The H7A3 has **no
  Ethernet** (no PHY, open RMII bridges) so PA7/D11 is directly connected with no
  conflict; debug pins (PB3/PB4/PA13‑15) are untouched.
- **Declare all of it in `dap_hw_spec::devboard`** (a `DISPLAY_SPI1` profile) exactly
  like `SD_SPI3` — ADR 0007, drift‑gated.

## 7. Firmware integration notes
- The `dap/epd-ssd167x` driver (`Ssd1677<SPI, DC, RST, BUSY, DELAY>`, `new(spi, dc,
  rst, busy, delay)`) takes an **async** `embedded_hal_async::spi::SpiDevice` + DC/RST
  (`OutputPin`) + BUSY (`InputPin`) + `DelayNs`. So the dev display path is **async**
  (SPI1 in DMA/async mode + an async `SpiDevice`), unlike storage's blocking SPI3.
- **Resolution:** the `Display` port / `StubDisplay` hardcode 800×480 (production). The
  dev panel is **280×480** (native) — the adapter/port geometry must come from the
  profile, not a hardcoded 800×480.
- **4‑gray:** panel is 4‑gray; the driver currently does B/W. B/W works for a first
  bring‑up; 4‑gray is a follow‑up.
- **`epd-waveshare` is BANNED (ADR 0009)** — use the in‑repo `epd-ssd167x` driver. The
  `epd3in7` crate is a *reference* for the init/command sequence only.
- **Deep‑sleep when idle** must be wired into the display slice (§5 power safety).

## 8. Refresh performance + the driver gap (researched 2026-12-16)
"FPS" is the wrong model — the pigment migrates through fluid, so the **waveform
time dominates** and SPI transfer (~7 ms/frame at 20 MHz on the H7) is never the
bottleneck. The SSD1677 bypasses OTP on this HAT; the Waveshare 3.7″ reference
loads four 105-byte LUTs over command **`0x32`** (GC/DU/A2 families):

| Mode | LUT | Time | Colour |
|---|---|---|---|
| Full refresh | `lut_4Gray_GC` | **~3 s** (Waveshare spec) | 4-gray |
| Full / "fast" mono | `lut_1Gray_DU` | ~1.5–2 s | B/W |
| **Partial** | `lut_1Gray_A2` (8 frames) | **~0.3–0.6 s** | B/W, 8-px-X-aligned region |

- **Fast + partial are MONO-ONLY.** 4-gray is locked to the ~3 s full refresh.
  Dynamic UI (progress bar, scrolling list) must be 1-bit B/W; 4-gray is for
  static full-screen art.
- Sustained partial ≈ **2–3 Hz**; hard ceiling ~5 Hz small region before ghosting.
  **Never** animated/30-fps — physically impossible on electrophoretic e-paper.
- Partial window commands: `0x44/0x45` (RAM X/Y range) + `0x4E/0x4F` (counters);
  min region = 8-px-wide (1 byte) × 1 line.
- **Full refresh every ~5 partials** to clear ghosting (Waveshare: otherwise
  "cannot be repaired"), on top of the §5 deep-sleep + ≥24 h full-refresh rules.

**Driver verdict: EXTEND the in-repo `epd-ssd167x`** (not use-as-is, not fresh).
As-is it's **hardcoded to the production panel (800×480 mono)**, is mono/
full-screen/OTP-only, and its "partial" repaints the whole frame — so it neither
fits the dev panel nor satisfies the `dap_core::display` port, which is already
written for region-partial `Gray4` (`Display: DrawTarget<Gray4> + EinkRefresh{
full_refresh, partial_refresh(Rectangle)}`, with `RefreshDecider` enforcing the
ghosting budget and `DirtyTracker` yielding dirty rects). Extend work-list:
(1) windowed partial via `0x44/0x45/0x4E/0x4F` honouring `partial_refresh(Rectangle)`;
(2) A2/DU fast+partial LUTs via `0x32` (make `RefreshMode::Fast` real); (3) `Gray4`
dual-plane (`0x24`/`0x26`) or an interim Gray4→1bpp quantizer; (4) differential
prev-frame buffer in `0x26`; (5) geometry from the profile (280×480 vs 800×480);
(6) the `board-h7a3` adapter into the port. Items 1/2/6 are the minimum for usable
fast partial refresh. `epd-waveshare::epd3in7` (BANNED, ADR 0009) + GxEPD2's
`GxEPD2_370_TC1` are command-sequence/LUT references only.

**Update (2026-12-16):** that work-list is now implemented — the driver was renamed
`epd-ssd167x`, genericized over a `Panel` trait, given windowed partial + dual-plane
+ a `Gray4Adapter`, and its command bytes corrected to the datasheet (X-window pixel
units, deep-sleep `0x03`, partial `0xCF`, …). The full per-command datasheet↔Waveshare↔driver
correlation + the on-hardware validation checklist: see **`DISPLAY-SSD1677-DRIVER-CORRELATION.md`**.

## Sources
- Waveshare 3.7″ e‑Paper HAT product page + wiki manual + spec PDF + schematic PDF
  (`waveshare.com/3.7inch-e-paper-hat.htm`, `/wiki/3.7inch_e-Paper_HAT_Manual`,
  `files.waveshare.com/upload/7/71/3.7inch_e-Paper_Specification.pdf`,
  `/8/8e/3.7inch_e-Paper_Schematic.pdf`).
- SSD1677 datasheet (`files.waveshare.com/upload/2/2a/SSD1677_1.0.pdf`): §6.1 SPI/BS1,
  §7 BUSY, §9.1 operation flow, §11 power, §12.1 timing (20 MHz).
- Waveshare reference driver `waveshareteam/e-Paper .../EPD_3in7.c/.h` (WIDTH 280 /
  HEIGHT 480, `ReadBusy_HIGH`, reset timing, init sequence).
- Rust `epd-waveshare::epd3in7` (reference only; crate banned by ADR 0009).
- NUCLEO‑H7A3ZI‑Q UM2408: D11=PA7 (CN7 p14), D13=PA5 (SB65/SB54), SPI_A=SPI1.
- Production display: `hardware/elec/src/display.ato` (GDEM0397T81P, SPI1).
