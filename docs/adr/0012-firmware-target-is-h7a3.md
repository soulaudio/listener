# ADR 0012: Firmware targets STM32H7A3; production PCB modeled on H743

- Status: Accepted
- Date: 2026-12-14
- Enforced by: `the_firmware_target_is_h7a3` (`dap/arch-tests/tests/target_is_h7a3.rs`)

## Context

Two MCU identities coexist in this repo and it is easy to assume they must match.
The firmware is built and flashed for the **STM32H7A3** (`embassy-stm32` feature
`stm32h7a3zi`, `probe-rs run --chip STM32H7A3ZITxQ`, the memory map in
`docs/ARCHITECTURE.md §6`). The atopile **production** board, however, is still
modeled on the **STM32H743ZIT6** (`hardware/elec/src/mcu.ato`, and so the
generated `pinmap.rs`).

## Decision

This split is deliberate, not a mistake to "fix" by unifying them. The firmware
target is H7A3 and stays H7A3; the production schematic's MCU is tracked
separately and may converge later as its own reviewed decision. The
NUCLEO-H7A3ZI-Q dev board matches the **firmware** target, which is why it can
run `cargo run -p board-h7a3` today.

## Consequences

A test asserts the firmware's target facts (the embassy feature and the probe
chip string) so an accidental retarget — or a copy-paste of the H743 identity
into the firmware — fails the build. Pins stay one source of truth regardless of
board (see [ADR 0007](0007-pins-have-one-generated-source.md)). See ADR 0012.
