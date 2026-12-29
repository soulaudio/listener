# Embedded — target, memory, flashing, debugging

## Target

1. Dev board: NUCLEO-H7A3ZI-Q (MB1363), MCU `STM32H7A3ZITxQ` (Cortex-M7), on-board ST-LINK V3
   over SWD, defmt-RTT on channel 0 (ADR 0012). The production PCB is modeled on the H743.
2. Board facts (memory map, ECC, jumpers, boot, pinouts): `docs/hardware/BOARD-H7A3-REFERENCE.md`.
   ST sources with revisions: `docs/hardware/STM32H7A3-SOURCES.md`. Look facts up there; do not
   re-derive them.
3. The flash algorithm must match the part: probe-rs chip `STM32H7A3ZITx`, never an H743 name
   (it corrupts the image).

## Rules that keep the firmware correct

1. No `unsafe` on the embedded path; `dap/bootloader` is the one exception (ADR 0003, 0020).
2. No heap on the audio path (ADR 0004). All buffers static or on the stack.
3. Static AXI-SRAM budgets (ADR 0005) and measured stack headroom (ADR 0006). The board has a
   compile-time `assert!` on its static footprint.
4. Firmware zero-inits RAM at boot for ECC (ADR 0015) and sets `DirectSMPS` (ADR 0016).
5. One `firmware::step` run-loop for board and sim (ADR 0010); one resident decoder (ADR 0011).
6. flip-link is the linker for thumbv7em (stack overflow hits the bottom of RAM, not DMA
   buffers): `cargo install flip-link`.

## Build and flash

1. Cross-build: `cd dap && cargo build --release -p board-h7a3 --target thumbv7em-none-eabihf
   --features hardware`. Release only: debug does not fit the active slot since the A/B
   bootloader.
2. Flash + RTT: `probe-rs run --chip STM32H7A3ZITx <elf>` (the `.cargo/config.toml` runner).
3. Firmware release flow: `docs/FIRMWARE-RELEASE.md`.
4. "Won't connect / won't flash": follow `docs/hardware/DEBUG-RECOVERY-PLAYBOOK.md` in order
   before you call a board dead.

## MCP and agent tooling

1. `.mcp.json` declares `embedded-debugger` (probe-rs as MCP tools: flash, RTT, memory,
   `diagnose_fault`, `unwind_exception`) and `stm32-docs` (STM32 reference search, run with
   `uvx` from a pinned commit). Setup: `docs/hardware/MCP-TOOLING.md`.
2. The skill `.claude/skills/embedded-debugger/` is the workflow for both. Read it before you
   touch a probe.
3. `embedded-debugger.toml` holds the committed defaults: flash erase allowed (dev board),
   memory writes off, flash files limited to `dap/target/thumbv7em-none-eabihf`.
4. Flash erase, flash program, memory write, reset, run and RTT write change the hardware.
   State target, probe and file first. Report the tool output as evidence.
5. CI never touches hardware; everything above is local and opt-in.
