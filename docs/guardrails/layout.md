# Layout — where things live

The repo has three Cargo workspaces that cannot share one `Cargo.lock` (see the root
`Cargo.toml` `workspace.exclude` comment). System view: `docs/ARCHITECTURE.md`.

## Workspaces

1. Root: `crates/eink/eink-specs` (pure panel-spec data) and `xtask` (dev + gate tooling). The
   retired v1 firmware stack is gone; `crates/` keeps only `eink-specs`.
2. `dap/`: the active STM32H7A3 firmware.
   1. `core/` (`dap-core`): board-agnostic logic and ports; no HAL, no pin names (ADR 0001).
   2. `sim/` (`dap-sim`): host adapters, the simulator, headless tests, RTF benches.
   3. `board-h7a3/`: the Embassy 0.6 entry point (thumbv7em binary).
   4. `bootloader/`: the embassy-boot A/B bootloader; the one crate allowed `unsafe` (ADR 0020).
   5. `arch-tests/` (`dap-arch-tests`): fitness tests and the ADR registry (`src/adr.rs`).
   6. `epd-ssd167x/`, `storage-fat32/`, `msc-scsi/`, `usb-protocol/`, `eink-content/`,
      `hw-spec/`: drivers, adapters and the hardware spec model.
3. `eink-ui/`: the standalone no_std / no-alloc e-ink UI toolkit.

## Outside the workspaces

1. `../soul-audio-core`: sibling checkout of `soulaudio/core` (decode, resample, playback).
   `dap/` path-depends on it; CI checks it out at `.github/soul-audio-core.pin` (ADR 0008).
2. `hardware/`: atopile board design ([hardware.md](hardware.md); `hardware/AGENTS.md`).
3. `mechanical/`: enclosure CAD. `sourcing/`, `supply-chain/`, `docs/bom/`: parts and BOMs.
4. `tools/`: shell and Python gates and generators (`check-*.sh`, `ato-*.py`,
   `mcu-stackprobe/` as its own workspace with its own toolchain pin).
5. `docs/`: `adr/` (decisions), `guardrails/` (these rules), `hardware/` (board facts,
   bring-up, MCP tooling), `plans/` and `superpowers/` (dated plans; history, not rules),
   `history/` (superseded guidance kept for reference).
6. Agent config: `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.mcp.json`
   ([agent-config.md](agent-config.md)). Probe defaults: `embedded-debugger.toml`, `Embed.toml`.

## Rules

1. New firmware logic goes into `dap-core` behind a port; the board and the sim provide adapters.
2. A new crate on the embedded path declares `#![forbid(unsafe_code)]` and is added to
   `tools/check-forbid-unsafe.sh` (ADR 0003).
3. Every crate opts into its workspace lint table (CI `lint-coverage`).
4. Keep `Cargo.lock` committed in every workspace.
5. Do not add crates back to `crates/`; the v1 layout described in `docs/history/` is retired.
