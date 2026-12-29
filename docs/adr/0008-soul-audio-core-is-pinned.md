# ADR 0008: soul-audio-core is pinned for reproducible builds

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `.github/soul-audio-core.pin` + the pin-drift CI job; `tools/soul-audio-core-pin.sh`; per-ADR test `dap/arch-tests/tests/adr_0008_soul_audio_core_is_pinned.rs`

## Context

`dap/` path-depends on the sibling `soul-audio-core` for decode/resample/playback.
Building CI against its `main` makes every DAP PR's result depend on *when* it
runs — an unrelated upstream merge can turn a green PR red on re-run.

## Decision

CI builds the DAP against the exact `soul-audio-core` commit recorded in
`.github/soul-audio-core.pin`, not a floating branch. Picking up upstream changes
is a deliberate, reviewed pin bump (`tools/soul-audio-core-pin.sh`), never a
drift. Local dev still builds against the working-copy sibling.

## Consequences

CI is deterministic and a pin bump is a visible diff re-verified in the same PR.
The pin going stale is the softer failure mode, so a job *reports* when it is
behind and never blocks. A stale local sibling checkout is caught early by
`cargo xtask doctor`. See ADR 0008.
