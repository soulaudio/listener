# MCP tooling for firmware bring-up & debugging

Two MCP servers are wired into this repo (`.mcp.json` at the repo root, project
scope) so the firmware flash/debug loop and STM32 reference lookups are
first-class tools instead of ad-hoc `probe-rs` shelling + reference-manual PDF
grepping. Both are MIT-licensed and were reviewed before being wired in.

## Servers

### 1. `embedded-debugger` — probe-rs / Cortex-M debugging

- Source: <https://github.com/adancurusul/embedded-debugger-mcp> (MIT)
- Exposes probe-rs (and optionally OpenOCD) as MCP tools: flash, RTT (defmt
  decoded), `halt`/`run`/`reset`/`step`, memory read/write, breakpoints, and —
  the reason it earns its place — **Cortex-M fault diagnosis**: `diagnose_fault`
  reads the SCB fault registers (CFSR/HFSR/BFAR…) and `unwind_exception` gives a
  DWARF backtrace from the exception frame. That is exactly what we hand-did for
  the first-silicon ECC-RAM HardFault; next time it's one tool call.
- Tool surface: `list_probes`, `connect`, `probe_info`, `disconnect`, `halt`,
  `run`, `reset`, `step`, `get_status`, `read_memory`, `write_memory`,
  `set_breakpoint`, `clear_breakpoint`, `flash_erase`, `flash_program`,
  `flash_verify`, `run_firmware`, `rtt_attach`/`rtt_detach`/`rtt_channels`/
  `rtt_read`/`rtt_write`, `diagnose_fault`, `unwind_exception`.

### 2. `stm32-docs` — STM32 reference lookup

- Source: <https://github.com/creativec09/stm32> (MIT), run via `uvx` from a pinned
  commit (`git+https://github.com/creativec09/stm32.git@<sha>` in `.mcp.json`)
- Semantic search over STM32 documentation plus HAL/LL reference and
  peripheral/init/DMA/interrupt lookups. Covers STM32H7. Replaces the manual
  UM2408 / reference-manual PDF grepping we did for the CN7/CN8 pinout.
- Slash commands: `/stm32`, `/stm32-hal`, `/stm32-init`, `/stm32-debug`. Tools
  include `search_stm32_docs`, `lookup_hal_function`, `get_peripheral_docs`,
  `troubleshoot_error`, `get_init_sequence`.

## Target

- Board: NUCLEO-H7A3ZI-Q (MB1363), MCU **`STM32H7A3ZITxQ`**, ST-LINK V3 over SWD
  with defmt-RTT on channel 0 (matches `Embed.toml` / `.cargo/config.toml`).

## Prerequisites (one-time, per machine)

```sh
# embedded-debugger, pinned to a reviewed commit (installs into cargo's bin dir)
cargo install --git https://github.com/adancurusul/embedded-debugger-mcp --rev b6d4d8b3c35178104c2e45a7a180cca1f8adf81a embedded-debugger-mcp

# stm32-docs needs `uv` on PATH (provides uvx); no API key, no account
#   https://astral.sh/uv
```

The workflow skill is committed in this repo (`.claude/skills/embedded-debugger/`), so do
**not** run `embedded-debugger-mcp skill install`: that writes a machine-level copy that
drifts from the repo. `.claude/requires.yaml` lists the programs; bump the pinned commits
here and in `.mcp.json` deliberately (`docs/guardrails/agent-config.md`).

A probe-rs-supported probe is required for `embedded-debugger` (we use the
on-board ST-LINK V3).

> **First launch of `stm32-docs` is heavy.** It's a semantic-search server, so
> `uvx` pulls a sizable ML stack (onnxruntime, chromadb, numpy…) — hundreds of MB
> — and builds a local vector index on first run. It's cached after that. The
> `embedded-debugger` server is lightweight by comparison.

## Activation

`.mcp.json` declares both servers at project scope. Claude Code prompts to
approve project MCP servers the first time it opens the repo — approve, then
restart the session to activate them. Verify with `/mcp`.

## Configuration

- `embedded-debugger.toml` (repo root) holds the committed target defaults —
  chip `STM32H7A3ZITxQ`, ST-LINK, and the security gates below. The `connect`
  tool still takes the chip/probe explicitly; this file is the shared default.

### Safety gates

`embedded-debugger` ships safe-by-default and we keep it that way except where a
disposable dev board makes it unnecessary friction:

- **Flash erase** (`security.allow_flash_erase`) — **enabled** in our committed
  toml: this is a throwaway dev board we reflash constantly. Reconsider for any
  production target.
- **Memory writes** (`security.allow_memory_write`) — left **off**; turn on only
  for a specific debugging need.
- **File paths** (`security.allowed_file_paths`) — scoped to the build output so
  `flash_program` can only reach our own ELFs.

Both servers run with hardware/flash access. Treat them like any tool that can
touch the board.
