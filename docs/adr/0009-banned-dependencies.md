# ADR 0009: Banned dependencies (epd-waveshare, minimp3)

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: the CI *Architecture boundaries* job (`cargo tree` grep); per-ADR test `dap/arch-tests/tests/adr_0009_banned_dependencies.rs`

## Context

Two crates represent abandoned v1 directions: `epd-waveshare` (the old e-ink
driver, replaced by the in-house `epd-ssd167x`) and `minimp3` (an FFI C decoder,
replaced by `soul-audio-core`'s pure-Rust decode). Either re-entering the graph
silently would reintroduce `unsafe` FFI or a driver the design has moved off.

## Decision

Neither `epd-waveshare` nor `minimp3` may appear anywhere in the DAP dependency
closure, directly or transitively.

## Consequences

The ban is checked against the resolved graph (`cargo tree`) in CI, so a
transitive reintroduction fails rather than shipping. Lifting a ban is a reviewed
change to the gate. See ADR 0009.
