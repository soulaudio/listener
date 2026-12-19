//! Golden + drift gates for the USB identity slice (ADR 0019). Host/std.
//!
//! Pins the identity values so a change is deliberate, forces the pid.codes Test
//! PID to read as a release-blocking prototype, golden-locks the `device.json`
//! bytes, and keeps `dap_core::identity` connector-agnostic (the micro-B -> USB-C
//! swap lives in `dap_hw_spec::usb`, never in identity).

use dap_arch_tests::adr::USB_IDENTITY;
use dap_core::identity;

#[test]
fn identity_constants_are_pinned() {
    assert_eq!(identity::VID, 0x1209, "VID changed. {}", USB_IDENTITY.see());
    assert_eq!(identity::PID, 0x0001, "PID changed. {}", USB_IDENTITY.see());
    assert_eq!(identity::PRODUCT, "Soul Audio Listener");
    assert_eq!(identity::MANUFACTURER, "Soul Audio");
    assert_eq!(
        identity::BCD_USB,
        0x0210,
        "bcdUSB must stay USB 2.1 for WebUSB. {}",
        USB_IDENTITY.see()
    );
}

#[test]
fn the_test_pid_cannot_silently_ship() {
    // The invariant: PID == Test PID  <=>  ProductionReadiness::Prototype.
    let is_test_pid = identity::PID == identity::TEST_PID;
    match identity::production_readiness() {
        identity::ProductionReadiness::Prototype { blocks_release } => {
            assert!(
                is_test_pid,
                "marked Prototype but PID is not the Test PID. {}",
                USB_IDENTITY.see()
            );
            assert!(
                blocks_release.contains("pid.codes"),
                "a prototype must name the pid.codes PR that unblocks release"
            );
        }
        identity::ProductionReadiness::Assigned => {
            assert!(
                !is_test_pid,
                "identity reads Assigned while still on the pid.codes Test PID 0x0001 — it \
                 cannot ship. {}",
                USB_IDENTITY.see()
            );
        }
    }
}

#[test]
fn bcd_device_derivation_is_correct() {
    assert_eq!(identity::bcd_device_from_semver(1, 0), 0x0100);
    assert_eq!(identity::bcd_device_from_semver(0, 1), 0x0001);
    assert_eq!(identity::bcd_device_from_semver(2, 3), 0x0203);
    assert_eq!(identity::bcd_device_from_semver(99, 99), 0x9999);
    // Components above 99 saturate to 0x99 (not the old 0xA0 garbage).
    assert_eq!(identity::bcd_device_from_semver(0, 100), 0x0099);
    assert_eq!(identity::bcd_device_from_semver(200, 0), 0x9900);
}

#[test]
fn device_json_golden() {
    let id = identity::UsbIdentity::new(
        identity::bcd_device_from_semver(0, 1),
        identity::serial_from_uid(&[
            0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0x00, 0x11, 0x22, 0x33,
        ]),
    );
    let ver = identity::FirmwareVersion {
        semver: "0.1.0",
        git_sha: Some("9f3a2c1"),
        git_dirty: false,
        git_describe: Some("v0.1.0-0-g9f3a2c1"),
        build_timestamp: Some("2026-12-17T00:00:00.000000000Z"),
    };
    let mut s = heapless::String::<{ identity::DEVICE_JSON_BUF }>::new();
    identity::device_json(&id, &ver, &mut s).unwrap();
    let expected = "{\"schema\":1,\
        \"product\":\"Soul Audio Listener\",\
        \"manufacturer\":\"Soul Audio\",\
        \"firmware\":\"0.1.0\",\
        \"git_sha\":\"9f3a2c1\",\
        \"git_dirty\":false,\
        \"git_describe\":\"v0.1.0-0-g9f3a2c1\",\
        \"build_timestamp\":\"2026-12-17T00:00:00.000000000Z\",\
        \"vid\":\"0x1209\",\
        \"pid\":\"0x0001\",\
        \"bcd_usb\":\"0x0210\",\
        \"bcd_device\":\"0x0001\",\
        \"serial\":\"0123456789ABCDEF00112233\"}";
    assert_eq!(
        s.as_str(),
        expected,
        "device.json golden drifted. {}",
        USB_IDENTITY.see()
    );
    // Must be valid JSON.
    let parsed: serde_json::Value =
        serde_json::from_str(s.as_str()).expect("device.json is valid JSON");
    assert_eq!(parsed["schema"], 1);
    assert_eq!(parsed["product"], "Soul Audio Listener");
}

#[test]
fn identity_stays_connector_agnostic() {
    // The identity source names no connector/board/embassy concept in CODE — the
    // micro-B -> USB-C swap must live in dap-hw-spec, never here. Doc comments may
    // still *mention* the consumer (e.g. "the board builds an embassy_usb::Config"),
    // so strip `//`-prefixed lines before scanning — the same `code_only` idiom
    // `firmware_layering.rs` uses, for the same reason (prose is not a dependency).
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/src/identity.rs"
    ))
    .expect("identity.rs readable");
    let code: String = raw
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for forbidden in ["embassy", "UsbConnector", "MicroB", "TypeC", "usb_otg"] {
        assert!(
            !code.contains(forbidden),
            "dap_core::identity names `{forbidden}` in code — the USB connector is a \
             dap-hw-spec fact, not identity. {}",
            USB_IDENTITY.see()
        );
    }
    // And the connector IS declared in hw-spec (so the swap has a home).
    assert_eq!(
        dap_hw_spec::usb::DEVBOARD_USB_CONNECTOR,
        dap_hw_spec::usb::UsbConnector::MicroB
    );
    assert_eq!(
        dap_hw_spec::usb::PRODUCTION_USB_CONNECTOR,
        dap_hw_spec::usb::UsbConnector::TypeC
    );
}

/// The realistic field condition — a from-scratch / no-git build — emits `null`
/// for the git fields. That path is never exercised by the golden (which uses
/// `Some`), so pin it: the output must still be valid JSON with JSON `null`s.
#[test]
fn device_json_is_valid_json_without_git_provenance() {
    let id = identity::UsbIdentity::new(
        identity::bcd_device_from_semver(0, 1),
        identity::serial_from_uid(&[0u8; 12]),
    );
    let ver = identity::FirmwareVersion {
        semver: "0.1.0",
        git_sha: None,
        git_dirty: false,
        git_describe: None,
        build_timestamp: None,
    };
    let mut s = heapless::String::<{ identity::DEVICE_JSON_BUF }>::new();
    identity::device_json(&id, &ver, &mut s).unwrap();
    let parsed: serde_json::Value =
        serde_json::from_str(s.as_str()).expect("no-git device.json must be valid JSON");
    assert!(parsed["git_sha"].is_null(), "absent sha must be JSON null");
    assert!(parsed["git_describe"].is_null());
    assert!(parsed["build_timestamp"].is_null());
    assert_eq!(parsed["firmware"], "0.1.0");
}

/// A field value containing JSON-special characters must be escaped, not break
/// the document. `git describe` is semi-external (tag text), so this is a real
/// input class, not a hypothetical.
#[test]
fn device_json_escapes_special_characters() {
    let id = identity::UsbIdentity::new(
        identity::bcd_device_from_semver(0, 1),
        identity::serial_from_uid(&[0u8; 12]),
    );
    let nasty = "v0.1\"x\\y\tz\n"; // quote, backslash, tab, newline
    let ver = identity::FirmwareVersion {
        semver: "0.1.0",
        git_sha: Some("9f3a2c1"),
        git_dirty: false,
        git_describe: Some(nasty),
        build_timestamp: None,
    };
    let mut s = heapless::String::<{ identity::DEVICE_JSON_BUF }>::new();
    identity::device_json(&id, &ver, &mut s).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(s.as_str())
        .expect("device.json with special chars must still be valid JSON");
    // And the value round-trips exactly through the escaping.
    assert_eq!(parsed["git_describe"], nasty);
}

/// The USB string descriptors (`iProduct`/`iManufacturer`) and the JSON must stay
/// well-formed: ASCII, no JSON-special chars, and within a sane USB string length
/// (the descriptor caps at 126 UTF-16 units — assert a conservative 64).
#[test]
fn identity_strings_are_ascii_json_safe_and_bounded() {
    for (name, s) in [
        ("PRODUCT", identity::PRODUCT),
        ("MANUFACTURER", identity::MANUFACTURER),
    ] {
        assert!(
            s.is_ascii(),
            "{name} must be ASCII for the USB string descriptor"
        );
        assert!(
            !s.is_empty() && s.len() <= 64,
            "{name} must be 1..=64 chars (USB string descriptor bound)"
        );
        assert!(
            !s.contains(['"', '\\']) && !s.contains(|c: char| (c as u32) < 0x20),
            "{name} must contain no JSON-special or control chars. {}",
            USB_IDENTITY.see()
        );
    }
}

/// The on-card filename must stay FAT 8.3-legal (the whole point of `DEVICE.JSON`
/// over a long name), and the schema version is pinned so a field-shape change is
/// forced to bump it (the golden pins the shape; this pins the number).
#[test]
fn device_file_path_is_8_3_and_schema_is_pinned() {
    let (base, ext) = identity::DEVICE_JSON_PATH
        .split_once('.')
        .expect("DEVICE_JSON_PATH must be NAME.EXT");
    assert!(
        (1..=8).contains(&base.len()) && (1..=3).contains(&ext.len()),
        "DEVICE_JSON_PATH {:?} is not 8.3-legal",
        identity::DEVICE_JSON_PATH
    );
    assert!(
        identity::DEVICE_JSON_PATH
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '.'),
        "DEVICE_JSON_PATH must be uppercase 8.3 (no lowercase/space/LFN). {}",
        USB_IDENTITY.see()
    );
    assert_eq!(
        identity::DEVICE_FILE_SCHEMA,
        1,
        "device.json schema changed — bump deliberately and update the golden. {}",
        USB_IDENTITY.see()
    );
}

/// The serial is exactly the hex of the 96-bit UID: `UID_BYTES * 2` chars, all
/// uppercase hex. Pins the length coupling and the alphabet.
#[test]
fn serial_is_full_width_uppercase_hex() {
    let serial = identity::serial_from_uid(&[0xAB; identity::UID_BYTES]);
    assert_eq!(serial.len(), identity::SERIAL_LEN);
    assert_eq!(identity::SERIAL_LEN, identity::UID_BYTES * 2);
    assert!(
        serial
            .chars()
            .all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c)),
        "serial must be uppercase hex, got {serial:?}"
    );
    assert_eq!(serial.as_str(), "ABABABABABABABABABABABAB");
}
