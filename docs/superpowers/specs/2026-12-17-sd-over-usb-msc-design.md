# SD-over-USB: Mass Storage (MSC) + player channel — design (#102)

**Status:** approved direction (industry-researched), ready for incremental build.
**Date:** 2026-12-17.
**Builds on:** the USB identity slice (#100, landed) — reuses the OTG-FS device on CN13, the HSI48 clock, and `embassy-usb` 0.6.

## Goal

Connected to a PC, let the host **access the SD card** two ways, phased:
- **Phase 1 — MSC:** the card mounts as a removable **USB drive** (Explorer/Finder drag-drop), via a hand-rolled USB Mass Storage class (no MSC in embassy 0.6).
- **Phase 2 — player channel:** the Soul Audio Player talks to the device over the **WinUSB/WebUSB vendor interface** (already live from #100) for version/diagnostics/`.soulidx`+audio import/DFU trigger (pairs with #105/#103).

## Industry-researched decision: mode-based single owner

Every authoritative source says the same thing: **the host and the device must never access the same writable filesystem at once** (concurrent access desyncs the host cache → FAT corruption). The universal pattern (Keil/CMSIS `SetMediaOwnerUSB/FS`, Rockbox, Jan Axelson's *USB Mass Storage*):

> **USB connects → the firmware unmounts/suspends its FS use and yields the card to the host (MSC, raw blocks). USB disconnects → the firmware remounts.** Single owner at all times; playback/FS is suspended while the host owns storage (the Rockbox model).

Sources: [USB MSC class (Wikipedia)](https://en.wikipedia.org/wiki/USB_mass_storage_device_class), [janaxelson.com/mass_storage.htm](http://janaxelson.com/mass_storage.htm), [Keil MSC media-owner API](https://www.keil.com/pack/doc/mw/USB/html/group__usbd__msc_functions.html), [Rockbox](https://www.rockbox.org/), [Silabs MSC/SCSI](https://docs.silabs.com/protocol-usb/1.5.1/protocol-usb-msc-scsi/), [embassy MSC PR #7156](https://github.com/embassy-rs/embassy/pull/7156).

## Architecture (repo-style: host-testable core + thin board wiring)

- **`msc-scsi` core (new, host-testable, `no_std`/no-alloc):** a pure state machine over **Bulk-Only Transport** — parse the 31-byte **CBW**, dispatch the SCSI command, produce response bytes and/or a **block-transfer intent** (`Read { lba, count }` / `Write { lba, count }`), and emit the 13-byte **CSW**. No USB, no SD, no embassy — golden-tested byte-for-byte like `identity`.
- **Board wiring (`board-h7a3`):** allocate a bulk-IN + bulk-OUT endpoint pair on an MSC interface (`endpoint_bulk_in/out`), pump bytes between the endpoints and the `msc-scsi` core, and service `Read`/`Write` intents against the SD **`BlockDevice`** (raw `read`/`write` by LBA). A spawned `msc_task` alongside `usb_task`.
- **SD ownership / handoff:** the SD `BlockDevice` has one owner. On USB configured → MSC owns it; the `App` runs with storage suspended (or stubbed) in USB-storage mode. On disconnect → the `App` remounts the FAT `VolumeManager`. `embedded_sdmmc::VolumeManager::free()` returns the `SdCard` back, enabling the handoff. (Phase 1 may start in a dedicated USB-storage bring-up where MSC owns the card outright, then add the live handoff.)

## SCSI command set (minimal + safe-eject)

Mandatory: `TEST UNIT READY`, `REQUEST SENSE`, `INQUIRY`, `READ CAPACITY(10)`, `READ(10)`, `WRITE(10)`. Polish: `MODE SENSE(6)`, `PREVENT ALLOW MEDIUM REMOVAL`, `SYNCHRONIZE CACHE(10)`, `START STOP UNIT`. Single LUN (`GetMaxLUN = 0`).

## Build phasing (each flash-validated)

1. **1a — read-only mount:** CBW/CSW loop + `INQUIRY`/`READ CAPACITY`/`TEST UNIT READY`/`REQUEST SENSE`/`READ(10)` over the SD block device (MSC owns the card). Validate: the card appears as a drive and files are readable in Explorer/Finder (and `lsusb`/`Get-PnpDevice` show the MSC interface). Golden-test the SCSI core on the host.
2. **1b — writable + handoff:** add `WRITE(10)` + `SYNCHRONIZE CACHE`, and the USB-connect/disconnect ownership handoff so the `App` remounts cleanly. Validate: write a file from the PC, unplug, confirm the firmware re-reads it.
3. **2 — player channel:** a command protocol over the WinUSB/WebUSB vendor interface for version/diagnostics/import/DFU (with #105/#103).

## Phase 1a outcome (landed + hardware-validated, 2026-12-17)

`dap/msc-scsi` (host-tested SCSI/BOT core, 13 golden tests) + the `board-h7a3`
MSC interface (bulk IN/OUT, GET_MAX_LUN/reset control handler, `msc_task` pump)
landed. On Windows the device enumerates as a composite with a **USB Mass
Storage Device**; the card comes **online as "SoulAud Listener SD"** and mounts
**FAT32 read-only (drive F:, label SOULDEV)**; every file read back over USB
(music folders, `track0N.flac`, and `DEVICE.JSN`). The init sequence needed two
non-obvious pieces discovered on hardware: **GET_MAX_LUN** (0xFE) must be
answered or the disk never initialises, and **READ FORMAT CAPACITIES** (0x23)
must be served (Windows sends it at mount); a failed/unsupported command must
still satisfy its declared data phase (ZLP-in / drain-out) or the host hits a BOT
phase error. Read-only is advertised via MODE SENSE write-protect so Windows
stops attempting writes.

**Known limitation — throughput:** reads are *correct* but *slow*. The SD is a
hand-wired SPI bus capped at 8 MHz and `embedded-sdmmc` is blocking, so each SD
read stalls the single-threaded executor and USB can't overlap it (multi-block
8 KiB chunks mitigate but don't fix it). A 238 GB FAT32 scan is minutes. Fixes
(later / production): native 4-bit SDMMC (~25×) and async SD DMA with
double-buffering so SD and USB pipeline. This makes **MSC-based *write*/import
impractical on the dev rig** → file import belongs to the player (WebUSB) channel.

**Known gap — composite WinUSB binding:** the WebUSB vendor interface's WinUSB
auto-bind (device-level MS-OS-2.0 CompatibleId) stopped binding once the device
became composite (vendor + MSC) — Windows shows the vendor child as "Error". The
fix is a **function-level** MS-OS-2.0 descriptor on the WebUSB function (requires
building that function manually rather than via `WebUsb::configure`). Needed
before the player (WebUSB) channel; deferred to that work.

## Constraints / risks

- **No MSC in embassy 0.6** → hand-rolled (reference PR #7156, which targets driver 0.3 so not directly vendorable). The BOT/SCSI protocol is standard and well-documented.
- **Can't fully validate off-hardware** — the SCSI core is golden-tested on the host; the drive mount is validated by flashing + the PC (this is a Windows machine, so enumeration is checkable directly via `Get-PnpDevice`).
- **Single-owner is load-bearing** — the handoff must guarantee the firmware never touches the FAT while the host has it; a bug here corrupts the card. Start with MSC-owns-outright, add the live handoff deliberately.
- **Free-space reserve** (deferred from #97) pairs with the import flow (Phase 2).
