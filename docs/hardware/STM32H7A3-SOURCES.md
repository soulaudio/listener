# STM32H7A3 / NUCLEO-H7A3ZI-Q — authoritative source index

The canonical ST documents behind every fact in this folder, each linked with its
revision and what it answers. **Cite these, don't guess.** When a hardware doc here
states a fact, it should point to a row below. Entries marked ⚠️ are cross-document
discrepancies not yet resolved — treat as *to verify*, not as settled.

## Documents

| Doc | Rev | What it answers | Link |
|---|---|---|---|
| **UM2408** | Rev 6 (Feb 2025) | Board MB1363: jumpers, LEDs, connectors, solder bridges, VCP/USART3, HSE source, BOOT0, power | [PDF](https://www.st.com/resource/en/user_manual/um2408-stm32h7-nucleo144-boards-mb1363-stmicroelectronics.pdf) |
| **DS13195** (datasheet) | STM32H7A3xI/G | Pinout, **per-pin I/O structure / 5 V-tolerance**, alternate functions, package, electrical | [PDF](https://www.st.com/resource/en/datasheet/stm32h7a3ai.pdf) |
| **AN2606** | Rev 71 (Nov 2026) | ROM bootloader: §64 H7A3 — interfaces, **exact pins**, clocking, activation | [PDF](https://www.st.com/resource/en/application_note/an2606-stm32-microcontroller-system-memory-boot-mode-stmicroelectronics.pdf) |
| **AN3155** | Rev 9+ | UART bootloader protocol: `0x7F`/`0x79`/`0x1F`, framing, checksums | [PDF](https://www.st.com/resource/en/application_note/an3155-how-to-use-usart-protocol-in-bootloader-on-stm32-mcus-stmicroelectronics.pdf) |
| **AN5342** | Rev 9 | ECC on internal memories — scope per family, cold-boot fault, mitigation | [PDF](https://www.st.com/resource/en/application_note/an5342-error-correction-code-ecc-management-for-internal-memories-protection-on-stm32h7-series-stmicroelectronics.pdf) |
| **AN5307** | — | Getting started with H7A3/7B3 hardware development | [PDF](https://www.st.com/resource/en/application_note/an5307-getting-started-with-stm32h7a37b3-line-and-stm32h7b0-value-line-microcontroller-hardware-development-stmicroelectronics.pdf) |
| **RM0455** | Rev 13 (Apr 2026) | Reference manual: memory map, DBGMCU, option bytes/RDP, boot | [PDF](https://www.st.com/resource/en/reference_manual/rm0455-stm32h7a37b3-and-stm32h7b0-value-line-advanced-armbased-32bit-mcus-stmicroelectronics.pdf) |
| **MB1363 schematic** | D-01 | Net-level truth: level-shifters U1/U10, SWD sheet, SB routing | [PDF](https://www.st.com/resource/en/schematic_pack/mb1363-h7a3ziq-d01_schematic.pdf) |

## Key facts, with citations

### Pins & 5 V tolerance — DS13195 pin-definition table
- `PA4` (SPI3_NSS / CS) = **`TT_a`** → **3.3 V-only**, analog (ADC1_INP18, DAC1_OUT1). The one SPI_B pin a 5 V graze could damage.
- `PB3` (SPI3_SCK, JTDO/TRACESWO) = **`FT_h0`** → 5 V-tolerant.
- `PB4` (SPI3_MISO, NJTRST) = **`FT_h0`** → 5 V-tolerant.
- `PB5` (SPI3_MOSI) = **`FT_h0`** → 5 V-tolerant.
- `PA11`/`PA12` = **`FT_u`**, **OTG_HS_DM/DP** in the pin table — but the ROM bootloader + Nucleo USB use the **USB-FS** controller on these pads (see AN2606). SPI3 = **AF6**.

### ROM bootloader — AN2606 Rev 71 §64 / Tables 147, 239
- H7A3 = **Pattern 10**; device **PID `0x480`** (⚠️ not `0x450` = H743/H74x); BL ID `0x92` @ `0x1FF13FFE`.
- Interfaces: USART1/2/3, I2C1/2/3, SPI1/2/3, **USB DFU (FS)**, FDCAN1.
- **USART3 bootloader pins = `PB10/PB11` or `PD8/PD9`.** The Nucleo VCP is on **PD8/PD9** (UM2408 SB16/SB17 ON) ⇒ **COM port reaches the bootloader.**
- UART framing: **8-Even-1**, init `0x7F`, **ACK `0x79` / NACK `0x1F`** (AN3155), **auto-baud**.
- **USB DFU = `PA11/PA12`, forced device mode, NO external HSE** (HSI + **HSI48/CRS**), **no VBUS sensing**.
- Floating-pin caution (§4.4): during detection don't float the bootloader RX/MOSI/USB pins (`PA10`, SPI MOSIs, FDCAN RX, `PA11/12`) — can make the ROM select the wrong interface.

### Board — UM2408 Rev 6
- **VCP:** SB16/SB17 **ON** = ST-LINK PA2/PA3 ↔ STM32 **PD8(TX)/PD9(RX)** USART3 (§7.10, Table 12).
- **User-USB (CN13):** D-/D+ bridges are **SB27 (PA11=DM), SB26 (PA12=DP)**, ID **SB29 (PA10)**, VBUS **SB21 (PA9)** — all ON by default (Table 13). *(Earlier "SB21/SB22 = USB D-/D+" was wrong.)*
- **SWD→MCU path:** hard-wired ST-LINK → SN74LVC2T45 **U1/U10** + 47 Ω → `PA13`/`PA14`; **no SB, no jumper** (only `JP1` STLK_RST tri-states it). Table 19 note 4: PA13/14 shared with ST-LINK, not for I/O use.
- **HSE:** ST-LINK **MCO 8 MHz** onto `PH0`/OSC_IN (SB72 ON; crystal X2 not fitted).
- **Jumpers (default):** JP1 OFF, JP2 1-2 (STLK/U5V), JP4 ON, JP5 1-2 (3.3 V), JP3 ON.
- **LEDs:** LD4 COM tricolor (red idle / green active / **orange = comm fail**), LD5 PWR green, **LD6 red = ST-LINK USB over-current >500 mA (switch U2)**, LD7 User-USB OVCR, LD8 User-USB VBUS. User LD1 green(PB0)/LD2 yellow(PE1)/LD3 red(PB14).
- **BOOT0:** CN11 **pin 7**; HIGH via jumper CN11 **pin 5 (3V3_VDD) ↔ pin 7** (Table 19 note 1).

### Reference manual — RM0455 Rev 13
- **Memory map (§2.3 Fig 1 / Table 6):** ITCM 64 KB @`0x00000000`; Flash 2 MB @`0x08000000`
  (2 banks, bank2 @`0x08100000`); DTCM 128 KB @`0x20000000`; AXI-SRAM 1 MB @`0x24000000`
  (SRAM1 256 KB, SRAM2 384 KB @`0x24040000`, SRAM3 384 KB @`0x240A0000`); AHB-SRAM 128 KB
  @`0x30000000`; SRD-SRAM 32 KB @`0x38000000`; backup 4 KB @`0x38800000`. Total system SRAM 1184 KB.
- **ECC (§3.2):** SECDED; **TCM + caches only** are ECC (ITCM 64-bit, DTCM 32-bit); AXI/AHB/SRD/
  backup are **not**. Flash separately ECC (9 bits/128-bit word). Matches AN5342 §2.2.
- **DBGMCU (§64.3.3):** the **SWJ-DP is in the always-on SmartRun domain** → the debugger does
  not lose the link in Sleep/Stop/Standby. `DBGMCU_CR` bits `DBGSLEEP/STOP/STANDBY_CD` (reset 0)
  only gate halting the *core* in those modes. ⇒ **firmware WFI idle never bricks SWD** (recoverable
  via connect-under-reset).
- **RDP (§4.5.2, Table 23):** `0xAA`=L0, `0xCC`=**L2**, else L1. **L2 = permanent, irreversible
  JTAG/SWD disable (JTAG fuse)** — the only option-byte state that truly kills debug. L1 keeps
  debug but blocks flash access once a debugger connects.
- **Boot (§2.6):** **no `nBOOT0`/`nSWBOOT0` on H7A3** — boot = **BOOT pin + `BOOT_ADD0/1`** option
  bytes. BOOT low→`BOOT_ADD0` (`0x0800`→flash); BOOT high→`BOOT_ADD1` (`0x1FF0`→bootloader).
  Pin latched on 4th SYSCLK edge after reset, re-sampled on Standby exit.

## ⚠️ Open discrepancies (to verify — do NOT treat as settled)

1. **ECC scope on H7A3 — RESOLVED (2026-12-14).** AN5342 Rev 9 §2.2 (verbatim):
   *"On STM32H7Ax/H7Bx, only the tightly coupled memories and instruction/data cache
   memories are protected with ECC. The other SRAMs are not protected with ECC."* The
   table confirms H7Ax: **AXI = not ECC (`X`)**, **ITCM = 64-bit ECC**, **DTCM = 32-bit ECC**.
   ⇒ **AXI SRAM is NOT ECC on our H7A3.** This means **ADR-0015's rationale ("AXI SRAM ECC
   cold-boot bus fault") is incorrect** — yet `zero-init-ram` *did* fix the boot HardFault.
   **Still open:** the real cause. Likely candidates: (a) an uninitialized read of ECC-protected
   **ITCM/DTCM** (if cortex-m-rt / embassy place anything there), or (b) a non-ECC cause
   that `zero-init-ram` incidentally cleared. **Action:** audit `dap/board-h7a3/memory.x`
   for what lands in TCM vs AXI, re-derive the fault, and **correct ADR-0015's wording**
   (the fix stays; the *reason* is wrong). Source: AN5342 Rev 9 §2.2 + Table 4.
2. **SB49/SB50 — `PB3`/SWO vs CN7 pin 15 (partially resolved 2026-12-14 by rendering Table 16).**
   The UM2408 Rev 6 Table 16 page was rendered at high zoom. **It bold-marks defaults for other
   rows (SB16/SB17 = `ON,ON,OFF,OFF`) but does NOT bold any state for the `SB49,SB50 (SWO)` row**
   — so the table *itself* does not declare the fitted default (consistent with the Rev 6 revision
   note that this row was corrected). The functional logic IS unambiguous:
   - `SB49` ON ⇒ `PB3` connected to **CN7 pin 15**; `SB50` ON ⇒ `PB3` connected to **ST-LINK SWO**.
   - `ON,ON` = both · `ON,OFF` = CN7 p15 only (`SPI_B_SCK` usable) · `OFF,ON` = ST-LINK SWO only
     (**PB3 NOT on CN7 p15**) · `OFF,OFF` = disconnected.
   - ⇒ **`SPI_B_SCK` on CN7 pin 15 requires `SB49` = ON.** If the board ships `OFF,ON`, SCK is NOT
     on CN7 pin 15 without soldering `SB49` ON.
   **Still open:** the as-shipped `SB49/SB50` state — read it from the **MB1363 schematic / BOM**
   (which SB is populated), since Table 16 doesn't mark it. Do this before trusting SPI3 SCK on CN7.

## How to use this index
Query the `stm32-docs` MCP for semantic search over these same ST docs; use this file
for the exact revision + table/section a fact came from. New facts → add a cited row here
and reference it from [`BOARD-H7A3-REFERENCE.md`](BOARD-H7A3-REFERENCE.md) /
[`DEBUG-RECOVERY-PLAYBOOK.md`](DEBUG-RECOVERY-PLAYBOOK.md).
