# ADR 0019: USB vendor/product identity (pid.codes 0x1209, Test PID is prototype-only)

- Status: Accepted
- Date: 2026-12-17
- Enforced by: `usb_identity.rs` (`dap/arch-tests/tests/usb_identity.rs`)

## Context

Connected to a PC the device must enumerate as "Soul Audio Listener" with a
version, and the companion app (later) matches on VID/PID. Shipping needs a real,
collision-safe USB VID/PID. pid.codes assigns PIDs under its VID `0x1209` to
open-source-hardware projects shipping under a recognized open-source license;
this repo is AGPL-3.0, which qualifies. PID `0x0001` is pid.codes's reserved Test
PID — valid for private in-house testing, but it is NOT universally unique and
must not ship on any redistributed/sold/manufactured device.

## Decision

- Use pid.codes **VID `0x1209`**.
- Use **PID `0x0001` for prototyping only** — it is the Test PID and MUST NOT
  ship. A production PID is obtained via a pid.codes PR; until then the identity's
  `ProductionReadiness` is `Prototype`, and that blocks release.
- `bcdUSB = 0x0210` (USB 2.1, WebUSB/MS-OS-2.0 ready); `bcdDevice` = semver -> BCD;
  the serial number is the STM32 96-bit UID formatted as hex (stable + globally
  unique).
- Do NOT ship ST's `0x0483`, a Microchip/FTDI VID, or the embassy
  `0xc0de:0xcafe` placeholder. A USB-IF VID (US$6,000 one-time) stays the
  documented alternative if a closed-source path is ever needed.
- The physical USB connector (micro-B on the NUCLEO dev board, USB-C on the
  production device) is a `dap_hw_spec::usb` fact, not identity — the USB
  descriptor is identical regardless of connector.

## Consequences

The identity values are pinned by `usb_identity.rs`, so a change is a deliberate,
test-breaking act. Shipping the Test PID is impossible without flipping
`production_readiness()` to `Assigned`, which the gate forces to coincide with a
real PID. Because the connector lives in `dap-hw-spec` and identity names no
connector, a micro-B -> USB-C change touches no identity logic. The escape hatch
is explicit: assign a production PID (pid.codes PR) and update the constant, which
the gate then requires the posture to match.
