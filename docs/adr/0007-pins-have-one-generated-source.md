# ADR 0007: Pins have one generated source of truth, committed and reviewed

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `the_pinmap_is_current`, `the_board_takes_its_pins_from_the_generated_map` (`dap/arch-tests/tests/hardware_slices.rs`)

## Context

Pin errors are the most expensive class of board defect and the cheapest to catch
by reading. If pins can be declared in more than one place — a schematic here, a
firmware constant there — the two disagree eventually, and the disagreement ships.

## Decision

A component's pin assignment exists in exactly one authoritative place: the
`.ato` design. `tools/ato-pinmap.py` generates `dap/hw-spec/src/pinmap.rs` (a
committed `no_std` const table) from it. `dap-core` names no pin
([ADR 0001](0001-hexagonal-ports-and-adapters.md)); `board-h7a3` may name pins,
but only via the generated map.

## Consequences

The generated Rust is committed (not built at runtime) so a pin change —
`("CS_NEG", "1")` — lands in a reviewable diff where a reader with the datasheet
can catch a transposition. `the_pinmap_is_current` runs the generator with
`--check`; `the_board_takes_its_pins_from_the_generated_map` forbids hand-written
pin constants in the board crate. The NUCLEO dev board adds a *second* profile to
this scheme (see the dev-board slice), hand-authored and gated rather than
generated, because it has no `.ato`. See ADR 0007.
