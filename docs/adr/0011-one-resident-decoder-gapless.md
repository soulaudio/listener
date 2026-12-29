# ADR 0011: One resident decoder; gapless via the output ring

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `const PRELOAD: usize = 0` in `dap/board-h7a3/src/main.rs`; per-ADR test `dap/arch-tests/tests/adr_0011_one_resident_decoder.rs`

## Context

Gapless playback traditionally keeps a second decoder preloaded for the next
track, which doubles the decoder scratch — on a 1 MB device that is a large,
permanent cost against the budget in [ADR 0005](0005-static-axi-sram-budgets.md).

## Decision

The shipped board runs `PRELOAD = 0`: a single decoder is resident. Gapless comes
from the output ring at track reopen (the Rockbox model), not from a second
preloaded decoder — halving the scratch of a `PRELOAD = 1` design.

## Consequences

Scratch is sized for one decoder, which is what lets the AXI-SRAM split close
with headroom. There is currently a documentation drift to reconcile: the
`dap-arch-tests` crate doc and `budget.rs` still describe an older `PRELOAD = 1`
exploration baseline, whereas the shipped board (`dap/board-h7a3/src/main.rs:46`)
is `PRELOAD = 0`; the shipped value is authoritative. Promoting this from
convention to a test (asserting the board's `PRELOAD`) is a reasonable follow-up.
See ADR 0011.
