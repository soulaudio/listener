# ADR 0013: AAC/HE-AAC deliberately not decodable (patent/licensing)

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `aac_decoder_is_never_enabled_on_the_dap` (`dap/arch-tests/tests/aac_license.rs`)

## Context

AAC and HE-AAC carry patent-licensing obligations that an independent hardware
player cannot satisfy on the terms this project ships under. "We simply won't
enable it" is a decision that silently regresses the first time a convenience
feature flag turns the decoder on.

## Decision

The AAC/HE-AAC decode path is never enabled on the DAP. The capability is treated
as deliberately absent, not missing-by-oversight.

## Consequences

A gate asserts the AAC decoder feature is off in the DAP's resolved build, so a
re-enable fails CI with this ADR attached rather than shipping an unlicensed
decoder. Lifting this is a licensing decision, not a code tweak. See ADR 0013.
