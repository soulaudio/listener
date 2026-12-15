# NUCLEO-H7A3ZI-Q — authoritative board reference

Deterministic, cited facts for the dev board — **looked up, never re-derived.** Every
fact links to a document+table in [`STM32H7A3-SOURCES.md`](STM32H7A3-SOURCES.md), which
holds the exact ST revision/page. Cross-doc discrepancies are marked ⚠️ and must not be
treated as settled. Compiled from a 4-source pass: **UM2408 Rev 6, DS13195, AN2606 Rev 71,
RM0455 Rev 13, AN5342 Rev 9, AN3155, MB1363 schematic.**

- **MCU:** `STM32H7A3ZITxQ` — Cortex-M7 @ 280 MHz, LQFP144. **probe-rs chip id / bootloader
  PID** = `STM32H7A3ZITxQ` / `0x480` (⚠️ `0x450` would be an H743, *not* this part).
- Keep the chip id in lockstep: `Embed.toml`, `dap/board-h7a3/.cargo/config.toml`,
  `embedded-debugger.toml`, `target_is_h7a3` arch test.

## Memory map [RM0455 §2.3 Fig 1 / Table 6]

| Region | Base | Size | ECC? [RM0455 §3.2 + AN5342 §2.2] |
|---|---|---|---|
| ITCM-RAM | `0x0000_0000` | 64 KB | ✅ 64-bit ECC |
| Flash | `0x0800_0000` | 2 MB (2×1 MB banks; bank2 @`0x0810_0000`) | ✅ 9-bit/128-bit word |
| DTCM-RAM | `0x2000_0000` | 128 KB (2×64 KB) | ✅ 32-bit ECC |
| **AXI-SRAM** | `0x2400_0000` | 1 MB (SRAM1 256 KB; SRAM2 384 KB @`0x2404_0000`; SRAM3 384 KB @`0x240A_0000`) | **❌ NOT ECC** |
| AHB-SRAM | `0x3000_0000` | 128 KB (SRAM1/2 64 KB each) | ❌ NOT ECC |
| SRD-SRAM | `0x3800_0000` | 32 KB (retained in Stop) | ❌ NOT ECC |
| Backup SRAM | `0x3880_0000` | 4 KB (VBAT-retained) | ❌ NOT ECC |

> ⚠️ **ECC scope correction.** On STM32H7Ax **only the TCMs (ITCM/DTCM) + Cortex-M7 I/D
> caches are ECC-protected; AXI/AHB/SRD/backup SRAM are NOT** (RM0455 §3.2 + AN5342 §2.2,
> verbatim). Our `memory.x` links the stack+statics into **AXI-SRAM**, which is *not* ECC —
> so **ADR-0015's "AXI SRAM ECC cold-boot bus fault" rationale is wrong** even though
> `zero-init-ram` fixed the boot. Real cause is open (likely an uninitialised ECC **TCM**
> read, or a non-ECC cause the zero-fill cleared). See
> [sources §discrepancy 1](STM32H7A3-SOURCES.md).

## Pins & 5 V tolerance [DS13195 pin-definition table]

| Pin | Function(s) | I/O structure | 5 V? |
|---|---|---|---|
| `PA4` | **SPI3_NSS** (CS), ADC1_INP18, DAC1_OUT1 | `TT_a` | ❌ **3.3 V-only** |
| `PB3` | **SPI3_SCK**, JTDO/TRACESWO | `FT_h0` | ✅ 5 V |
| `PB4` | **SPI3_MISO**, NJTRST | `FT_h0` | ✅ 5 V |
| `PB5` | **SPI3_MOSI** | `FT_h0` | ✅ 5 V |
| `PA11`/`PA12` | USB DM/DP (`FT_u`) | — | ✅ 5 V |
| `PA13`/`PA14`/`PA15` | SWDIO / SWCLK / JTDI | — | — |

**`PA4` (CS) is the only SPI_B pin that is 3.3 V-only** — the one pin a 5 V graze could
damage. SPI3 is **AF6**. `FT`=5 V-tolerant, `TT`=3.3 V-only (datasheet legend).

## Debug / SWD

- **SWD pins:** `PA13`=SWDIO (CN11 **pin 13**), `PA14`=SWCLK (CN11 **pin 15**), `PA15`=JTDI,
  `PB3`=JTDO/SWO, `PB4`=NJTRST. Shared with the ST-LINK — RM0455/UM2408 say don't use as I/O.
- **ST-LINK→MCU path is hard-wired:** ST-LINK → **SN74LVC2T45 level-shifters U1/U10** +
  47 Ω → `PA13`/`PA14`. **No solder bridge, no jumper** in the path — only `JP1` (STLK_RST)
  can tri-state it [UM2408 §7.8/Table 19 n4; schematic sheet 9]. External probe point = **CN5**
  (MIPI-10). ⇒ a dead SWD link that isn't `JP1`/power/RDP is **physical damage**, not a loose part.
- **SWD port survives low-power:** the **SWJ-DP lives in the always-on SmartRun domain**, so a
  debugger does NOT lose the link in Sleep/Stop/Standby [RM0455 §64.3.3]. `DBGMCU_CR`
  `DBGSLEEP/STOP/STANDBY_CD` bits (reset 0) only gate whether the *core* can be halted in
  those modes. **Firmware idling in WFI never bricks SWD** — connect-under-reset recovers it.
- **RDP (readout protection) [RM0455 §4.5.2]:** `0xAA`=L0, `0xCC`=L2, else L1. **Level 2
  permanently & irreversibly disables SWD/JTAG (a "JTAG fuse")** — the *only* option-byte
  state that makes a powered chip genuinely unreachable over SWD. L1 keeps debug working
  (flash access blocked after a debugger connects). We never set RDP (default L0/L1).

## Boot & bootloader

- **Boot select [RM0455 §2.6]:** the **BOOT pin** + `BOOT_ADD0/1` option bytes (⚠️ there is
  **no `nBOOT0`/`nSWBOOT0`** on H7A3 — that's other families). BOOT pin **LOW** → boot
  `BOOT_ADD0` (factory `0x0800`→ user flash `0x0800_0000`); BOOT pin **HIGH** → `BOOT_ADD1`
  (factory `0x1FF0`→ system bootloader `0x1FF0_0000`). Pin latched on the 4th SYSCLK edge
  after reset; re-sampled on Standby exit.
- **Set BOOT0 HIGH:** jumper **CN11 pin 5 (`3V3_VDD`) ↔ pin 7 (`BOOT0`)** [UM2408 Table 19 n1].
  Reversible (remove wire + reset). CN11 bottom (odd) row: pin 1 = square pad.
- **ROM bootloader (Pattern 10, PID `0x480`, BL-ID `0x92` @`0x1FF13FFE`) [AN2606 §64]:**
  interfaces + pins —
  - USART1 `PA9`/`PA10` · USART2 `PA2`/`PA3` · **USART3 `PB10`/`PB11` or `PD8`/`PD9`**
  - SPI1 `PA4/5/6/7` · SPI3 `PC10/11/12`,`PA15` · I2C1 `PB6`/`PB9` · FDCAN1 `PH13/14` or `PD1/0`
  - **USB DFU** `PA11`/`PA12` (USB-FS forced device; **no HSE** — HSI + HSI48/CRS; **no VBUS sensing**).
  - **UART protocol [AN3155]:** 8-**Even**-1, auto-baud, init `0x7F` → ACK `0x79` / NACK `0x1F`.
  - Liveness test: BOOT0 high + reset, send `0x7F` @ 8E1 to a bootloader USART → expect `0x79`.
    The Nucleo **VCP is on `PD8`/`PD9` = USART3**, a valid bootloader mapping — so a no-ACK
    there is *not* automatically a dead chip (floating other-interface RX pins can misdirect it).

## Jumpers [UM2408] (default state)

| Jumper | Function | Default | Wrong-state symptom |
|---|---|---|---|
| **JP1** STLK_RST | reset the on-board ST-LINK | **OFF** | ON ⇒ ST-LINK held in reset, GPIOs hi-Z, SWD tri-stated |
| **JP2** | power source | **1-2 (STLK/U5V)** | wrong ⇒ unpowered |
| **JP3** | T_NRST to ST-LINK | **ON** | — |
| **JP4** IDD | MCU VDD / ammeter | **ON** | OFF+no ammeter ⇒ MCU unpowered |
| **JP5** VDD_MCU | 1.8 V / 3.3 V | **1-2 (3.3 V)** | 1.8 V ⇒ VDD 1.8 V |

Shortcut: **VDD reads 3.3 V ⇒ JP4 on, JP5 3.3 V, JP2 power OK; ST-LINK enumerates ⇒ JP1 off.**

## LEDs [UM2408 §7.6]

| LED | Meaning | Normal |
|---|---|---|
| **LD4** COM | tricolor: **red=idle**, green=active comms, **orange=comm fail** | red when not flashing — normal |
| **LD5** PWR | green = STM32 powered + 5 V | on |
| **LD6** OVCR | **red = ST-LINK USB over-current >500 mA** (switch U2) = on-board short | **off** |
| LD7 / LD8 | User-USB (CN13) over-current (red) / VBUS (green) | — |
| LD1/2/3 | user: green PB0 / yellow PE1 / red PB14 | app |

> **Trap:** `LD4` (COM) is **red by default when idle** — do NOT mistake it for `LD6` (OVCR).
> Only `LD6` red = over-current. Confirm the designator, not the colour.

## Solder bridges (debug/comm) [UM2408 Table 16] — default

- **SB16 / SB17 = ON** — ST-LINK VCP ↔ STM32 **`PD8`(TX)/`PD9`(RX)** = USART3 (ST-LINK PA2/PA3 side).
- **SB27(`PA11`=DM) / SB26(`PA12`=DP) / SB29(`PA10`=ID) / SB21(`PA9`=VBUS) = ON** — User-USB CN13.
  (⚠️ earlier "SB21/SB22 = USB D±" was wrong.)
- **SWDIO/SWCLK (`PA13`/`PA14`): no SB, no jumper** (hard-wired through U1/U10).
- ⚠️ **SB49 / SB50 (SWO on `PB3`):** `SB49` ON ⇒ `PB3` on **CN7 pin 15**; `SB50` ON ⇒ `PB3` on
  ST-LINK SWO. So **`SPI_B_SCK` reaches CN7 pin 15 only when `SB49` = ON** (`ON,ON` or `ON,OFF`).
  Table 16 does **not** bold a default for this row (verified by render), so confirm the as-shipped
  `SB49` state from the schematic/BOM before trusting SPI3 SCK on CN7.
  See [sources §discrepancy 2](STM32H7A3-SOURCES.md).

## HSE clock [UM2408 §7.9.1]

Default HSE = **ST-LINK MCO 8 MHz** onto `PH0`/OSC_IN (`SB72` ON; on-board crystal X2 **not
fitted**). The ROM USB-DFU bootloader does **not** need HSE (HSI48/CRS), so DFU recovery works
regardless.

## SPI_B = SPI3 (storage-slice wiring) — on CN7 (top inner Zio header)

| CN7 pin | STM32 | SPI | note |
|---:|---|---|---|
| 13 | `PB5` | MOSI | 5 V-tolerant |
| 15 | `PB3` | SCK | also SWO — ⚠️ check SB49/SB50 (above) that CN7 p15 is actually `PB3` |
| 17 | `PA4` | CS/NSS | **3.3 V-only** |
| 19 | `PB4` | MISO | also NJTRST |

Silkscreen `SPI_B` is tiny, pale-blue, rotated 90°, between `I2S_B_1` and `AVDD`.

## Power pins — CN8 (bottom inner Zio), odd row

`3V3`=pin 7 · `5V`=pin 9 · `GND`=pin 11 · `VIN`=pin 15. (Even row = `SDMMC`.) Card is 3.3 V-only;
`5V` sits beside `3V3` — meter the hole before connecting.

---
*See [`DEBUG-RECOVERY-PLAYBOOK.md`](DEBUG-RECOVERY-PLAYBOOK.md) for the "won't connect/flash"
decision tree, [`STM32H7A3-SOURCES.md`](STM32H7A3-SOURCES.md) for exact citations, and
[`MCP-TOOLING.md`](MCP-TOOLING.md) for the probe-rs / stm32-docs MCP servers.*
