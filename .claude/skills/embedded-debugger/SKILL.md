---
name: embedded-debugger
description: Debug the Listener board through probe-rs with embedded-debugger-mcp (MCP tools or its CLI). Use when you need to find debug probes, check the debugger setup, start the MCP server, flash, read RTT/defmt, read memory, or diagnose a Cortex-M fault on the NUCLEO-H7A3ZI-Q.
---

# Embedded Debugger

Adapted from the skill that ships with
[embedded-debugger-mcp](https://github.com/adancurusul/embedded-debugger-mcp) (MIT). This repo
copy is the one to use; do not install the upstream skill machine-wide.

Use the `embedded-debugger-mcp` binary on `PATH` as the source of truth. Prefer CLI checks
first, then MCP tools when an MCP client is available. Setup and pins:
`docs/hardware/MCP-TOOLING.md`.

## This repo's target

1. Board: NUCLEO-H7A3ZI-Q (MB1363), chip `STM32H7A3ZITxQ` (probe-rs `STM32H7A3ZITx`),
   on-board ST-LINK V3, SWD, defmt-RTT on channel 0. Never connect with an H743 chip name: the
   wrong flash algorithm corrupts the image.
2. Defaults: `embedded-debugger.toml` at the repo root (connect under reset, flash erase
   allowed, memory writes off, flash files only from `dap/target/thumbv7em-none-eabihf`).
3. ELF to flash: build in release first
   (`cd dap && cargo build --release -p board-h7a3 --target thumbv7em-none-eabihf --features hardware`).
4. "Won't connect / won't flash": follow `docs/hardware/DEBUG-RECOVERY-PLAYBOOK.md` in order.
5. Board facts (memory map, ECC, boot, jumpers): `docs/hardware/BOARD-H7A3-REFERENCE.md`.

## Entry decision

1. If an MCP client is configured (`.mcp.json` declares `embedded-debugger`), start or verify
   the server: `embedded-debugger-mcp serve`.
2. Without MCP, use CLI-first mode: `embedded-debugger-mcp doctor`,
   `embedded-debugger-mcp probes list`, and `embedded-debugger-mcp skill print-prompt`.
3. If hardware access is required, confirm the probe and target are connected before
   destructive actions such as flash erase or program.

## CLI workflow

Run these in order and report the exact outcome:

```bash
embedded-debugger-mcp doctor
embedded-debugger-mcp probes list
embedded-debugger-mcp config show
```

Use JSON for automation: `embedded-debugger-mcp doctor --json`,
`embedded-debugger-mcp probes list --json`.

## Backends

One tool set runs over two engines, chosen at `connect`:

- `backend: "probe-rs"` (default): native probe-rs; supports flash and RTT. Use it for this
  board.
- `backend: "openocd"` (experimental): talks to an already-running `openocd` over its GDB port
  (`openocd_address`, default `127.0.0.1:3333`). No flash and no RTT on this backend. Start
  openocd with `gdb_memory_map disable`, or it rejects the GDB connection.

## MCP workflow

1. `list_probes`
2. `connect` (chip `STM32H7A3ZITx`)
3. Read-only checks: `probe_info`, `get_status`, `read_memory`.
4. On a crash or halt, call `diagnose_fault`: it reads the Cortex-M SCB fault registers
   (CFSR/HFSR/MMFAR/BFAR/SHCSR/CPUID) plus PC/SP/LR in one call. Halt the target first. Reason
   over the set fault bits yourself. Then call `unwind_exception` with `elf_path` to map the
   crash to a source line.
5. Mutating operations only after the user confirms target, file path and risk:
   `write_memory`, `flash_erase`, `flash_program`, `run_firmware`.
6. RTT after the firmware runs: `rtt_attach`, `rtt_channels`, `rtt_read`, `rtt_write`,
   `rtt_detach`. Pass `elf_path` on `rtt_attach` (or use `run_firmware` with RTT) so defmt frames
   decode to text.
7. `disconnect`

## Fetch authoritative info yourself

Prefer ground truth over memorized chip data. In order of authority:

1. The target itself: registers from the GDB target description, memory via `read_memory`,
   core identity from CPUID.
2. The firmware ELF: symbols and source lines from DWARF (`unwind_exception` with `elf_path`).
3. The ST reference manual and datasheet: `docs/hardware/STM32H7A3-SOURCES.md` lists the
   documents with revisions; the `stm32-docs` MCP server searches ST documentation. Find the
   peripheral base in the memory map, add the register offset, then `read_memory`.
4. ARM Cortex-M architecture registers (SCB fault registers, CPUID) are fixed by ARM and read by
   `diagnose_fault`.

Do not invent register or peripheral addresses. If a value is not recoverable from the target,
the ELF or a cited document, say so.

## Know your versions

1. probe-rs 0.32+ is needed for the STM32H7A3 target. Check `embedded-debugger-mcp doctor`.
2. ST-LINK firmware can affect connectivity; `probes list` reports the connected probe.

## Safety rules

1. Flash erase, flash program, memory write, reset, run and RTT write change the hardware.
2. Prefer read-only discovery before mutation.
3. Respect the limits in `embedded-debugger.toml` (file paths, sizes, memory ranges, erase).
4. Do not claim hardware success from command text alone; cite the command or MCP tool result
   that produced the evidence.

## Prompt reference

For a reusable CLI-first prompt, read `references/default-prompt.md`.
