# soul-listener — Software Bill of Materials (SBOM)

Inventory of software components, firmware, and dependencies in the soul-listener
device. Generated per SBOM best practice: **generate during build** (not ad-hoc) to
capture exact resolved dependencies; use a standard format (SPDX or CycloneDX).

## Current status

- **No firmware yet.** soul-listener is currently hardware-only (e-ink display +
  enclosure). The SBOM will be generated from the firmware build once the MCU/driver
  board is selected and firmware is written.
- This file tracks the *planned* software stack and the exact components that will
  populate the machine-readable SBOM.

## Planned software stack

| Component | Version | License | Purpose | Notes |
| --- | --- | --- | --- | --- |
| SSD1677 driver | TBD | TBD | E-paper controller (SPI) | Hardware controller; register set per Good Display spec |
| MCU SDK/HAL | TBD | TBD | Drive SSD1677 via SPI (RES/D/C/CS/BUSY) | Chosen with MCU (Assembly 3) |
| E-paper waveform/LUT | TBD | Good Display provided | LUTs for 4-gray refresh | From Good Display sample code / spec |
| Firmware (soul-listener) | 0.0.0 | (decide) | Device logic | Own code; see repo |

## Planned SBOM format

Once firmware exists, emit a machine-readable SBOM alongside each firmware build:

- **Format:** CycloneDX (OWASP flagship; stronger for document signatures) and/or
  SPDX (Linux Foundation; stronger structured use cases). Both satisfy CISA 2026
  minimum elements.
- **Trigger:** generated during the firmware build step (Woodpecker CI), not ad-hoc.
- **Contents:** MCU SDK/HAL, SSD1677 driver, waveform/LUT files, own firmware, with
  versions + licenses.

## Open items

- [ ] Select MCU/driver board (Assembly 3 in BOM.md) — defines the SDK/HAL + driver deps
- [ ] Write firmware, then generate SBOM (CycloneDX/SPDX) during build
- [ ] Capture waveform/LUT files from Good Display sample code as a tracked dependency
