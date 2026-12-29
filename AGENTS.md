# AGENTS.md

**Soul Audio Listener** is the firmware for an e-ink digital audio player: Rust, Embassy 0.6, on
an STM32H7A3 (NUCLEO-H7A3ZI-Q dev board). `dap/` is the active firmware, `eink-ui/` the no_std
UI toolkit; decode comes from the sibling repo `soulaudio/core`, pinned. Developed hardware-free
through `dap-sim` and on-target fitness tests. Public repo (AGPL-3.0). Overview: `README.md`;
system: `docs/ARCHITECTURE.md`.

- YOU MUST READ `docs/guardrails/workflow.md` when you start work, branch, write a commit
  message, or open or merge a PR.
- YOU MUST READ `docs/guardrails/gates.md` when you commit, push, change `lefthook.yml`,
  `xtask/src/gate.rs` or a workflow, or claim work done.
- YOU MUST READ `docs/guardrails/layout.md` when you look for where code lives, or add, move or
  rename a crate, module or directory.
- YOU MUST READ `docs/guardrails/naming.md` when you name a crate, file, test, feature, branch
  or ADR.
- YOU MUST READ `docs/guardrails/rust.md` when you write or review Rust, add a dependency, or
  touch `rust-toolchain.toml`, a `Cargo.toml` or `deny.toml`.
- YOU MUST READ `docs/guardrails/embedded.md` when you touch the board, memory budgets, the
  bootloader, flashing, a debug probe or the MCP servers.
- YOU MUST READ `docs/guardrails/hardware.md` when you touch `hardware/` (atopile) or sourcing.
- YOU MUST READ `docs/guardrails/testing.md` when you write or fix a test, add a golden file, or
  fix a bug.
- YOU MUST READ `docs/guardrails/adr.md` when you add, change or supersede an ADR, or write an
  architecture test.
- YOU MUST READ `docs/guardrails/agent-config.md` when you add a skill, MCP server, plugin or
  hook, or touch `.claude/` or `.mcp.json`.

ADRs: before an architecture change, read `docs/ARCHITECTURE.md` and the relevant
`docs/adr/NNNN-*.md`. Every ADR is enforced by a test in `dap/arch-tests/tests/` that cites it
through `dap_arch_tests::adr`; adding or changing an ADR means adding or changing its test in
the same change. `cd dap && cargo test -p dap-arch-tests` runs them.

The old long-form guide (largely the retired v1 design) is kept at
`docs/history/v1-agents-guide.md`; it is history, not guidance.
