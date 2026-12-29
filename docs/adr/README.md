# Architecture Decision Records

These records capture the architecture decisions that shape Soul Audio Listener —
the rules that keep the firmware coherent as it grows, and *why* they hold. Each
ADR is one decision, numbered and dated.

Most are **enforced by an automated test** that fails the build when the rule is
broken. Each such test links its ADR **through the one constants module
`dap_arch_tests::adr`** — no test hardcodes a `docs/adr/…` path — and names it in
the failure message, so a violation points straight back here.
`every_adr_is_registered` (in `dap/arch-tests/tests/adr_registry.rs`) keeps this
directory, that module, this index, and the shell sidecar `tools/adr-paths.sh`
in sync.

Two rules govern the set:

> A decision worth an ADR is worth a test; a test that guards an architectural
> boundary is worth an ADR.

Coverage is a gate, not a habit. `adr_registry.rs` also fails the build when:

1. an ADR has no architecture test that cites it (`adr::<CONST>` in a file
   under `dap/arch-tests/tests/`). ADRs enforced outside this crate (a shell
   gate, a `dap/sim` test, a compile-time `assert!`) have a per-ADR file
   `adr_NNNN_<topic>.rs` that proves the enforcer still exists and is wired;
2. line 3 of an ADR is not a valid `- Status:` line;
3. the index below misses an ADR, or links one that does not exist;
4. an architecture test is empty or `#[ignore]`d.

## Format

```
# ADR NNNN: <title>

- Status: Accepted | Superseded by ADR-NNNN | Deprecated
- Date: <recorded-on; the decision may predate it>
- Enforced by: <test fn + file>, or "convention" when there is no test

## Context       what forces make this a real decision
## Decision      the rule, stated so compliance is distinguishable from violation
## Consequences  the trade-offs, the sanctioned escape hatch, and how it is enforced
```

## Index

| ADR | Decision | Enforced by |
|-----|----------|-------------|
| [0001](0001-hexagonal-ports-and-adapters.md) | Hexagonal ports & adapters; `dap-core` names no pin/peripheral | `check-arch-boundaries.sh`, `firmware_layering.rs` |
| [0002](0002-vertical-slices-dont-cross-import.md) | Vertical feature slices never import each other | `firmware_layering.rs` |
| [0003](0003-no-unsafe-on-the-embedded-path.md) | No `unsafe` on the embedded path | `check-forbid-unsafe.sh` |
| [0004](0004-no-heap-on-the-audio-path.md) | No heap on the audio path | `no_alloc.rs`, `alloc_policy.rs` |
| [0005](0005-static-axi-sram-budgets.md) | Static AXI-SRAM memory budgets | `budget.rs` + compile-time `assert!` |
| [0006](0006-stack-headroom-is-measured.md) | Stack headroom is measured in QEMU | `mcu-stackprobe`, `stack_highwater.rs` |
| [0007](0007-pins-have-one-generated-source.md) | Pins have one generated, committed source | `the_pinmap_is_current`, `the_board_takes_its_pins_from_the_generated_map` |
| [0008](0008-soul-audio-core-is-pinned.md) | `soul-audio-core` pinned for reproducible builds | `.github/soul-audio-core.pin` + pin-drift job |
| [0009](0009-banned-dependencies.md) | Banned deps (`epd-waveshare`, `minimp3`) | CI *Architecture boundaries* (`cargo tree`) |
| [0010](0010-one-firmware-step-run-loop.md) | One `firmware::step` run-loop board + sim both drive | `firmware_step.rs` |
| [0011](0011-one-resident-decoder-gapless.md) | One resident decoder; gapless via the output ring | convention (`PRELOAD = 0`) |
| [0012](0012-firmware-target-is-h7a3.md) | Firmware targets H7A3; production PCB modeled on H743 | `the_firmware_target_is_h7a3` |
| [0013](0013-aac-is-not-decodable.md) | AAC/HE-AAC deliberately not decodable | `aac_decoder_is_never_enabled_on_the_dap` |
| [0014](0014-hardware-slice-rules.md) | Hardware slice rules (`main.ato` sole namer; check builds) | `hardware_slices.rs` |
| [0015](0015-zero-init-ram-for-ecc.md) | Firmware zero-inits RAM at boot for STM32H7 ECC | `the_firmware_zero_inits_ecc_ram` |
| [0016](0016-h7-smps-power-supply.md) | Firmware sets `DirectSMPS` to match the H7A3 power hardware | `the_firmware_configures_direct_smps_power` |
| [0017](0017-structured-logging-only.md) | The `obs` facade is the only logging in firmware crates | `the_firmware_logs_only_through_obs` |
| [0018](0018-every-slice-has-a-health-check.md) | Every slice adapter implements `HealthCheck`; doctor runs integration checks | `every_slice_reports_health` |
| [0019](0019-usb-vendor-product-identity.md) | USB vendor/product identity (pid.codes `0x1209`; Test PID is prototype-only) | `usb_identity.rs` |
| [0020](0020-firmware-update-via-embassy-boot.md) | Over-USB firmware update via embassy-boot A/B; `dap/bootloader` is the lone `unsafe` crate | convention (`check-forbid-unsafe.sh` exception) + on-hardware boot/rollback |
| [0021](0021-commits-and-pr-titles-follow-the-shared-convention.md) | Commits and PR titles follow the shared convention (53 shared vectors) | `adr_0021_commit_convention.rs` |
| [0022](0022-agent-config-lives-in-the-repo.md) | Agent config (skills, MCP, settings) lives in the repo | `adr_0022_agent_config.rs` + `scripts/guardrails/agent-config-check.py` |
| [0023](0023-size-limits-and-the-toolchain-pin-are-gates.md) | Size limits (400-line ratchet) and an exact toolchain pin | `adr_0023_size_and_toolchain.rs` |

Policy guards that fail the build but are **not** architecture boundaries —
credential hygiene (`credentials_hygiene.rs`), release perf budgets, sourcing
snapshots — are intentionally not ADRs; they enforce product/process policy, not
structure.
