# Dev-board holistic wiring plan — NUCLEO-H7A3ZI-Q

The **one** authoritative pin allocation for every peripheral the Soul Audio
Listener dev build drives off the NUCLEO-H7A3ZI-Q (MB1363): microSD storage,
e-paper display, audio DAC, rotary encoder, and push-buttons — all on the
**black female Zio headers** (CN7/CN8/CN9/CN10, which grip 0.1″ jumper ends;
the Morpho CN11/CN12 are unpopulated by default and don't hold loose jumpers).

Every pin here is checked against the **H7A3-specific** UM2408 *Table 18* (not
the H745/H755 *Table 17* — they differ) and the STM32H7A3 datasheet AF tables,
then run through **three validation passes** (§7).

## Wire-colour scheme (anchored on the e-paper cable)

The rig uses **one** colour language, taken from the Waveshare e-Paper HAT's
**fixed 8-wire cable** — so the display needs no colour adapter and every other
peripheral's jumpers match the same logic. Cite these when wiring:

| Colour | Role | (e-ink cable anchor) |
|---|---|---|
| **grey** | 3V3 / VCC — power | VCC |
| **red** | **5V** — only where a part needs it; the one non-cable colour, kept distinct from grey so 3V3↔5V can't be confused | — |
| **brown** | GND | GND |
| **yellow** | clock — SPI SCK, I²S BCLK, encoder A | CLK |
| **blue** | data, MCU→device — SPI MOSI, I²S SD/DIN | DIN |
| **orange** | chip-select — SPI CS/NSS | CS |
| **green** | 2nd data/control line — SPI MISO, display DC, I²S LRCLK, encoder B | DC |
| **white** | reset / enable — display RST, DAC AMP_EN/mute | RST |
| **purple** | interrupt / input — display BUSY, encoder SW, push-buttons | BUSY |

> **The one safety rule the colours encode:** power is **grey** (3V3) or **red**
> (5V) — never confuse the two. GND is **brown**. (If you're used to the old
> 3V3=orange/GND=black convention: it's gone — orange now means **CS**, black is
> unused.)

## Power distribution (breadboard rail)

Both the microSD (CN8) and the display (CN7) run from **3.3 V**, and CN8 exposes
only **one** 3V3 hole (pin 7). Rather than fight over it, fan power out through a
breadboard power rail:

- **CN8 pin 7 (3V3, grey) → breadboard `+` rail**
- **CN8 pin 11 or 13 (GND, brown) → breadboard `−` rail** (CN8 has two GND holes)
- Every peripheral taps the rails: **VCC → `+`, GND → `−`**. Only **power/GND** ride
  the rail — every SPI/I²S/control signal stays **point-to-point** to its own
  CN7/CN8/CN9/CN10 hole.

Electrically it's one 3V3 net + one GND net, identical to plugging into the board
directly; it just removes the single-3V3-hole limit so SD + display (+ later audio)
share the same feed.

**Verify before plugging any device onto the rail** (the "don't fry it" pass):
1. Meter **~3.3 V** between the rails, correct polarity (`+` = the pin-7 wire). A
   reversed rail or a VCC↔GND cross back-powers every part on it.
2. The grey feed is **pin 7 (3V3)**, never **pin 9 (5V)** — both the SD breakout and
   the e-ink logic are 3.3 V parts.
3. If the breadboard splits its power rail mid-strip, bridge the halves (or keep both
   devices on one half); buzz the rail end-to-end.
4. GND via CN8 keeps a **common ground** with the MCU — required.

Companion docs: storage = this plan's SD section + the `bench`/harness;
display pane = `DISPLAY-SSD1677-3IN7.md`; production truth = `dap/hw-spec/src/pinmap.rs`
and `hardware/elec/src/*.ato`.

---

## 1. The decision, in one table

| Peripheral | Bus / mode | STM32 pins | Zio header | Status |
|---|---|---|---|---|
| **microSD** | SPI3 (blocking) | PC9/PC10/PC11/PC12 | **CN8** | ✅ wired + verified (8 MHz, reads `fLaC`) |
| **E-paper display** | SPI1 (async) + 4 GPIO | PA5/PA7 + PA6/PD14/PD15/PB9 | **CN7** | ✅ wired + verified (renders the UI; 180° rotation knob) |
| **Audio DAC** | SAI1_A (I²S master-TX) + 1 GPIO | PE4/PE5/PE6 (+PE3) | **CN9** | 📐 planned |
| **Rotary encoder** | TIM3 encoder mode + 1 GPIO | PC6/PC7 + PB15 | **CN10** | 📐 planned (**next slice**) |
| **Push-buttons** | GPIO (active-low; **B1 active-HIGH**) | PB12, PE7 (+ onboard B1) | **CN10** | 📐 planned (**next slice**) |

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
| CS   | PC9  | D44 (pin 4)  | GPIO out (soft-CS) | orange |
| SCK  | PC10 | D45 (pin 6)  | SPI3_SCK (AF6) | yellow |
| MISO | PC11 | D46 (pin 8)  | SPI3_MISO (AF6) | green |
| MOSI | PC12 | D47 (pin 10) | SPI3_MOSI (AF6) | blue |
| 3V3  | —    | `+` rail (from CN8 pin 7) | power | grey |
| GND  | —    | `−` rail (from CN8 pin 11/13) | ground | brown |

> Note: PC9's silkscreen name is `SDMMC_D1/SAI2_EXTCLK`; we use it as a plain
> GPIO chip-select, so the alternate functions are irrelevant. SCK/MISO/MOSI are
> the real SPI3 AF6 pins.

### Pmod MicroSD breakout — physical pin order (silk only labels VCC + GND)

The Digilent **Pmod MicroSD** silk-labels only **VCC** and **GND**; the four signal
pins are fixed by the Pmod SPI (Type 2A) standard, not printed. Use VCC/GND as the
landmark — **VCC is the corner pin, GND sits right next to it** — and count the
signals in from there. J1 **top row**, in physical order:

| J1 pin | Signal | Wire | → NUCLEO (CN8) |
|---|---|---|---|
| 1 | ~CS  | orange | PC9 · pin 4 |
| 2 | MOSI | blue   | PC12 · pin 10 |
| 3 | MISO | green  | PC11 · pin 8 |
| 4 | SCK  | yellow | PC10 · pin 6 |
| 5 | GND  | brown  | `−` rail |
| 6 | VCC  | grey\* | `+` rail |

From the labelled **VCC** end inward the colours read: **VCC → GND → yellow(SCK) →
green(MISO) → blue(MOSI) → orange(CS)**. The two easiest to transpose — and the ones
that stop the card answering — are **SCK(yellow)** and **MOSI(blue)**: confirm yellow
is on J1-4 (next-but-one from GND) and blue is on J1-2.

\* the current dev rig uses a **white** wire for VCC; grey is the scheme colour —
either is fine as long as it lands on VCC, never a signal pin.

Bottom row (J2) is the 4-bit SD-data mode: pin 7 DAT1, pin 8 DAT2, **pin 9 CD
(card-detect)**, pin 10 NC, pin 11 GND, pin 12 VCC. Wiring **CD (pin 9)** to a spare
GPIO enables interrupt-driven card insert/remove events; it is unused for SPI storage.

Source: [Digilent Pmod MicroSD reference manual](https://digilent.com/reference/pmod/pmodmicrosd/reference-manual).

---

## 3. E-paper display — SPI1 on CN7 (SSD1677, write-only 4-wire)

**Bus = SPI1**, matching the production schematic (`display.ato`: SPI1) so the
firmware SPI→slice mapping is identical dev↔production. Write-only panel (no
MISO), so SPI1_MISO (PA6) is repurposed as a control GPIO. All six signals live
on CN7 D9–D15 — one contiguous bundle. Panel is 3.3 V (onboard level shifter),
mode 0, ~4 MHz; see `DISPLAY-SSD1677-3IN7.md` for the panel/power-safety detail.

The display's **fixed cable is the colour anchor** for the whole rig (§ Wire-colour
scheme), so its Wire column below is the actual cable — no adapter needed:

| Signal | STM32 | Zio (CN7) | AF / role | Wire |
|---|---|---|---|---|
| SCK/CLK  | PA5  | D13 (pin 10) | SPI1_SCK (AF5) | yellow |
| MOSI/DIN | PA7  | D11 (pin 14) | SPI1_MOSI (AF5) | blue |
| CS       | PD14 | D10 (pin 16) | GPIO out (native SPI1_CS pin) | orange |
| DC       | PD15 | D9  (pin 18) | GPIO out (low=cmd/high=data) | green |
| RST      | PA6  | D12 (pin 12) | GPIO out (ex-MISO, unused) | white |
| BUSY     | PB9  | D14 (pin 4)  | GPIO **in** (active-HIGH) | purple |
| VCC      | —    | `+` rail (from CN8 pin 7, shared w/ SD) | power | grey |
| GND      | —    | `−` rail (from CN8 pin 11/13) | ground | brown |

### Waveshare cable → NUCLEO (the physical mapping)
The HAT ships a fixed 8-wire cable; identify each wire by the HAT silk **label**
and plug it into the NUCLEO hole below (the colours already match the rig scheme):

| Cable colour | HAT label | → NUCLEO (Dxx / CN pin) |
|---|---|---|
| **grey**   | VCC  | `+` rail (3V3, from CN8 pin 7) |
| **brown**  | GND  | `−` rail (GND, from CN8 pin 11/13) |
| **blue**   | DIN  | D11 (CN7 pin 14) |
| **yellow** | CLK  | D13 (CN7 pin 10) |
| **orange** | CS   | D10 (CN7 pin 16) |
| **green**  | DC   | D9  (CN7 pin 18) |
| **white**  | RST  | D12 (CN7 pin 12) |
| **purple** | BUSY | D14 (CN7 pin 4) |

> **Power watch:** grey/brown go to the breadboard rails (§ Power distribution) —
> **grey = 3V3 (fed from CN8 pin 7), NOT 5V (pin 9)**; connect GND before VCC. The 6
> signal wires go straight to their CN7 holes; keep clear of **D8** (PG9/SMPS_EN,
> one pin past green/D9).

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
| VIN/3V3     | —   | CN9 3V3 or CN8 3V3 | power | grey (3V3) / red (5V, see below) |
| GND         | —   | CN9 pin 23 | ground | brown |
| MCLK        | PE2 | D56 (pin 14) | **not connected** | — |

### Which DAC
- **PCM5102A (stereo, line/3.5 mm) — the real output path.** 3-wire I²S (SCK
  tied low → internal PLL synthesizes the clock; FMT/FLT tied low on the
  breakout). Runs happily from **3V3 (grey)**. Line-level; per TI's spec it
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
| ENC_A | PC6  | D16 (pin 1)  | TIM3_CH1 (AF2) | yellow |
| ENC_B | PC7  | D21 (pin 11) | TIM3_CH2 (AF2) | green |
| ENC_SW| PB15 | D17 (pin 3)  | GPIO in, pull-up | purple |
| COM / switch leg | — | CN10 GND | ground | brown |

The push-switch (ENC_SW = the "scroll button" click) is a plain GPIO with
firmware debounce (10–50 ms); the timer's encoder mode covers only A/B.

#### Using an HW-040 / KY-040 module (the dev encoder on hand)
The breakout actually being wired is an **HW-040** (a KY-040-family module: an EC11
on a PCB with a 5-pin header **GND · + · SW · DT · CLK**, 20 detents/rev). It drops
straight onto the encoder pins above:

| HW-040 pin | Wire | → NUCLEO (CN10) | MCU config |
|---|---|---|---|
| CLK | yellow | **PC6** · D16 (TIM3_CH1) | input, pull-up |
| DT  | green  | **PC7** · D21 (TIM3_CH2) | input, pull-up |
| SW  | purple | **PB15** · D17 | input, pull-up (active-low) |
| +   | grey   | **3V3 rail** (CN8 pin 7) — **NOT 5V** | — |
| GND | brown  | **GND rail** (CN8 pin 11/13) | — |

Module-specific notes (why this differs from the bare-EC11 row above):
- **Power it from 3V3, never 5V.** The module is silk-labelled 5V, but it's a passive
  encoder + resistors — at **3V3 its CLK/DT/SW swing 0–3V3, directly safe for the
  STM32's 3.3 V pins** (no level shifter). Feeding 5V would push 5V onto PC6/PC7/PB15
  through the pull-ups. (The "needs level shifting at 3.3 V" caveat in the module FAQ
  is about driving a *5 V* MCU — the reverse of our case.)
- **Pull-ups:** most HW-040 boards carry onboard **10 kΩ pull-ups on CLK/DT** (two SMD
  resistors by those pins — clones vary) and usually **none on SW**. Enabling the MCU's
  **internal pull-ups on all three** is correct either way (a parallel onboard pull-up
  just lowers the effective resistance — harmless), so firmware uses `Pull::Up` on
  PC6/PC7/PB15 regardless. Idle high; a turn/press pulls the line low (active-low — note
  this is the *opposite* of B1).
- **Bounce + detents:** HW-040 contacts bounce, and its detent rests on a full
  quadrature cycle (the well-known "advances every other click" trait), so firmware
  enables the **TIM3 input filter** and scales the raw count → detents; both tuned once
  on hardware.

### Push-buttons (momentary, active-low)
| Signal | STM32 | Zio (CN10) | AF / role | Wire |
|---|---|---|---|---|
| BTN1 | PB12 | D19 (pin 7)  | GPIO in, pull-up, **active-low** | purple |
| BTN2 | PE7  | D41 (pin 20) | GPIO in, pull-up, **active-low** | purple |
| onboard **B1** USER | PC13 | (on-board, no wiring) | GPIO in, **pull-down, active-HIGH** | — |

Buttons are inputs → **purple** (label each, since several share the colour).
The **wired** buttons + the encoder switch are **active-low**: one leg to the GPIO,
the other to a CN10 GND pin, internal **pull-up**, **pressed = low**.

> **⚠ B1 is the odd one out — active-HIGH.** The on-board B1 USER button is tied to
> PC13 for the STM32 tamper/wake default (SB82 ON / SB81 OFF), so it reads
> **pressed = HIGH** and needs **INPUT + pull-down** (rising-edge) — the *opposite*
> polarity from every wired button above. Firmware must read B1 **inverted**.
> Because it's on-board (zero wiring) it's the ideal first input for a controls
> bring-up. Verified against UM2408 / the NUCLEO-144 user manual (the USER button is
> input, pull-down, active-high).

The onboard B1 is a free third input for bring-up. Scale button count up later from
the many free CN9/CN10 I/O pins (§6) with no re-plan.

---

## 6. Physical wiring view + free-pin reserve

**Bundle per connector** (count by the silkscreen `Dxx` label):

```
Power rail : CN8 pin 7 (3V3) -> breadboard '+' ; CN8 pin 11/13 (GND) -> breadboard '-'
CN8  (storage) : D44 D45 D46 D47          [3V3/GND off the rail]
CN7  (display) : D9 D10 D11 D12 D13 D14   [VCC/GND off the rail]
CN9  (audio)   : D57 D58 D59 D60          [3V3 off the rail; GND CN9 pin23 or rail; D56 MCLK unused]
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
- **Controls slice** (encoder + buttons → the App's input), the next bring-up:
  - **Port contract:** the App consumes `dap_core::ports::Controls::poll() -> Option<InputEvent>`, where `InputEvent = Rotate(i8) | Press | LongPress`. The *board* owns debounce, detent coalescing, and the long-press threshold, and hands the App already-cooked events (alloc-free, same shape as `Storage`/`Display`).
  - **Adapter:** add a `BoardControls` in the board crate (mirror `BoardDisplay`) that `impl Controls + HealthCheck`, and pass it as the `Controls` argument to `App::new` in `main.rs` in place of `StubControls`.
  - **Pin profile (drift gate):** declare a `CONTROLS` DevPin profile in `dap_hw_spec::devboard` listing every pin the slice names — **PC6, PC7, PB15** (encoder) plus **PC13** (B1) and/or **PB12 / PE7** (wired buttons). ADR 0007's gate (`dap-arch-tests::hardware_slices::the_devboard_pins_the_board_uses_are_declared_in_the_profile`) text-scans `main.rs` pin tokens against `devboard.rs`, so every `p.PCx`/`p.PBx`/`p.PEx` the board touches must appear in that profile text.
  - **Decode:** encoder A/B via **TIM3 hardware encoder mode** (`embassy_stm32::timer::qei::Qei` — verify it's exposed for TIM3 on the pinned embassy-stm32 0.6); `poll` reads the counter delta and coalesces it into `Rotate(n)`. The switches are polled `Input` reads + a software debounce (10–50 ms) + a long-press timer. **Polarity differs per the §5 note:** ENC_SW / BTN1 / BTN2 = pull-up, active-low; **B1 / PC13 = pull-down, active-HIGH** (read inverted). The embassy `exti` feature is currently **off** in `board-h7a3/Cargo.toml` — either poll inside `poll`, or add `exti` for edge IRQs.
  - **Gesture map (today's provisional `App::map_input`):** list/grid screens → Rotate = move selection, Press = advance (wraps), LongPress = toggle the header toolbar; Now Playing → Rotate = volume, Press = play/pause, LongPress = next track. **Not yet wired: drill-into-item and go-back** — the `dap_core::nav::Nav` machine (drill_in/back/history) exists but is unused, and embedding it in `App` by value once HardFaulted; wiring it is a follow-up once the input path is proven.
  - **Phasing:** bring up **B1 alone first** (zero wiring — proves the whole `Controls` → `map_input` → immediate-partial-refresh path on the panel and de-risks debounce / long-press / `HealthCheck` / the pin gate), then wire the **encoder** for real rotational scroll, then wire **drill-in / back / tab-switch** so every screen is reachable.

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
