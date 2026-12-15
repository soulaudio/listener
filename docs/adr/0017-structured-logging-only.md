# ADR 0017: The obs facade is the only logging in firmware crates

- Status: Accepted
- Date: 2026-12-15
- Enforced by: `the_firmware_logs_only_through_obs` (`dap/arch-tests/tests/obs_logging.rs`)

## Context

Diagnosing the board over RTT only works if every log line is structured and
discoverable. Ad-hoc `defmt::info!`, `log`, or `println!` calls scattered across
crates defeat that: no consistent component tag, no single place to gate or
reshape output, and (for `println!`) nothing reaches RTT at all.

## Decision

All firmware logging goes through `dap_core::obs::{info,warn,error}!`. `defmt` is
named in exactly one place — `dap-core/src/obs.rs`, where the facade lives — and is
an optional dependency that compiles to a no-op on host builds. Raw `defmt::<level>!`,
`log::<level>!`, and `print!/println!/eprint!/eprintln!` are banned in the firmware
crate `src` trees (`dap-core` except `obs.rs`, `storage-fat32`, `board-h7a3`,
`eink-ssd1677`).
`defmt::Debug2Format`/`Display2Format` are formatting adapters (types), not logging
calls, and may be passed as arguments to `obs::` macros.

## Consequences

Every log line carries an `[component]` tag by convention and is gated by one
feature in one module. The arch-test recursively scans the firmware `src` trees for
the banned forms. Tests, benches, and examples are exempt (not shipping firmware).
