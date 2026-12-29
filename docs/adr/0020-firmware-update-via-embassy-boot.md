# ADR 0020: Over-USB firmware update via embassy-boot dual-bank A/B; the bootloader is the lone unsafe crate

- Status: Accepted
- Date: 2026-12-18
- Enforced by: `tools/check-forbid-unsafe.sh` enumerates the forbid-unsafe crates and documents `dap/bootloader` as the sole deliberate exception; plus the on-hardware boot + rollback test; per-ADR test `dap/arch-tests/tests/adr_0020_firmware_update_via_embassy_boot.rs`

## Context

The Listener must accept firmware updates over its existing USB connection, with
no external toolchain on the user's machine (the player drives the update
in-process; see the player repo's ADR 0020). An update that can brick the device
on a bad flash or a power cut mid-write is unacceptable for a shipped consumer
device.

A naive "jump to the STM32 ROM bootloader from the running app" approach needs an
`unsafe` vector/stack/jump in firmware code, colliding head-on with
[ADR 0003](0003-no-unsafe-on-the-embedded-path.md) (no `unsafe` on the embedded
path), and it gives no rollback: a half-written or crashing image is a brick.

## Decision

Adopt the **embassy ecosystem's standard update stack** — the resilient,
community-maintained approach, matching issue #103:

- **`embassy-boot` dual-bank A/B** in a separate `dap/bootloader` binary flashed
  at the flash base. The 2 MB dual-bank flash is partitioned (see
  `dap/board-h7a3/memory.x`): `BOOTLOADER` (128 KB) + `BOOTLOADER_STATE` (128 KB)
  + `ACTIVE` (768 KB, where the app links) in bank 1, and `DFU` (768 KB staging)
  in bank 2. The bootloader runs at reset, applies any pending swap (copy-based,
  power-fail-safe), sets `VTOR`, and jumps to `ACTIVE`.
- **Trial boot + automatic rollback (anti-brick):** a freshly-swapped image boots
  on trial; it must confirm itself healthy (`mark_booted()`) or the bootloader
  reverts to the prior image on the next reset. A crashing, interrupted, or
  unconfirmed update cannot brick the device.
- **`embassy-usb-dfu`** on the app (a runtime DFU interface → `DFU_DETACH` →
  reboot into the bootloader's DFU mode, which receives the image into `DFU`),
  driven host-side by the pure-Rust `dfu-nusb`/`dfu-core` in-process (no
  `dfu-util`).

The swap and the jump into the application are inherently `unsafe` (raw vector
fetch, stack-pointer set, branch) with no safe wrapper. That `unsafe` is confined
to the `dap/bootloader` binary and to upstream embassy-boot — **exactly like
cortex-m-rt's reset RAM scrub under [ADR 0015](0015-zero-init-ram-for-ecc.md).**
Every other crate stays `#![forbid(unsafe_code)]`. `dap/bootloader` is therefore
the **one** crate deliberately omitted from `tools/check-forbid-unsafe.sh`'s
enforced list; it is a standalone workspace so its partition `memory.x` and link
args never collide with the app's.

## Consequences

The app relinks from `0x08000000` to `ACTIVE` at `0x08040000`; `dap-arch-tests`'
`linker_script_regions_match_the_rust_memory_map` now pins the four flash
partitions (base, order, no overlap, fit within the part's 2 MB, `DFU >= ACTIVE`)
instead of "the app owns all of flash". Flashing now programs two images (the
bootloader at `0x08000000`, the app at `0x08040000`); both are ST-LINK-recoverable.
The bootloader costs ~21 KB of the 128 KB `BOOTLOADER` slot. The app loses the A/B
+ bootloader partitions from its linkable flash (768 KB `ACTIVE` remains, enough
for the current build). The host side's no-external-toolchain rule is the player
repo's ADR 0020; this ADR is the device side.
