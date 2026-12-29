# ADR 0010: One firmware::step run-loop the board and sim both drive

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `firmware_step_runs_the_boards_stub_wiring_without_panicking`, `firmware_step_pumps_real_audio_and_refreshes_the_display` (`dap/sim/tests/firmware_step.rs`); per-ADR test `dap/arch-tests/tests/adr_0010_one_firmware_step_run_loop.rs`

## Context

v1 was a multi-task spawn model whose scheduling could not be exercised on a
host. A coordinator split across tasks is untestable off-target and drifts from
what actually runs.

## Decision

The board runs a single loop that calls **one** `firmware::step` function each
scheduler period, then sleeps. `step` carries no state (the caller threads
`last_render_ms`). That exact function is what `dap-sim`'s tests drive — test
what you ship. Genuinely concurrent, DMA-driven work (the SAI audio ring, the
e-ink SPI transfer) becomes Embassy tasks *feeding* this loop in Phase E; the
loop stays the coordinator.

## Consequences

Host tests exercise byte-identical scheduling logic over swapped adapters, so a
coordination bug surfaces in `cargo test`, not on a board. See ADR 0010.
