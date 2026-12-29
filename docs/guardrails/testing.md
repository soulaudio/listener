# Testing

Long-form strategy (partly v1-era examples): `docs/TESTING.md`. Hardware-free development is the
point of the design: you do not need the board to contribute.

## Where tests live

1. `dap/core`: unit tests next to the code (`#[cfg(test)]`), host-only, no hardware.
2. `dap/sim/tests/`: headless integration tests through the real `firmware::step` run-loop with
   host adapters (`*_headless.rs`, `firmware_step.rs`, `fat32_pipeline_e2e.rs`), plus the
   counting-allocator tests (`no_alloc.rs`, `alloc_policy.rs`) and the stack harness
   (`stack_highwater.rs`).
3. `dap/arch-tests/tests/`: architecture and policy fitness tests (memory budgets, layering,
   pins, licensing, sourcing, ADR wiring). See [adr.md](adr.md).
4. `eink-ui/tests/`: the toolkit's golden tests (`cargo test --features std`).
5. `xtask/src/*`: unit tests for the tooling itself (`cargo test -p xtask`), incl. the 53 shared
   commit vectors.
6. On-target: `tools/mcu-stackprobe` (stack + decode-work gates on a Cortex-M7 image in QEMU)
   and `cargo xtask memory` (linked `.bss` vs AXI SRAM). CI only.

## Commands

1. Everything the way the pre-push hook runs it: `cargo xtask verify`.
2. dap workspace: `cd dap && cargo test` (needs the sibling `../soul-audio-core` at the pin;
   `cargo xtask doctor` diagnoses it).
3. One architecture test: `cd dap && cargo test -p dap-arch-tests --test <file-stem>`.
4. Toolkit: `cd eink-ui && cargo test --features std`.
5. Screens for review: `cargo xtask gallery` (HTML of every DAP screen); live preview:
   `cargo xtask preview --window`.

## Rules

1. A bug fix starts with a failing test that reproduces it.
2. Test behavior through ports, not implementation details. Use the sim adapters, not mocks of
   private functions.
3. Tests are deterministic: no wall clock, no network, no live distributor API (CI reads the
   committed `hardware/bom/snapshot.json`).
4. No `#[ignore]` in `dap/arch-tests`, and no empty test bodies: the ADR meta-test fails on
   both. Elsewhere, an `#[ignore]` names the reason and the faster test that covers it.
5. Golden files are committed (`**/tests/golden/*.png`); regenerate them only on an intended
   visual change, and say so in the PR.
6. A budget test (stack, memory, decode work) is a ratchet. Lower a budget after a measured
   improvement; raise it only with a measurement and a reason in the same change.
7. Hardware-in-the-loop results are evidence only with the command or tool output that
   produced them ([embedded.md](embedded.md)).
