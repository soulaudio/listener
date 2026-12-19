# ADR 0016: Firmware sets DirectSMPS to match the NUCLEO-H7A3ZI-Q power hardware

- Status: Accepted
- Date: 2026-12-14
- Enforced by: `the_firmware_configures_direct_smps_power` + `the_bootloader_configures_direct_smps_power` (`dap/arch-tests/tests/smps_supply_config.rs`); plus the on-hardware boot + reconnect

## Context

The STM32H7 generates its core voltage (VCORE) from a configurable internal supply —
SMPS step-down, LDO, or a cascade — selected by writing **`PWR_CR3`**. That register is
**write-once per power-on**, and the firmware's choice **must match how the board is
physically wired**, or VCORE collapses a few microseconds after boot: VDD (3.3 V) stays
up, but the core dies. The debugger then reads the target voltage fine yet fails with
**"Unable to get core ID / No STM32 target found"** — indistinguishable at first glance
from a dead chip. It re-deadlocks on every boot, so it *looks* permanently bricked.

The **NUCLEO-H7A3ZI-Q is wired "Internal SMPS only" (direct SMPS, LDO bypassed)** by
default — the "-Q" suffix denotes the SMPS build (UM2408 §7.4.8, Table 10, Figure 14).
ST's rule: a direct-SMPS board must call `HAL_PWREx_ConfigSupply(PWR_DIRECT_SMPS_SUPPLY)`.

`embassy_stm32::init(Default::default())` uses **`SupplyConfig::LDO`** (embassy's default,
`rcc/h.rs`). That mismatches this board and **bricked first silicon exactly this way** on
2026-12-14 — three days of mis-diagnosis (ESD, damage) before the research found the real
cause. Recovery is a documented, non-destructive sequence: full power-cycle with BOOT0
high (CN11 pin 5↔7) so the ROM bootloader runs with a valid supply, then a CubeProgrammer
**full chip erase** to remove the deadlocking firmware.

## Decision

`board-h7a3` configures the supply explicitly to match the hardware, before any other
use of the core:

```rust
let mut config = embassy_stm32::Config::default();
config.rcc.supply_config = embassy_stm32::rcc::SupplyConfig::DirectSMPS;
let p = embassy_stm32::init(config);
```

`SupplyConfig::DirectSMPS` maps to `PWR_DIRECT_SMPS_SUPPLY` (SMPS supplies VCORE, LDO
bypassed) — the configuration ST specifies for this board. The firmware must **never**
call `embassy_stm32::init(Default::default())`, whose LDO default re-triggers the deadlock.

## Consequences

The board boots cleanly and stays debuggable (no power deadlock). The gate asserts the
`DirectSMPS` config stays set and that the naked `Default::default()` init never returns,
so a refactor can't silently reintroduce a brick that costs a BOOT0-recovery to undo. The
recovery procedure and the "Unable to get core ID" signature are in
[`docs/hardware/DEBUG-RECOVERY-PLAYBOOK.md`](../hardware/DEBUG-RECOVERY-PLAYBOOK.md); the
power-scheme facts + sources are in
[`docs/hardware/BOARD-H7A3-REFERENCE.md`](../hardware/BOARD-H7A3-REFERENCE.md) /
[`STM32H7A3-SOURCES.md`](../hardware/STM32H7A3-SOURCES.md).

Sources: UM2408 Rev 6 §7.4.8 (Table 10, Figures 13–15); ST FAQ *"Unable to connect to
STM32H7 devices"* + *"recover … after a power configuration deadlock"*; embassy-stm32
`rcc::SupplyConfig` (`DirectSMPS` = `PWR_DIRECT_SMPS_SUPPLY`).

## Update — the bootloader owns the supply config (2026-12-18, firmware-update #103)

The over-USB firmware update (ADR 0020) adds a separate `dap/bootloader` binary flashed at
`0x08000000` that runs **first** on every reset. Because `PWR_CR3` is write-once per
power-on, **the bootloader — not the application — now owns the supply write**: whatever the
bootloader sets wins, and the application's later `DirectSMPS` write is silently ignored.

This bit exactly as predicted. The first bootloader used `embassy_stm32::init(Default::default())`
(LDO). It *appeared* to work because every test used warm resets (`probe-rs reset`/`run`) that
preserved the DirectSMPS value an earlier app boot had written — but the first real **cold
power-cycle** cleared `PWR_CR3`, the bootloader wrote LDO first, VCORE collapsed, and the board
went "Unable to get core ID", unreachable even connect-under-reset. Recovered via the BOOT0 ROM
mass-erase above. The fix: the bootloader sets `DirectSMPS` itself (same three lines as the app)
before `init`. Web-research cross-check (UM2408 / ST community / embassy `rcc/h.rs`) re-confirmed
DirectSMPS = Supply Config 2 = the board's default wiring. `the_bootloader_configures_direct_smps_power`
now pins it so no bootloader refactor can reintroduce the cold-boot brick.

**Rule for anything flashed at the reset vector:** set `DirectSMPS` before `init`, and never
`init(Default::default())`. Warm/system resets are brick-safe (PWR_CR3 persists); only a cold
power-on with a wrong value at the reset vector bricks.
