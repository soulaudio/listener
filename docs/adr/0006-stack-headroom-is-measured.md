# ADR 0006: Stack headroom is measured in QEMU, not reasoned

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `tools/mcu-stackprobe`; `run_within_budget` (`dap/sim/tests/stack_highwater.rs`); per-ADR test `dap/arch-tests/tests/adr_0006_stack_headroom_is_measured.rs`

## Context

Worst-case stack use on a deep decode path (e.g. Matroska-FLAC track-open) cannot
be reliably reasoned about — it is an emergent property of the real call chain.
Guessing it wrong on a 1 MB device is a field crash.

## Decision

`mcu-stackprobe` links `soul-audio-core`'s real open→decode→pump chain into a
bare-metal `thumbv7em` ELF and runs it under QEMU `mps2-an500` (Cortex-M7) with
stack-painting, measuring actual growth below the call site. The worst case must
fit the headroom left by [ADR 0005](0005-static-axi-sram-budgets.md).

## Consequences

A decoder that is fine on a desktop and ruinous on a Cortex-M7 fails here, not on
a board. The measurement is the source of truth — an earlier "~1 MB" figure was a
probe bug (measuring from the top of RAM, not growth below the call site), fixed
by measuring correctly. See ADR 0006.
