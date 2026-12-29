# ADR 0001: Hexagonal ports & adapters; dap-core names no pin or peripheral

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `tools/check-arch-boundaries.sh` + `dap/arch-tests/tests/firmware_layering.rs`; per-ADR test `dap/arch-tests/tests/adr_0001_hexagonal_ports.rs`

## Context

The firmware must be exercised end-to-end on a host (no board in the loop for
most development) and must survive a change of board — today a NUCLEO dev board,
tomorrow a custom PCB. Logic that binds directly to a concrete peripheral or pin
cannot be tested off-target and cannot be reused across boards.

## Decision

`dap-core` is the domain: the `ports` boundary (the capability traits a board or
simulator implements, plus the contract types they exchange) and the feature
slices over it. It is board-agnostic — it names **no** concrete pin, peripheral,
or adapter. Boards (`board-h7a3`) and the simulator (`dap-sim`) live *outside*
`dap-core` and implement `ports`; `dap-core` never names a concrete adapter, and
pins are board facts injected from outside (see [ADR 0007](0007-pins-have-one-generated-source.md)).

## Consequences

The same logic is driven by host doubles and by the real board, so tests
exercise shipped code. A new board is a new set of adapters, not a core change.
The escape hatch is loud: moving the boundary means editing
`check-arch-boundaries.sh` and the §2 diagram in `docs/ARCHITECTURE.md` together,
in review. See ADR 0001.
