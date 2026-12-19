//! Logical device identity + build-time firmware version.
//!
//! Pure data + pure functions: `no_std`, no `unsafe`, no embassy, no board or
//! USB-connector knowledge. The board (`board-h7a3`) consumes these to build an
//! `embassy_usb::Config` and to write `device.json`; the host tests + golden
//! gates (`dap-arch-tests`) assert the values.

/// The firmware version: crate semver plus git provenance embedded at build time
/// (see `build.rs`). Git fields are `Option` so a non-git build still works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirmwareVersion {
    pub semver: &'static str,
    pub git_sha: Option<&'static str>,
    pub git_dirty: bool,
    pub git_describe: Option<&'static str>,
    pub build_timestamp: Option<&'static str>,
}

impl FirmwareVersion {
    /// This build's version, read from the env the `build.rs` emitted.
    pub fn current() -> Self {
        Self {
            semver: env!("CARGO_PKG_VERSION"),
            git_sha: option_env!("VERGEN_GIT_SHA"),
            git_dirty: matches!(option_env!("VERGEN_GIT_DIRTY"), Some("true")),
            git_describe: option_env!("VERGEN_GIT_DESCRIBE"),
            build_timestamp: option_env!("VERGEN_BUILD_TIMESTAMP"),
        }
    }
}

/// Write `"{semver}"`, then `"+g{sha}"` if a SHA is present, then `".dirty"` when
/// the tree was dirty — the `+build`-metadata semver form, composed host-side.
pub fn write_full_version(
    v: &FirmwareVersion,
    out: &mut impl core::fmt::Write,
) -> core::fmt::Result {
    out.write_str(v.semver)?;
    if let Some(sha) = v.git_sha {
        out.write_str("+g")?;
        out.write_str(sha)?;
    }
    if v.git_dirty {
        out.write_str(".dirty")?;
    }
    Ok(())
}

/// pid.codes vendor ID for OSHW projects under a recognized open-source license
/// (this repo is AGPL-3.0, which qualifies). See `docs/adr/0019`.
pub const VID: u16 = 0x1209;

/// The pid.codes reserved **Test PID** — the single source for the sentinel that
/// marks an un-shippable prototype (used by [`PID`] and [`production_readiness`]).
pub const TEST_PID: u16 = 0x0001;

/// The device PID. Currently the pid.codes **Test PID** ([`TEST_PID`]): reserved
/// for private in-house testing, NOT universally unique, and it MUST NOT ship on
/// any redistributed/sold/manufactured device. A production PID requires a
/// pid.codes PR (ADR 0019). While this stays the Test PID, [`production_readiness`]
/// reads `Prototype`; `usb_identity.rs` pins that invariant (`PID == TEST_PID`
/// iff `Prototype`), so assigning a production PID without flipping the posture —
/// or vice versa — fails the test.
pub const PID: u16 = TEST_PID;

/// USB `iProduct` string — what the device enumerates as.
pub const PRODUCT: &str = "Soul Audio Listener";
/// USB `iManufacturer` string.
pub const MANUFACTURER: &str = "Soul Audio";

/// `bcdUSB` = USB 2.1 — enables the BOS descriptor WebUSB / Microsoft-OS-2.0
/// descriptors require.
pub const BCD_USB: u16 = 0x0210;

/// Pack a `major.minor` semver into a USB `bcdDevice` (BCD): `(1,0) -> 0x0100`,
/// `(0,1) -> 0x0001`. Each component is one BCD byte (two decimal digits, `00..=99`).
/// A component above 99 has no two-digit BCD representation and is **saturated to
/// 99** (`0x99`) rather than silently producing a non-decimal nibble (e.g. `100`
/// would otherwise pack to `0xA0`). Device release numbers are not expected to
/// exceed 99; the saturation is pinned by `usb_identity.rs`.
pub const fn bcd_device_from_semver(major: u8, minor: u8) -> u16 {
    let maj = if major > 99 { 99 } else { major };
    let min = if minor > 99 { 99 } else { minor };
    let maj_bcd = ((maj / 10) << 4) | (maj % 10);
    let min_bcd = ((min / 10) << 4) | (min % 10);
    ((maj_bcd as u16) << 8) | (min_bcd as u16)
}

/// This build's `bcdDevice`, derived from the crate's major.minor (cargo sets
/// `CARGO_PKG_VERSION_MAJOR`/`_MINOR`). A malformed value falls back to 0 rather
/// than panicking.
pub fn bcd_device_current() -> u16 {
    let major = env!("CARGO_PKG_VERSION_MAJOR").parse::<u8>().unwrap_or(0);
    let minor = env!("CARGO_PKG_VERSION_MINOR").parse::<u8>().unwrap_or(0);
    bcd_device_from_semver(major, minor)
}

/// This build's semver as `(major, minor, patch)`, parsed from the cargo env (the
/// same source [`bcd_device_current`] reads). A malformed component falls back to
/// 0 rather than panicking. Unlike `bcdDevice`, this carries the full patch and a
/// wider range, for the device-info the player reads over the vendor protocol.
pub fn semver_triple() -> (u16, u16, u16) {
    let parse = |s: &str| s.parse::<u16>().unwrap_or(0);
    (
        parse(env!("CARGO_PKG_VERSION_MAJOR")),
        parse(env!("CARGO_PKG_VERSION_MINOR")),
        parse(env!("CARGO_PKG_VERSION_PATCH")),
    )
}

/// Bytes in the STM32 device UID (96-bit = 12 bytes).
pub const UID_BYTES: usize = 12;
/// Serial length in chars: two uppercase-hex chars per UID byte.
pub const SERIAL_LEN: usize = UID_BYTES * 2;
// Pin the coupling so a change to one side can't silently truncate the serial.
const _: () = assert!(SERIAL_LEN == UID_BYTES * 2);

/// Format the STM32 96-bit device UID as [`SERIAL_LEN`] uppercase hex chars — a
/// stable, globally-unique serial. The board reads the UID (e.g.
/// `embassy_stm32::uid::uid()`) and passes the bytes; identity stays
/// board-agnostic.
pub fn serial_from_uid(uid: &[u8; UID_BYTES]) -> heapless::String<SERIAL_LEN> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    // Build the exact-length byte array (infallible), then push it once. The
    // const-assert above guarantees `buf` fills the String to capacity exactly,
    // so there is no truncation path to swallow.
    let mut buf = [0u8; SERIAL_LEN];
    let mut i = 0;
    while i < UID_BYTES {
        buf[i * 2] = HEX[(uid[i] >> 4) as usize];
        buf[i * 2 + 1] = HEX[(uid[i] & 0x0F) as usize];
        i += 1;
    }
    let mut s = heapless::String::<SERIAL_LEN>::new();
    // `buf` is ASCII hex by construction: from_utf8 and push_str both succeed.
    if let Ok(text) = core::str::from_utf8(&buf) {
        let _ = s.push_str(text);
    }
    s
}

/// Whether the identity is shippable. `Prototype` names the thing that unblocks
/// release — mirroring `dap_hw_spec::licensing`'s "every declined item names what
/// stops it coming back". Enforced by `usb_identity.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductionReadiness {
    /// Not shippable: `blocks_release` says what has to happen first.
    Prototype { blocks_release: &'static str },
    /// A real, collision-safe PID has been assigned.
    Assigned,
}

/// Today the PID is the pid.codes Test PID, so the identity is a prototype.
pub fn production_readiness() -> ProductionReadiness {
    if PID == TEST_PID {
        ProductionReadiness::Prototype {
            blocks_release: "PID 0x0001 is the pid.codes Test PID; obtain a production PID via a \
                 pid.codes PR before release (ADR 0019)",
        }
    } else {
        ProductionReadiness::Assigned
    }
}

/// The USB device-descriptor identity field values. `board-h7a3` maps this to an
/// `embassy_usb::Config` in the hardware session (the one mechanical consumer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbIdentity {
    pub vid: u16,
    pub pid: u16,
    pub product: &'static str,
    pub manufacturer: &'static str,
    pub bcd_usb: u16,
    pub bcd_device: u16,
    pub serial: heapless::String<SERIAL_LEN>,
}

impl UsbIdentity {
    /// Build from the module constants plus a runtime `bcd_device` + `serial`.
    pub fn new(bcd_device: u16, serial: heapless::String<SERIAL_LEN>) -> Self {
        Self {
            vid: VID,
            pid: PID,
            product: PRODUCT,
            manufacturer: MANUFACTURER,
            bcd_usb: BCD_USB,
            bcd_device,
            serial,
        }
    }
}

/// FAT root filename for the identity file. The **content is JSON**; the name is
/// 8.3 `DEVICE.JSN` (not `device.json`) because `embedded-sdmmc` 0.10 writes only
/// 8.3 short names — a 4-char `.json` extension is rejected (`NameTooLong`) and
/// the crate has no long-filename *write* support. Renaming to `device.json`
/// awaits an LFN-write path (tracked with the storage follow-ups). Pinned 8.3 by
/// `usb_identity.rs`.
pub const DEVICE_JSON_PATH: &str = "DEVICE.JSN";
/// device.json schema version; bump on any field-shape change (the golden in
/// `usb_identity.rs` pins the shape, so a change there is a deliberate act).
pub const DEVICE_FILE_SCHEMA: u32 = 1;
/// Guaranteed on-card budget for device identity files (device.json + headroom
/// for a future VERSION file). The generated JSON must fit well inside this.
pub const DEVICE_FILE_RESERVE_BYTES: u32 = 4096;
/// The stack buffer size callers (the board, the tests) use to render
/// `device.json`. One source of truth: it must exceed the generated JSON with
/// comfortable headroom for future fields and must itself fit inside the on-card
/// reserve. Both are asserted (compile-time below + the `usb_identity.rs`
/// golden-fits gate). ~322 B today → 1 KiB leaves ample room.
pub const DEVICE_JSON_BUF: usize = 1024;
const _: () = assert!(
    DEVICE_JSON_BUF as u32 <= DEVICE_FILE_RESERVE_BYTES,
    "the device.json render buffer must fit inside the on-card reserve",
);

/// A generator failure. Only one case today: the output buffer is too small.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityError {
    Capacity,
}

/// Write `s` as a JSON string literal — surrounding quotes plus escaping of `"`,
/// `\`, and control chars — so *any* field value produces valid JSON. This
/// matters because some emitted fields are semi-external (e.g. `git describe`
/// output can contain a tag with odd characters), not just the controlled
/// product/manufacturer constants.
fn write_json_str(f: &mut core::fmt::Formatter<'_>, s: &str) -> core::fmt::Result {
    use core::fmt::Write;
    f.write_char('"')?;
    for c in s.chars() {
        match c {
            '"' => f.write_str("\\\"")?,
            '\\' => f.write_str("\\\\")?,
            '\n' => f.write_str("\\n")?,
            '\r' => f.write_str("\\r")?,
            '\t' => f.write_str("\\t")?,
            c if (c as u32) < 0x20 => write!(f, "\\u{:04x}", c as u32)?,
            c => f.write_char(c)?,
        }
    }
    f.write_char('"')
}

/// A `&str` rendered as an escaped JSON string literal.
struct JsonStr<'a>(&'a str);
impl core::fmt::Display for JsonStr<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write_json_str(f, self.0)
    }
}

/// An `Option<&str>` rendered as an escaped JSON string, or the `null` literal.
struct JsonOpt<'a>(Option<&'a str>);
impl core::fmt::Display for JsonOpt<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.0 {
            Some(s) => write_json_str(f, s),
            None => f.write_str("null"),
        }
    }
}

/// Generate `device.json` into `out` (hand-rolled; no serde/alloc). Deterministic
/// field order so the bytes are golden-testable. Every string field value is
/// JSON-escaped (via [`JsonStr`]/[`JsonOpt`]), so any input is valid JSON; absent
/// `git_*`/`build_timestamp` emit the `null` literal. Returns `Err(Capacity)` if
/// `out` is too small — on error `out` is left holding a partial prefix and must
/// not be used.
pub fn device_json<const N: usize>(
    id: &UsbIdentity,
    ver: &FirmwareVersion,
    out: &mut heapless::String<N>,
) -> Result<(), IdentityError> {
    use core::fmt::Write;
    write!(
        out,
        "{{\"schema\":{schema},\
          \"product\":{product},\
          \"manufacturer\":{manufacturer},\
          \"firmware\":{semver},\
          \"git_sha\":{git_sha},\
          \"git_dirty\":{git_dirty},\
          \"git_describe\":{git_describe},\
          \"build_timestamp\":{build_timestamp},\
          \"vid\":\"0x{vid:04X}\",\
          \"pid\":\"0x{pid:04X}\",\
          \"bcd_usb\":\"0x{bcd_usb:04X}\",\
          \"bcd_device\":\"0x{bcd_device:04X}\",\
          \"serial\":{serial}}}",
        schema = DEVICE_FILE_SCHEMA,
        product = JsonStr(id.product),
        manufacturer = JsonStr(id.manufacturer),
        semver = JsonStr(ver.semver),
        git_sha = JsonOpt(ver.git_sha),
        git_dirty = ver.git_dirty,
        git_describe = JsonOpt(ver.git_describe),
        build_timestamp = JsonOpt(ver.build_timestamp),
        vid = id.vid,
        pid = id.pid,
        bcd_usb = id.bcd_usb,
        bcd_device = id.bcd_device,
        serial = JsonStr(id.serial.as_str()),
    )
    .map_err(|_| IdentityError::Capacity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_version_is_the_crate_semver() {
        assert_eq!(FirmwareVersion::current().semver, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn semver_triple_feeds_the_same_bcd_device() {
        let (major, minor, _patch) = semver_triple();
        assert_eq!(
            bcd_device_current(),
            bcd_device_from_semver(major as u8, minor as u8)
        );
    }

    #[test]
    fn full_version_composes_semver_sha_and_dirty() {
        let v = FirmwareVersion {
            semver: "0.1.0",
            git_sha: Some("9f3a2c1"),
            git_dirty: true,
            git_describe: Some("v0.1.0-0-g9f3a2c1"),
            build_timestamp: Some("2026-12-17T00:00:00.000000000Z"),
        };
        let mut s = heapless::String::<64>::new();
        write_full_version(&v, &mut s).unwrap();
        assert_eq!(s.as_str(), "0.1.0+g9f3a2c1.dirty");
    }

    #[test]
    fn full_version_without_git_is_just_semver() {
        let v = FirmwareVersion {
            semver: "0.1.0",
            git_sha: None,
            git_dirty: false,
            git_describe: None,
            build_timestamp: None,
        };
        let mut s = heapless::String::<64>::new();
        write_full_version(&v, &mut s).unwrap();
        assert_eq!(s.as_str(), "0.1.0");
    }

    #[test]
    fn full_version_sha_without_dirty() {
        let v = FirmwareVersion {
            semver: "0.1.0",
            git_sha: Some("9f3a2c1"),
            git_dirty: false,
            git_describe: None,
            build_timestamp: None,
        };
        let mut s = heapless::String::<64>::new();
        write_full_version(&v, &mut s).unwrap();
        assert_eq!(s.as_str(), "0.1.0+g9f3a2c1");
    }

    #[test]
    fn full_version_dirty_without_sha_appends_dirty_only() {
        let v = FirmwareVersion {
            semver: "0.1.0",
            git_sha: None,
            git_dirty: true,
            git_describe: None,
            build_timestamp: None,
        };
        let mut s = heapless::String::<64>::new();
        write_full_version(&v, &mut s).unwrap();
        assert_eq!(s.as_str(), "0.1.0.dirty");
    }

    #[test]
    fn bcd_device_packs_semver_as_bcd() {
        assert_eq!(bcd_device_from_semver(1, 0), 0x0100);
        assert_eq!(bcd_device_from_semver(0, 1), 0x0001);
        assert_eq!(bcd_device_from_semver(2, 3), 0x0203);
        assert_eq!(bcd_device_from_semver(12, 34), 0x1234);
        assert_eq!(bcd_device_from_semver(99, 99), 0x9999);
    }

    #[test]
    fn bcd_device_saturates_components_above_99() {
        // 100 has no two-digit BCD form: saturate to 99 (0x99) rather than the
        // old garbage 0xA0. Pins the robustness fix.
        assert_eq!(bcd_device_from_semver(0, 100), 0x0099);
        assert_eq!(bcd_device_from_semver(100, 0), 0x9900);
        assert_eq!(bcd_device_from_semver(255, 255), 0x9999);
    }

    #[test]
    fn serial_from_uid_is_deterministic_uppercase_hex() {
        let uid = [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0x00, 0x11, 0x22, 0x33,
        ];
        let s = serial_from_uid(&uid);
        assert_eq!(s.as_str(), "0123456789ABCDEF00112233");
        assert_eq!(s.len(), 24);
        assert_eq!(serial_from_uid(&uid), s); // deterministic
    }

    #[test]
    fn test_pid_is_flagged_as_prototype_that_blocks_release() {
        match production_readiness() {
            ProductionReadiness::Prototype { blocks_release } => {
                assert!(
                    !blocks_release.is_empty(),
                    "a prototype must name what unblocks release"
                );
            }
            ProductionReadiness::Assigned => {
                panic!("PID 0x0001 is the pid.codes Test PID; it must read as Prototype")
            }
        }
    }

    fn fixture() -> (UsbIdentity, FirmwareVersion) {
        let id = UsbIdentity::new(
            bcd_device_from_semver(0, 1),
            serial_from_uid(&[
                0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0x00, 0x11, 0x22, 0x33,
            ]),
        );
        let ver = FirmwareVersion {
            semver: "0.1.0",
            git_sha: Some("9f3a2c1"),
            git_dirty: false,
            git_describe: Some("v0.1.0-0-g9f3a2c1"),
            build_timestamp: Some("2026-12-17T00:00:00.000000000Z"),
        };
        (id, ver)
    }

    #[test]
    fn device_json_has_the_identity_and_version_fields() {
        let (id, ver) = fixture();
        let mut s = heapless::String::<DEVICE_JSON_BUF>::new();
        device_json(&id, &ver, &mut s).unwrap();
        let j = s.as_str();
        assert!(j.contains("\"schema\":1"));
        assert!(j.contains("\"product\":\"Soul Audio Listener\""));
        assert!(j.contains("\"firmware\":\"0.1.0\""));
        assert!(j.contains("\"git_sha\":\"9f3a2c1\""));
        assert!(j.contains("\"vid\":\"0x1209\""));
        assert!(j.contains("\"pid\":\"0x0001\""));
        assert!(j.contains("\"serial\":\"0123456789ABCDEF00112233\""));
        assert!(j.contains("\"bcd_device\":\"0x0001\""));
    }

    #[test]
    fn device_json_fits_the_board_buffer_and_the_reserve() {
        let (id, ver) = fixture();
        // Render into the SAME buffer size the board uses — so this test exercises
        // the real on-device capacity, not a larger one that would hide overflow.
        let mut s = heapless::String::<DEVICE_JSON_BUF>::new();
        device_json(&id, &ver, &mut s).unwrap();
        assert!(
            s.len() < DEVICE_JSON_BUF / 2,
            "device.json ({} B) should sit well inside the {} B board buffer",
            s.len(),
            DEVICE_JSON_BUF
        );
        // And the board buffer is itself within the on-card reserve (also a
        // compile-time assert at the const, restated here for the failure message).
        assert!((DEVICE_JSON_BUF as u32) <= DEVICE_FILE_RESERVE_BYTES);
    }

    #[test]
    fn device_json_errors_rather_than_truncates_when_too_small() {
        let (id, ver) = fixture();
        let mut s = heapless::String::<16>::new();
        assert_eq!(device_json(&id, &ver, &mut s), Err(IdentityError::Capacity));
    }
}
