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

## Constraints / risks

- **No MSC in embassy 0.6** → hand-rolled (reference PR #7156, which targets driver 0.3 so not directly vendorable). The BOT/SCSI protocol is standard and well-documented.
- **Can't fully validate off-hardware** — the SCSI core is golden-tested on the host; the drive mount is validated by flashing + the PC (this is a Windows machine, so enumeration is checkable directly via `Get-PnpDevice`).
- **Single-owner is load-bearing** — the handoff must guarantee the firmware never touches the FAT while the host has it; a bug here corrupts the card. Start with MSC-owns-outright, add the live handoff deliberately.
- **Free-space reserve** (deferred from #97) pairs with the import flow (Phase 2).
