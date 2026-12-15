# ADR 0015: Firmware zero-inits RAM at boot for STM32H7 ECC

- Status: Accepted
- Date: 2026-12-14
- Enforced by: `the_firmware_zero_inits_ecc_ram` (`dap/arch-tests/tests/ecc_ram_init.rs`); plus the on-hardware boot

## Context

The STM32H7A3's AXI SRAM (and DTCM/ITCM) are ECC-protected with a **64-bit
granule** (AN5342). After a cold power-on the ECC check bits are random, so a
*read* — or a partial-granule (e.g. 32-bit) *write* — of not-yet-initialized RAM
raises a double-ECC-error bus fault. `board-h7a3` places ~432 KB of statics (the
`App` + 256 KB decoder scratch) and the stack in that AXI SRAM; on first silicon
the firmware HardFaulted in the reset handler, **before `main`**, exactly this way.

## Decision

The firmware zero-initializes all of the linked AXI SRAM at reset, before any
read, using `cortex-m-rt`'s **`zero-init-ram`** feature: `board-h7a3`'s
`cortex-m-rt` dependency enables it, and `memory.x` defines `_ram_start`/`_ram_end`
spanning the RAM region. The zeroing runs in cortex-m-rt's reset **assembly**, so
the `unsafe` lives entirely in the dependency and every crate here stays
`#![forbid(unsafe_code)]` ([ADR 0003](0003-no-unsafe-on-the-embedded-path.md)) — no
bespoke scrub crate is introduced. (A Rust `#[pre_init]` would be unsound here: it
runs before RAM is usable.)

## Consequences

The device boots on real silicon (verified on a NUCLEO-H7A3ZI-Q, release build:
boot → App constructed → display refresh → heartbeats, stable). The cost is zeroing
1 MB of SRAM once per reset (sub-millisecond). The gate asserts the feature stays
enabled and the symbols stay defined, so a dependency bump or a `memory.x` edit
that drops either fails the build rather than silently reintroducing the cold-boot
fault. Related operational note (not this ADR's rule): flash `--release` — the
debug build over-uses the stack (budgets in [ADR 0006](0006-stack-headroom-is-measured.md)
are measured optimized) and, with flip-link disabled, overflows into a HardFault.
See ADR 0015.

## Correction — ECC scope (2026-12-14, sourced re-review)

The Context above is **factually wrong that the AXI SRAM is ECC-protected.** A cited
multi-document review (AN5342 Rev 9 §2.2 + RM0455 Rev 13 §3.2, both verbatim) establishes:
on **STM32H7Ax/H7Bx only the TCMs (ITCM 64-bit, DTCM 32-bit) and the Cortex-M7 caches are
ECC-protected; AXI-SRAM, AHB-SRAM, SRD and backup SRAM are NOT** (the family table marks
AXI = `X` for H7Ax). Our `memory.x` links the stack+statics into AXI-SRAM — which has no
ECC — so a cold-boot *read* of uninitialised AXI-SRAM cannot raise an ECC bus fault.

**The decision stands** (`zero-init-ram` is enabled; the device boots on silicon — empirically
verified), but the **mechanism is open**: the real cause of the pre-`main` HardFault was not
AXI-SRAM ECC. Likely candidates to investigate: an uninitialised read of ECC-protected **ITCM/
DTCM** (anything cortex-m-rt / the vector table / embassy places there), or a non-ECC cause the
full-RAM zero-fill incidentally cleared. **TODO:** re-derive the fault and rewrite this ADR's
Context. Evidence + citations: [`docs/hardware/STM32H7A3-SOURCES.md`](../hardware/STM32H7A3-SOURCES.md)
§ECC + discrepancy 1.
