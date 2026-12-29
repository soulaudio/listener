# ADR 0014: Hardware slice rules (main.ato sole namer; every module has a check build)

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `every_ato_module_has_a_check_build`, `vendored_parts_match_the_specs_picks` (`dap/arch-tests/tests/hardware_slices.rs`); per-ADR test `dap/arch-tests/tests/adr_0014_hardware_slice_rules.rs`

## Context

The atopile hardware design mirrors the firmware's vertical-slice structure
(`audio.ato`, `power.ato`, `display.ato`, …). For that structure to stay honest,
the same discipline the firmware has needs to hold in hardware: swappable
subsystems behind typed interfaces, one place that names concrete parts, and no
slice that silently escapes CI.

## Decision

`main.ato` is the only file that names concrete implementations; swappable
subsystems expose a typed interface port in `interfaces.ato`. Every `.ato` module
has a `check-<module>` build. Vendored parts' identities match the spec's picks.

## Consequences

A new slice without a `check-` build is one the hook and CI silently skip — so
that is itself a test failure. A vendored part drifting from the spec's preferred
pick fails, protecting the netlist/BOM/assembly identity. See
[ADR 0007](0007-pins-have-one-generated-source.md) for the pin half of this. See
ADR 0014.
