# ADR 0005: Static AXI-SRAM memory budgets

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `dap/arch-tests/tests/budget.rs` + a compile-time `assert!` in `dap/board-h7a3/src/main.rs`; per-ADR test `dap/arch-tests/tests/adr_0005_static_axi_sram_budgets.rs`

## Context

The STM32H7A3 links a single 1 MB AXI SRAM region, with the stack at its top.
The large `App`, the decoder scratch, the framebuffers, the catalog index and
DMA staging must all coexist in it with stack headroom to spare — and "it
probably fits" is not a memory plan.

## Decision

`USER_SRAM` is split into documented per-region budgets (audio path, scratch
pool, framebuffer + partial-refresh shadow, catalog index, DMA staging). Real
types are size-guarded against their budgets, and a compile-time `assert!` in the
board proves the statics plus a reserved stack fit the linked region.

## Consequences

A footprint regression fails the build (or the test) with the running-total
report, not on a board. See [ADR 0011](0011-one-resident-decoder-gapless.md) for
why the scratch is sized for one resident decoder. See ADR 0005.
