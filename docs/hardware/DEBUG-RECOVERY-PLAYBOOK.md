# Firmware debug & recovery playbook

A deterministic decision tree for "the board won't connect / won't flash" — a checklist,
not a guessing session. Facts cite [`BOARD-H7A3-REFERENCE.md`](BOARD-H7A3-REFERENCE.md) /
[`STM32H7A3-SOURCES.md`](STM32H7A3-SOURCES.md). Work the layers **in order**; each eliminates
one. **Observe before concluding.**

## Symptom: `probe-rs`/flash fails with `JtagGetIdcodeError`

The ST-LINK can't read the target's SWD ID. Eliminate layers top-down:

### 1. Read the LEDs first (10 s, zero effort)
- **LD5 PWR green on?** no → power/jumper (JP2/JP4), not debug. Fix power first.
- **LD6 OVCR red on?** yes → **on-board over-current/short** (>500 mA, switch U2) → [§7](#7-over-current--latch-up).
  (**LD4 COM red = normal idle** — not this. Confirm the designator.)
- **MCU hot?** yes → short/latch-up → §7.

### 2. Confirm ST-LINK + power are fine (OpenOCD — more informative than probe-rs)
```sh
openocd -f interface/stlink.cfg -c "transport select swd" -f target/stm32h7x.cfg -c init -c targets -c shutdown
```
Prints `STLINK V3Jxxx` + `Target voltage: 3.3xx` → ST-LINK healthy, target powered. **Target
voltage is sensed on a *separate* pin from SWD** — reading 3.3 V but failing SWD means the
**SWD signal path** is the problem, not power. [sources: UM2408 §7.8]

### 3. Eliminate the cheap externals
- **USB hub/dock** → ST-LINK **direct to PC** (hubs mangle ST-LINK traffic).
- **Cable** → a known *data* cable (charge-only / multi-head splitters carry no data).
- **Reset button** → press firmly, confirm it pops back up.
- **Shorting the Morpho pins** → board on an insulator, not metal/breadboard.

### 4. connect-under-reset — and what it proves
```sh
probe-rs info --connect-under-reset
# OpenOCD: reset_config srst_only srst_nogate connect_assert_srst
```
Also hold the physical **RESET** down and retry (grounds NRST harder than the ST-LINK drive).
**Key fact [RM0455 §64.3.3]:** the **SWJ-DP lives in the always-on SmartRun domain** — a
debugger does **not** lose the SWD link in Sleep/Stop/Standby, and firmware idling in WFI
**cannot** brick the port. So if it **still fails while held in reset**, the cause is **not**
firmware/sleep/state — move to §5/§6.

### 5. Is the MCU core alive? (bootloader — independent of SWD)
Set **BOOT0 high** (CN11 pin 5↔7) + tap RESET, then:
- **UART (preferred — uses the ST-LINK VCP, no extra cable):** the VCP is wired to STM32
  **USART3 on `PD8`/`PD9`**, a documented bootloader mapping [AN2606 §64]. Send `0x7F` @
  **8-Even-1** to the VCP COM port → expect **`0x79` ACK** (`0x1F` NACK also = alive). Auto-bauds.
- **USB DFU:** data cable in CN13 (`PA11`/`PA12`, USB-FS, **no HSE needed**); scan `VID 0483 /
  PID DF11`.
- **Caveat before trusting a no-ACK:** during bootloader detection, **floating RX/MOSI/USB pins**
  (PA10, the SPI MOSIs, FDCAN RX, PA11/12) can make the ROM latch the *wrong* interface
  [AN2606 §4.4]. With peripherals disconnected, tie them or retry.
- **Any path answers** → core alive; fault is the **SWD path only** → §6.
- **All silent** (and BOOT0 confirmed high, pins not floating) → core likely not executing → §8.

### 6. SWD path hurt but core alive → external probe
The on-board path is ST-LINK → **level-shifters U1/U10 (SN74LVC2T45)** → 47 Ω → `PA13`/`PA14`,
hard-wired (no SB/jumper). Attach an **external ST-LINK/debugger to `CN5` (MIPI-10)** — bypasses
the on-board ST-LINK + U1/U10. Connects → on-board path was the casualty, board still usable.
Also fails → the MCU's `PA13`/`PA14` are damaged.

### 7. Over-current / latch-up
`LD6` red or a hot chip = parasitic VDD→GND path (latch-up) or short — often from applying pin
voltages without clean power sequencing. **Recovery = full discharge:** unplug **all** USB, wait
60 s+ (bulk caps bleed), tap reset while unpowered, re-power, recheck `LD6`. Clears → latch-up
gone; persists → permanent damage → replace.

### 8. The one non-damage firmware state that kills SWD: RDP Level 2
`RDP = 0xCC` (**Level 2**) **permanently & irreversibly disables SWD/JTAG — a "JTAG fuse"**
[RM0455 §4.5.2]. It is indistinguishable from a dead port and cannot be undone (even by ST).
We never program RDP, so this is only a theoretical cause — but it's the *only* firmware/
option-byte state that explains "powered, cool, normal current, bootloader-silent, SWD-dead"
without physical damage. If everything else is ruled out, it's RDP L2 **or** a dead core;
either way the board is unrecoverable for debug.

## Prevention (avoid bricking the next board)
- **ESD:** touch ground first; don't finger header pins. #1 "it just died" cause; hits debug
  pins (`PA13`/`PA14`) you never wired to.
- **Power sequencing:** power the board *before* connecting signals; never hot-plug signal
  wires into a live MCU (latch-up risk).
- **Voltage:** microSD/e-ink/encoder are **3.3 V-only**; **`PA4` (CS) is `TT_a` = NOT 5 V-tolerant**
  [DS13195] — keep 5 V off it and off the card. Meter the power hole first.
- **Debug pins:** `SPI_B` uses `PB3` (SWO) + `PB4` (NJTRST) — debug-adjacent; and ⚠️ confirm
  `SB49/SB50` actually route `PB3` to CN7 pin 15 (see reference).
- Work on an insulator; ST-LINK direct to PC; known data cables.

## Cost if dead
Replacement **NUCLEO-H7A3ZI-Q ~$30**; standalone **ST-LINK V2 clone ~$3** (for the CN5
cross-test). All firmware + MCP tooling is board-independent and ready.
