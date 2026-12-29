# ADR 0004: No heap on the audio path

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `audio_path_steady_state_pump_allocates_zero_heap_bytes` (`dap/sim/tests/no_alloc.rs`); `now_playing_display_path_is_alloc_free` (`dap/sim/tests/alloc_policy.rs`); per-ADR test `dap/arch-tests/tests/adr_0004_no_heap_on_the_audio_path.rs`

## Context

`board-h7a3` carries no allocator at all — the one small `embedded_alloc` arena
v1 needed was removed when the DAP moved onto the no-alloc `eink-ui` toolkit.
Audio must be glitch-free, which an allocator on the hot path cannot guarantee.

## Decision

The steady-state decode→resample→pump cycle, and the now-playing render path,
allocate **zero** heap bytes. Collections are `heapless`; large buffers are
`&'static mut` statics placed once at boot.

## Consequences

A counting allocator wraps the real cycle for every format and asserts no
allocation in the measured window; `board-h7a3` links with no
`#[global_allocator]`, so anything that pulls in `alloc` fails to build. The
escape hatch (introducing an arena) would be a deliberate change to these tests
and the board's memory story. See ADR 0004.
