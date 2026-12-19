# Firmware release & CI/CD

How the Soul Audio Listener firmware is built, validated, and published for the
player's over-USB updater. Modeled on `soulaudio/player`'s `cd-release.yml`.

## Pipelines

- **`ci-firmware.yml`** (every PR / push to main): fmt, cargo-deny, clippy, test,
  arch tests, `mcu-stack-budget`, forbid-unsafe coverage, **`build-board-h7a3`** (the
  app, `thumbv7em-none-eabihf`), and **`build-bootloader`** (the embassy-boot
  bootloader — its own standalone workspace, built with `RUSTFLAGS=-C link-arg=-Tlink.x`).
- **`cd-firmware.yml`** (on a `vX.Y.Z` tag, or `workflow_dispatch` with `dry_run`):
  the release pipeline — guard → build + package → publish.
- **`ci-hardware.yml`** (self-hosted): the hardware-in-the-loop smoke test. GitHub's
  hosted runners have no board, so the CD pipeline's gate is a reproducible build +
  link + partition-fit; the real device boot/flash check lives on the self-hosted runner.

## Cutting a release

1. Bump **`dap/core/Cargo.toml`** `version` on `main`. This is the single source of
   the firmware version — `dap_core::identity` derives both the reported version and
   the USB `bcdDevice` from `CARGO_PKG_VERSION`. Merge it (CI must be green).
2. Push a matching tag: `git tag v0.3.0 && git push origin v0.3.0`.
3. `cd-firmware.yml` runs:
   - **guard** — the tag matches `dap/core/Cargo.toml` and sits on `main`.
   - **build** — bootloader + app (release), `objcopy` each ELF → raw `.bin`,
     assert partition fit (bootloader ≤ 128 KiB, ACTIVE app ≤ 768 KiB), write
     `SHA256SUMS`.
   - **release** — publish a GitHub release with the images.

Before tagging, rehearse on a branch with **workflow_dispatch → `dry_run: true`**: it
builds, validates, makes a throwaway DRAFT release, and deletes it — publishing nothing.

## Release assets

Tag `vX.Y.Z` produces:

| Asset | What | Used for |
|---|---|---|
| `soul-audio-listener-fw-vX.Y.Z.bin` | the application image (links at ACTIVE `0x08040000`) | **over-USB DFU update** (the player downloads + flashes this) |
| `soul-audio-listener-bootloader-vX.Y.Z.bin` | the embassy-boot bootloader (`0x08000000`) | first-time / recovery flashing over ST-LINK |
| `*.elf` | both ELFs | debugging / `probe-rs` |
| `SHA256SUMS` | checksums | integrity verification |

## How the player consumes it

- **Update check**: `soul_player_host::firmware_update` reads this repo's
  `releases/latest` (`api.github.com/.../releases/latest`) `tag_name` and compares it
  to the device's reported version.
- **Flash**: the device manager downloads `…-fw-vX.Y.Z.bin` and DFU-flashes it over
  USB (embassy-boot A/B, automatic rollback on a bad image — ADR 0020, no external
  toolchain). The update is triggered via the vendor `EnterDfu` command (NOT a 2nd USB
  DFU interface, which breaks Windows composite enumeration), which reboots the device
  into the bootloader's single-interface DFU mode to receive the image.
- The dev build can point at a local image with `SOUL_AUDIO_PLAYER_FIRMWARE_IMAGE=<path to the .bin>`
  instead of a GitHub release.

See ADR 0020 (firmware update via embassy-boot) + the player repo's ADR 0020
(no external toolchain) for the design.
