# ADR 0018: Every slice adapter implements HealthCheck; the doctor runs integration checks

- Status: Accepted
- Date: 2026-12-15
- Enforced by: `every_slice_reports_health` (`dap/arch-tests/tests/slice_health.rs`)

## Context

The value of a boot "doctor" is only as complete as its coverage. If a new slice
can ship without a health check, the board can boot "green" while a whole
subsystem is untested. Unit checks alone also miss cross-slice breakage, so the
doctor must run integration checks too.

## Decision

Every port adapter (the stubs today, each real driver as Phase E lands it)
implements `dap_core::obs::HealthCheck` with a non-empty `COMPONENT`. The doctor
(`App::run_doctor`) runs every unit `check()` plus at least one integration check
(`storage->decode` in Phase 1); each real slice adds its own integration check as
it goes live.

## Consequences

A new adapter that forgets its health check fails the build. The arch-test asserts
the `HealthCheck` impls exist (stubs + `SdStorage`) and that the doctor registers
the `storage->decode` integration check. As real drivers replace the stubs, each
keeps its `HealthCheck` impl, so coverage never regresses.
