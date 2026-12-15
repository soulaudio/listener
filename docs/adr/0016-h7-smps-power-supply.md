# ADR 0016: Firmware sets DirectSMPS to match the NUCLEO-H7A3ZI-Q power hardware

- Status: Accepted
- Date: 2026-12-14
- Enforced by: `the_firmware_configures_direct_smps_power` (`dap/arch-tests/tests/smps_supply_config.rs`); plus the on-hardware boot + reconnect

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
