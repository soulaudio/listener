# Dev-board holistic wiring plan — NUCLEO-H7A3ZI-Q

The **one** authoritative pin allocation for every peripheral the Soul Audio
Listener dev build drives off the NUCLEO-H7A3ZI-Q (MB1363): microSD storage,
e-paper display, audio DAC, rotary encoder, and push-buttons — all on the
**black female Zio headers** (CN7/CN8/CN9/CN10, which grip 0.1″ jumper ends;
the Morpho CN11/CN12 are unpopulated by default and don't hold loose jumpers).

Every pin here is checked against the **H7A3-specific** UM2408 *Table 18* (not
the H745/H755 *Table 17* — they differ) and the STM32H7A3 datasheet AF tables,
then run through **three validation passes** (§7). Wire colours follow the
project convention: **3V3 = orange, 5V = red, GND = black**, signals coloured
per bus below — cite them when wiring.

Companion docs: storage = this plan's SD section + the `bench`/harness;
display pane = `DISPLAY-SSD1677-3IN7.md`; production truth = `dap/hw-spec/src/pinmap.rs`
and `hardware/elec/src/*.ato`.

---

## 1. The decision, in one table

| Peripheral | Bus / mode | STM32 pins | Zio header | Status |
|---|---|---|---|---|
| **microSD** | SPI3 (blocking) | PC9/PC10/PC11/PC12 | **CN8** | ✅ wired + verified (8 MHz, reads `fLaC`) |
| **E-paper display** | SPI1 (async) + 4 GPIO | PA5/PA7 + PA6/PD14/PD15/PB9 | **CN7** | 📐 planned (next slice) |
| **Audio DAC** | SAI1_A (I²S master-TX) + 1 GPIO | PE4/PE5/PE6 (+PE3) | **CN9** | 📐 planned |
| **Rotary encoder** | TIM3 encoder mode + 1 GPIO | PC6/PC7 + PB15 | **CN10** | 📐 planned |
| **Push-buttons** | GPIO (active-low) | PB12, PE7 (+ onboard B1) | **CN10** | 📐 planned |

**Why it fits with room to spare:** the H7A3 in LQFP144 exposes ~110 GPIO and
has **two independent SAI blocks + six SPI instances**. Audio uses a *SAI*
block, which shares no silicon with SPI — so storage (SPI3) and display (SPI1)
never contend with audio, and the encoder/buttons are pure GPIO. We use 1 of 2
SAI, 2 of 6 SPI, 1 of ~12 timers. Total signal count ≈ **22 wires** against a
~110-pin budget. The only real constraint was *pin selection* (avoiding SMPS,
debug, LED, and dual-breakout traps), not electrical capacity.

**One peripheral per Zio connector** — a deliberate choice so each sub-harness
is a self-contained bundle you can plug/unplug and reason about independently:
CN8 = storage, CN7 = display, CN9 = audio, CN10 = controls.

---

## 2. microSD — SPI3 on CN8 (done)

Already wired and hardware-verified (41→229 KiB/s after the 8 MHz re-clock;
byte-exact `fLaC` read). Declared in `dap_hw_spec::devboard::SD_SPI3`, drift-gated
by ADR 0007. Repeated here so this doc is the single source of truth.

| Signal | STM32 | Zio (CN8) | AF / role | Wire |
|---|---|---|---|---|
| CS   | PC9  | D44 (pin 4)  | GPIO out (soft-CS) | white |
| SCK  | PC10 | D45 (pin 6)  | SPI3_SCK (AF6) | yellow |
| MISO | PC11 | D46 (pin 8)  | SPI3_MISO (AF6) | green |
| MOSI | PC12 | D47 (pin 10) | SPI3_MOSI (AF6) | blue |
| 3V3  | —    | CN8 pin 7    | power | orange |
| GND  | —    | CN8 pin 11/13| ground | black |

> Note: PC9's silkscreen name is `SDMMC_D1/SAI2_EXTCLK`; we use it as a plain
> GPIO chip-select, so the alternate functions are irrelevant. SCK/MISO/MOSI are
> the real SPI3 AF6 pins.

---

## 3. E-paper display — SPI1 on CN7 (SSD1677, write-only 4-wire)

**Bus = SPI1**, matching the production schematic (`display.ato`: SPI1) so the
firmware SPI→slice mapping is identical dev↔production. Write-only panel (no
MISO), so SPI1_MISO (PA6) is repurposed as a control GPIO. All six signals live
on CN7 D9–D15 — one contiguous bundle. Panel is 3.3 V (onboard level shifter),
mode 0, ~4 MHz; see `DISPLAY-SSD1677-3IN7.md` for the panel/power-safety detail.

| Signal | STM32 | Zio (CN7) | AF / role | Wire |
|---|---|---|---|---|
| SCK      | PA5  | D13 (pin 10) | SPI1_SCK (AF5) | yellow |
| MOSI/DIN | PA7  | D11 (pin 14) | SPI1_MOSI (AF5) | blue |
| CS       | PD14 | D10 (pin 16) | GPIO out (native SPI1_CS pin) | white |
| DC       | PD15 | D9  (pin 18) | GPIO out (low=cmd/high=data) | green |
| RST      | PA6  | D12 (pin 12) | GPIO out (ex-MISO, unused) | brown |
| BUSY     | PB9  | D14 (pin 4)  | GPIO **in** (active-HIGH) | grey |
| VCC      | —    | CN8 pin 7 (3V3) | power | orange |
| GND      | —    | CN7 pin 8 | ground | black |

### ⚠ Waveshare cable colours ≠ project convention (physical, confirmed)
The HAT ships with a **fixed 8-wire cable whose colours INVERT our convention** —
go by the HAT silk **label**, and when wiring by colour use *this* map, not the
3V3=orange/GND=black convention:

| Cable colour | HAT label | → NUCLEO (Dxx / CN pin) |
|---|---|---|
| **grey**   | VCC  | 3V3 (CN8 pin 7) |
| **brown**  | GND  | GND (CN7 pin 8) |
| **blue**   | DIN  | D11 (CN7 pin 14) |
| **yellow** | CLK  | D13 (CN7 pin 10) |
| **orange** | CS   | D10 (CN7 pin 16) |
| **green**  | DC   | D9  (CN7 pin 18) |
| **white**  | RST  | D12 (CN7 pin 12) |
| **purple** | BUSY | D14 (CN7 pin 4) |

**Trap:** on this cable **grey = VCC** (power) and **orange = CS** (a signal) —
the opposite of the project convention where orange=3V3. Power is GREY, ground is
BROWN. Connect brown(GND) first, grey(VCC) last → **3V3, not 5V**; keep clear of
D8 (PG9/SMPS_EN, one pin past green/D9).

### ⚠ PA5/D13 solder-bridge — corrected
Earlier notes said "needs SB65 ON / SB54 OFF." **That is backwards.** Per UM2408
§7.6: the green user LED **LD1 sits on PB0 in the shipped default (SB65 OFF,
SB54 ON)**, leaving **PA5/D13 a clean SPI1_SCK with no LED load**. Setting SB65
ON would *move the LED onto PA5* — which we do **not** want. **Leave all solder
bridges at their factory default; no SB change is required** to use PA5 as
SPI1_SCK. (Still worth a one-time continuity check at wiring time.)

---

## 4. Audio DAC — SAI1_A on CN9 (I²S)

**Bus = SAI1_A** (not legacy I²S-over-SPI). Rationale: SAI is a dedicated
peripheral block, so using it for audio leaves **all six SPI instances free** for
storage + display with zero instance contention — and it matches the production
choice (SAI1, `pinmap.rs`). SAI1_A breaks out cleanly to a consecutive CN9 block.

Driving the DAC as an I²S **slave** needs the SAI as **master-transmitter = 3
pins** (SCK→BCLK, FS→LRCLK, SD→DIN). **MCLK is not needed** by either candidate
DAC, so PE2 (SAI_A_MCLK / D56) is left unconnected. BCLK at 48 kHz/16-bit/stereo
= 1.536 MHz.

| Signal | STM32 | Zio (CN9) | AF / role | Wire |
|---|---|---|---|---|
| BCLK ← SCK  | PE5 | D58 (pin 18) | SAI1_SCK_A (AF6) | yellow |
| LRCLK ← FS  | PE4 | D57 (pin 16) | SAI1_FS_A (AF6) | green |
| DIN ← SD    | PE6 | D59 (pin 20) | SAI1_SD_A (AF6) | blue |
| AMP_EN/XSMT | PE3 | D60 (pin 22) | GPIO out (mute, optional) | white |
| VIN/3V3     | —   | CN9 pin … (3V3) or CN8 3V3 | power | orange (3V3) / red (5V, see below) |
| GND         | —   | CN9 pin 23 | ground | black |
| MCLK        | PE2 | D56 (pin 14) | **not connected** | — |

### Which DAC
- **PCM5102A (stereo, line/3.5 mm) — the real output path.** 3-wire I²S (SCK
  tied low → internal PLL synthesizes the clock; FMT/FLT tied low on the
  breakout). Runs happily from **3V3 (orange)**. Line-level; per TI's spec it
  drives ≥1 kΩ, *not* headphones directly — fine for a line-out DAP stage.
  Optional soft-mute pin **XSMT → PE3** lets firmware mute across track changes
  (kills pops).
- **MAX98357A (mono Class-D speaker amp) — first bring-up smoke test.** Same
  3-wire I²S from the MCU. Drives a speaker directly so you literally *hear* the
  tone with zero extra circuitry. For audible volume feed its **VIN from the
  Nucleo 5V (red)**; GAIN is resistor-set on the board, and its SD/shutdown pin
  maps to the same optional **PE3** GPIO.

Both share the identical 3-pin SAI1_A signal set, so firmware ports between them
with no pin changes — bring up on the MAX98357A, then swap in the PCM5102A.

> **Power caveat:** the Nucleo 5V rail (USB VBUS) is current-limited (~500 mA,
> shared). A MAX98357A at full 3.2 W would brown it out — keep bring-up volume
> modest. The PCM5102A line-out draws tens of mW from 3V3 and is a non-issue.
> Production audio runs off the board PMIC, not the Nucleo.

---

## 5. Controls — encoder + buttons on CN10 (GPIO)

All control inputs cluster on CN10. Active-low with the MCU's **internal
pull-ups** (no external resistors required); the encoder optionally gets Bourns'
suggested 10 kΩ + 0.01 µF RC per line for extra bounce immunity.

### Rotary encoder (Bourns PEC11R / EC11, 3 terminals + switch)
**Decode A/B in hardware via TIM3 encoder mode** — the counter tracks quadrature
with zero CPU load and never misses a step. A/B must be the **CH1/CH2 of one
timer**; PC6/PC7 are the only clean TIM3_CH1/CH2 pair broken out to a Zio header
(their I²S_2/3 silkscreen functions are unused here).

| Signal | STM32 | Zio (CN10) | AF / role | Wire |
|---|---|---|---|---|
| ENC_A | PC6  | D16 (pin 1)  | TIM3_CH1 (AF2) | blue |
| ENC_B | PC7  | D21 (pin 11) | TIM3_CH2 (AF2) | green |
| ENC_SW| PB15 | D17 (pin 3)  | GPIO in, pull-up | white |
| COM / switch leg | — | CN10 GND | ground | black |

The push-switch (ENC_SW = the "scroll button" click) is a plain GPIO with
firmware debounce (10–50 ms); the timer's encoder mode covers only A/B.

### Push-buttons (momentary, active-low)
| Signal | STM32 | Zio (CN10) | AF / role | Wire |
|---|---|---|---|---|
| BTN1 | PB12 | D19 (pin 7)  | GPIO in, pull-up | grey |
| BTN2 | PE7  | D41 (pin 20) | GPIO in, pull-up | grey |
| onboard **B1** USER | PC13 | (on-board, no wiring) | GPIO in | — |

One leg to the GPIO, the other to a CN10 GND pin; pressed = low. The onboard B1
is a free third input for bring-up. Scale button count up later from the many
free CN9/CN10 I/O pins (§6) with no re-plan.

---

## 6. Physical wiring view + free-pin reserve

**Bundle per connector** (count by the silkscreen `Dxx` label):

```
CN8  (storage) : D44 D45 D46 D47  + 3V3 + GND
CN7  (display) : D9  D10 D11 D12 D13 D14  + 3V3(pin7) + GND(pin8)
CN9  (audio)   : D57 D58 D59 D60  + 3V3 + GND(pin23)     [D56 MCLK unused]
CN10 (controls): D16 D17 D19 D21 D41  + GND
```

**Still free after this plan** (clean I/O on the black headers, for future
buttons / a second display / I²C sensors): CN9 — PD3/PD4/PD5/PD6/PD7 (D51–D55),
PD0/PD1 (D66/D67), PF14/PF15 (D68/D69), PE9 (D71), PD10 (D64), PF7/PF8/PF9/PE3
(SAI_B, D60–D63 minus PE3). CN10 — PB13 (D18), PA4 (D24), PE10/PE12/PE15
(D37/D39/D40), PB10/PB11 (D35/D36), and more. Comfortable headroom.

---

## 7. Validation — three passes

Every allocated pin was checked against primary sources three times, each pass a
different failure mode.

### Pass 1 — existence + correct peripheral AF
Each pin resolves on the **H7A3** (UM2408 Table 18, *not* the H745 Table 17) to
a Zio header, with the right alternate function:
- SPI3: PC10=SCK, PC11=MISO, PC12=MOSI (AF6); PC9=GPIO CS. ✅
- SPI1: PA5=SCK, PA7=MOSI (AF5); PA6/PD14/PD15/PB9=GPIO. ✅
- SAI1_A: PE4=FS, PE5=SCK, PE6=SD (AF6). ✅ (STM32H7A3 DS13195 AF table.)
- Encoder: PC6=TIM3_CH1, PC7=TIM3_CH2 (AF2) — a valid CH1/CH2 encoder pair. ✅
- All remaining control/display-control pins are GPIO-capable. ✅

### Pass 2 — no conflict + reachable + no hidden fixed-function
- **No STM32 pin used twice.** The dual-breakout traps were checked: PE6 is
  broken out at both D59 and D38 — used **once** (D59); PE2 at D56/D31 — unused;
  PB5 at D22/D70 and PB2 at D27/D72 — unused; we never pick a pin's second hole.
- **Every pin is on CN7/CN8/CN9/CN10** (female Zio that grips jumpers) — none are
  Morpho-only. ✅
- **No collision with onboard fixed functions:** LEDs avoided (green LD1=PB0,
  yellow LD2=PE1, red LD3=PB14/D65), B1 button (PC13) only used as the free
  onboard input, ST-LINK VCP (PD8/PD9) untouched. ✅

### Pass 3 — safety + solder-bridges + production parity
- **No SMPS control pin** — PG8 (D50), PG9 (D8), PG10 (D49), PG12 (D7) are the
  external-SMPS signals (UM2408 footnotes 2/3/12/14); none are used. ✅
- **No debug pin** — PA13/PA14 (SWD) and PB3=D23=SWO (footnote 11) are untouched.
  (Load-bearing: the first dev board died at the SWD interface; we don't go near
  it.) ✅
- **No Ethernet conflict** — the H7A3ZI-Q has **no PHY and open RMII bridges**
  (UM2408 §7.12: "NUCLEO-H7A3ZI-Q does not support the Ethernet function"), so
  PA7/PB13/PC4/PC5 are free. D11=PA7 is directly connected on this board. ✅
- **Solder bridges: none to change.** PA5/D13 is a clean SPI1_SCK in the factory
  default (LD1 on PB0); every other pin is default-connected. ✅
- **Production parity:** bus roles match `pinmap.rs` — SPI1=display, SAI1=audio,
  GPIO=encoder/buttons. Storage is SPI3 on the dev board (the verified bus);
  production storage may differ, but the `Storage` port is bus-agnostic. ✅

---

## 8. Firmware follow-ups (not done here)
This doc is the hardware plan; the firmware lands per-slice during each bring-up:
- Declare `DISPLAY_SPI1`, `AUDIO_SAI1`, and `CONTROLS` DevPin profiles in
  `dap_hw_spec::devboard` **as each slice is wired** (ADR 0007 drift-gates a
  profile against the pins the board actually uses — adding a profile before the
  slice uses it would trip the gate). SD already has `SD_SPI3`.
- Display slice: async SPI1 adapter, 280×480 geometry from the profile,
  deep-sleep power-safety — warrants its own brainstorm→spec→plan.
- Audio slice: SAI1 master-TX in I²S mode, 44.1/48 kHz, optional XSMT mute GPIO.
- Controls slice: TIM3 encoder mode + debounced GPIO buttons.

---

## 9. Sources
- **UM2408 Rev 6** (NUCLEO-H7A3ZI-Q user manual): Table 18 (H7A3 pin assignments
  + footnotes 1–15), §7.6 LEDs (LD1/PB0/PA5 SB65/SB54), §7.12 Ethernet ("no
  Ethernet on H7A3", line 1209/1472), §7.16 Zio connectors, Table 14 RMII map,
  Table 16 solder bridges.
- **STM32H7A3xI/G datasheet DS13195 Rev 8**: SAI1/SAI2 block diagram (SD/SCK/
  FS/MCLK as AF), SPI1–SPI6 + I²S multiplexing, TIM2/TIM3/TIM5 encoder-mode
  support, GPIO AF tables, LQFP144 GPIO count.
- **DAC**: Adafruit MAX98357A learn page ("No MCLK required", 3-wire, mono
  speaker amp); TI PCM5102A datasheet (3-wire, internal PLL, line-level ≥1 kΩ);
  Adafruit PCM510x product/learn pages.
- **Encoder**: Bourns PEC11R datasheet (3 terminals + SPST switch, 2-bit
  quadrature, suggested 10 kΩ + 0.01 µF filter, 2 ms bounce).
- **In-repo**: `dap/hw-spec/src/pinmap.rs` (production SPI1/SAI1/GPIO roles),
  `DISPLAY-SSD1677-3IN7.md`, `dap_hw_spec::devboard::SD_SPI3`.
