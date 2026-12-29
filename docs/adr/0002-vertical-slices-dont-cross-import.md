# ADR 0002: Vertical feature slices never import each other

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `tools/check-arch-boundaries.sh` + `dap/arch-tests/tests/firmware_layering.rs`; per-ADR test `dap/arch-tests/tests/adr_0002_slices_dont_cross_import.rs`

## Context

`dap-core` is cut into vertical feature slices — `audio`, `power`, `display`,
`screens` — each owning one capability. If a slice may import another, the cut
erodes: a tangle of mutual dependencies forms that no longer isolates a feature,
and the whole point of [ADR 0001](0001-hexagonal-ports-and-adapters.md)'s
boundary is lost.

## Decision

A slice depends **only** on `ports`. The one exception is `screens`, a UI slice
that may also use `display`'s primitives. Slices never import each other;
cross-slice wiring happens only in the composition layer (`app`).

## Consequences

Each slice is understandable and testable in isolation, and a feature can be
removed or replaced without touching its neighbours. The layering is asserted
against the resolved module graph; a forbidden edge is a test failure naming this
ADR, not an invisible erosion. See ADR 0002.
