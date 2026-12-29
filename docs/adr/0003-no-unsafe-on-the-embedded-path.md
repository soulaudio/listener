# ADR 0003: No unsafe on the embedded path

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `tools/check-forbid-unsafe.sh` + `#![forbid(unsafe_code)]` in each embedded crate; per-ADR test `dap/arch-tests/tests/adr_0003_no_unsafe.rs`

## Context

The DAP decodes untrusted files from removable media on a device with no MMU. A
memory-safety bug on that path is a field defect with no sandbox to contain it.

## Decision

Every crate on the embedded path (`dap-core`, `board-h7a3`, `storage-fat32`,
`epd-ssd167x`) carries `#![forbid(unsafe_code)]`. No `unsafe` block, directly or
through a macro.

## Consequences

Peripheral access that genuinely needs `unsafe` is confined to `embassy-stm32`
and `cortex-m`, below our crates — we call their safe wrappers. A rule that only
lived in a doc would drift the first time someone adds a crate or softens a
`forbid` to `deny`; `check-forbid-unsafe.sh` asserts each crate still forbids.
The escape hatch is a reviewed change to that crate's root and the gate together.
See ADR 0003.
