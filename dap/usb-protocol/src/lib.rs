//! Host-testable Soul Audio device vendor USB protocol: the wire contract the
//! device (the `board-h7a3` firmware) and the host (the Soul Audio Player) both
//! speak over the USB vendor interface.
//!
//! Pure logic: command codes plus fixed little-endian response layouts with
//! byte-exact encode/decode, golden-tested like `dap_core::identity`. `no_std`,
//! no `unsafe`, no alloc, no USB: each side owns its own transport.
//!
//! Transport (owned by each side, not here): the host issues a USB **vendor
//! control-IN** request addressed to the **interface** (recipient = Interface,
//! `wIndex` = the vendor interface number) whose `bRequest` is a [`Command`]
//! code; the device answers with that command's response bytes in the data
//! stage. The responses are small and fixed, so control transfers suffice and no
//! bulk endpoint is needed; larger streams (a firmware image, a library import)
//! get their own bulk channel in a later phase.
//!
//! The command codes deliberately start at `0x10`, clear of the firmware's
//! device-level MS-OS 2.0 (`0x01`) and WebUSB (`0x02`) vendor request codes, so
//! the two never alias on the shared vendor-request space.
//!
//! Forward compatibility: the host reads [`Command::ProtocolVersion`] and gates
//! features on it; unknown [`Model`] bytes decode to [`Model::Unknown`] rather
//! than failing, so an older host still reads a newer device's identity.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

/// The protocol version the device implements. The host reads it
/// ([`Command::ProtocolVersion`]) and gates features on it. Bump this on any
/// incompatible change to a response layout or command meaning.
pub const PROTOCOL_VERSION: u16 = 1;

/// Vendor control-request codes: the USB `bRequest` byte of a vendor control-IN
/// transfer, host to device. Each maps to a fixed response type below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    /// Read [`PROTOCOL_VERSION`] (response: 2 little-endian bytes).
    ProtocolVersion = 0x10,
    /// Read device identity (response: [`DeviceInfo`]).
    DeviceInfo = 0x11,
    /// Read storage status (response: [`Storage`]).
    Storage = 0x12,
    /// Read health and diagnostics (response: [`Status`]).
    Status = 0x13,
    /// Reboot into the bootloader's DFU mode to receive a firmware update (#103).
    /// No response: the device marks its bootloader STATE and resets, so the host's
    /// transfer is expected to fail/disconnect. Triggered over the vendor channel
    /// (not a separate USB DFU interface) because a 2nd WinUSB interface breaks
    /// Windows composite enumeration.
    EnterDfu = 0x20,
}

impl Command {
    /// The command a `bRequest` byte names, or `None` if unrecognised (the device
    /// then stalls the request).
    pub const fn from_u8(value: u8) -> Option<Command> {
        match value {
            0x10 => Some(Command::ProtocolVersion),
            0x11 => Some(Command::DeviceInfo),
            0x12 => Some(Command::Storage),
            0x13 => Some(Command::Status),
            0x20 => Some(Command::EnterDfu),
            _ => None,
        }
    }

    /// The `bRequest` byte for this command.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// A response did not match the fixed layout the host expected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// Fewer bytes than the layout needs.
    TooShort,
}

/// The hardware model. The byte values are stable wire constants; new hardware
/// adds a variant, and an unrecognised byte decodes to [`Model::Unknown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Model {
    /// Unknown or unspecified hardware.
    Unknown = 0x00,
    /// The Soul Audio Listener (the NUCLEO-H7A3 dev rig and the production DAP).
    Listener = 0x01,
}

impl Model {
    /// The model a wire byte names; an unrecognised byte is [`Model::Unknown`]
    /// (forward compatible: an old host still reads a new device's other fields).
    pub const fn from_u8(value: u8) -> Model {
        match value {
            0x01 => Model::Listener,
            _ => Model::Unknown,
        }
    }

    /// The wire byte for this model.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Length of the git short-hash field: ASCII, zero-padded on the right, not
/// NUL-terminated.
pub const GIT_SHORT_LEN: usize = 12;

/// Device identity, the response to [`Command::DeviceInfo`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Protocol version the device implements (mirrors [`Command::ProtocolVersion`]).
    pub protocol_version: u16,
    /// Firmware semantic version: major.
    pub fw_major: u16,
    /// Firmware semantic version: minor.
    pub fw_minor: u16,
    /// Firmware semantic version: patch.
    pub fw_patch: u16,
    /// The firmware build had uncommitted changes (a dirty working tree).
    pub fw_dirty: bool,
    /// Hardware model.
    pub model: Model,
    /// Hardware revision byte (board-specific; 0 when unknown).
    pub hw_rev: u8,
    /// Git short hash of the firmware build: ASCII, zero-padded.
    pub git_short: [u8; GIT_SHORT_LEN],
}

impl DeviceInfo {
    /// Encoded length in bytes.
    pub const LEN: usize = 2 + 2 + 2 + 2 + 1 + 1 + 1 + GIT_SHORT_LEN;

    /// Encode to the fixed wire layout (little-endian).
    pub fn to_bytes(&self) -> [u8; Self::LEN] {
        let mut b = [0u8; Self::LEN];
        b[0..2].copy_from_slice(&self.protocol_version.to_le_bytes());
        b[2..4].copy_from_slice(&self.fw_major.to_le_bytes());
        b[4..6].copy_from_slice(&self.fw_minor.to_le_bytes());
        b[6..8].copy_from_slice(&self.fw_patch.to_le_bytes());
        b[8] = u8::from(self.fw_dirty);
        b[9] = self.model.as_u8();
        b[10] = self.hw_rev;
        b[11..11 + GIT_SHORT_LEN].copy_from_slice(&self.git_short);
        b
    }

    /// Decode from `bytes` (at least [`Self::LEN`] long; extra trailing bytes are
    /// ignored for forward compatibility).
    pub fn from_bytes(bytes: &[u8]) -> Result<DeviceInfo, DecodeError> {
        if bytes.len() < Self::LEN {
            return Err(DecodeError::TooShort);
        }
        let mut git_short = [0u8; GIT_SHORT_LEN];
        git_short.copy_from_slice(&bytes[11..11 + GIT_SHORT_LEN]);
        Ok(DeviceInfo {
            protocol_version: rd_u16(bytes, 0),
            fw_major: rd_u16(bytes, 2),
            fw_minor: rd_u16(bytes, 4),
            fw_patch: rd_u16(bytes, 6),
            fw_dirty: bytes[8] != 0,
            model: Model::from_u8(bytes[9]),
            hw_rev: bytes[10],
            git_short,
        })
    }

    /// The git short hash as a `&str`, trimmed of its zero padding. `None` if the
    /// bytes are not valid UTF-8 (they are ASCII in practice).
    pub fn git_short_str(&self) -> Option<&str> {
        let end = self
            .git_short
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(GIT_SHORT_LEN);
        core::str::from_utf8(&self.git_short[..end]).ok()
    }
}

/// Storage status, the response to [`Command::Storage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Storage {
    /// A storage medium (the SD card) is present.
    pub present: bool,
    /// Total capacity in bytes (0 when absent).
    pub total_bytes: u64,
    /// Free space in bytes (0 when absent).
    pub free_bytes: u64,
}

impl Storage {
    /// Encoded length in bytes.
    pub const LEN: usize = 1 + 8 + 8;

    /// Sentinel for [`Storage::free_bytes`] when the device cannot cheaply
    /// determine free space. The host then shows "used: unknown" rather than a
    /// wrong number.
    pub const FREE_UNKNOWN: u64 = u64::MAX;

    /// Free space in bytes, or `None` when the device reported it unknown
    /// ([`Storage::FREE_UNKNOWN`]).
    pub fn free(&self) -> Option<u64> {
        if self.free_bytes == Self::FREE_UNKNOWN {
            None
        } else {
            Some(self.free_bytes)
        }
    }

    /// Used space in bytes, or `None` when free space is unknown. Saturating, so
    /// it never underflows even if a device reports free greater than total.
    pub fn used(&self) -> Option<u64> {
        self.free().map(|f| self.total_bytes.saturating_sub(f))
    }

    /// Encode to the fixed wire layout (little-endian).
    pub fn to_bytes(&self) -> [u8; Self::LEN] {
        let mut b = [0u8; Self::LEN];
        b[0] = u8::from(self.present);
        b[1..9].copy_from_slice(&self.total_bytes.to_le_bytes());
        b[9..17].copy_from_slice(&self.free_bytes.to_le_bytes());
        b
    }

    /// Decode from `bytes` (at least [`Self::LEN`] long).
    pub fn from_bytes(bytes: &[u8]) -> Result<Storage, DecodeError> {
        if bytes.len() < Self::LEN {
            return Err(DecodeError::TooShort);
        }
        Ok(Storage {
            present: bytes[0] != 0,
            total_bytes: rd_u64(bytes, 1),
            free_bytes: rd_u64(bytes, 9),
        })
    }
}

/// Health and diagnostics, the response to [`Command::Status`]. A 32-bit flag
/// field on the wire (unused bits reserved zero, for forward-compatible growth).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Status {
    /// An SD card is physically present.
    pub sd_present: bool,
    /// The firmware has the FAT filesystem mounted.
    pub sd_mounted: bool,
    /// The card is currently exported to the host as a USB mass-storage drive.
    pub usb_mass_storage_active: bool,
    /// The firmware hit a filesystem error (mount or read failure).
    pub filesystem_error: bool,
}

impl Status {
    /// Encoded length in bytes.
    pub const LEN: usize = 4;

    const SD_PRESENT: u32 = 1 << 0;
    const SD_MOUNTED: u32 = 1 << 1;
    const USB_MASS_STORAGE_ACTIVE: u32 = 1 << 2;
    const FILESYSTEM_ERROR: u32 = 1 << 3;

    /// Pack the flags into the 32-bit wire field.
    pub fn to_bits(&self) -> u32 {
        let mut bits = 0;
        if self.sd_present {
            bits |= Self::SD_PRESENT;
        }
        if self.sd_mounted {
            bits |= Self::SD_MOUNTED;
        }
        if self.usb_mass_storage_active {
            bits |= Self::USB_MASS_STORAGE_ACTIVE;
        }
        if self.filesystem_error {
            bits |= Self::FILESYSTEM_ERROR;
        }
        bits
    }

    /// Unpack the flags from the 32-bit wire field (reserved bits ignored).
    pub fn from_bits(bits: u32) -> Status {
        Status {
            sd_present: bits & Self::SD_PRESENT != 0,
            sd_mounted: bits & Self::SD_MOUNTED != 0,
            usb_mass_storage_active: bits & Self::USB_MASS_STORAGE_ACTIVE != 0,
            filesystem_error: bits & Self::FILESYSTEM_ERROR != 0,
        }
    }

    /// Encode to the fixed wire layout (little-endian).
    pub fn to_bytes(&self) -> [u8; Self::LEN] {
        self.to_bits().to_le_bytes()
    }

    /// Decode from `bytes` (at least [`Self::LEN`] long).
    pub fn from_bytes(bytes: &[u8]) -> Result<Status, DecodeError> {
        if bytes.len() < Self::LEN {
            return Err(DecodeError::TooShort);
        }
        Ok(Status::from_bits(rd_u32(bytes, 0)))
    }
}

/// Encode the [`Command::ProtocolVersion`] response (the 2 little-endian bytes of
/// [`PROTOCOL_VERSION`]).
pub fn protocol_version_bytes() -> [u8; 2] {
    PROTOCOL_VERSION.to_le_bytes()
}

/// Decode a [`Command::ProtocolVersion`] response.
pub fn decode_protocol_version(bytes: &[u8]) -> Result<u16, DecodeError> {
    if bytes.len() < 2 {
        return Err(DecodeError::TooShort);
    }
    Ok(rd_u16(bytes, 0))
}

// --- little-endian readers (indices pre-checked by every caller) ---

fn rd_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn rd_u32(b: &[u8], off: usize) -> u32 {
    let mut a = [0u8; 4];
    a.copy_from_slice(&b[off..off + 4]);
    u32::from_le_bytes(a)
}

fn rd_u64(b: &[u8], off: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[off..off + 8]);
    u64::from_le_bytes(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_codes_round_trip_and_reject_unknown() {
        for cmd in [
            Command::ProtocolVersion,
            Command::DeviceInfo,
            Command::Storage,
            Command::Status,
        ] {
            assert_eq!(Command::from_u8(cmd.as_u8()), Some(cmd));
        }
        assert_eq!(Command::from_u8(0x00), None);
        assert_eq!(Command::from_u8(0xFF), None);
    }

    #[test]
    fn model_decodes_unknown_bytes_as_unknown() {
        assert_eq!(Model::from_u8(0x01), Model::Listener);
        assert_eq!(Model::from_u8(0x00), Model::Unknown);
        assert_eq!(Model::from_u8(0x42), Model::Unknown);
        assert_eq!(Model::Listener.as_u8(), 0x01);
    }

    #[test]
    fn device_info_is_byte_exact() {
        let info = DeviceInfo {
            protocol_version: 1,
            fw_major: 0,
            fw_minor: 2,
            fw_patch: 3,
            fw_dirty: true,
            model: Model::Listener,
            hw_rev: 0,
            git_short: *b"abc1234\0\0\0\0\0",
        };
        let bytes = info.to_bytes();
        assert_eq!(bytes.len(), DeviceInfo::LEN);
        assert_eq!(
            bytes,
            [
                0x01, 0x00, // protocol_version = 1
                0x00, 0x00, // fw_major = 0
                0x02, 0x00, // fw_minor = 2
                0x03, 0x00, // fw_patch = 3
                0x01, // fw_dirty = true
                0x01, // model = Listener
                0x00, // hw_rev = 0
                b'a', b'b', b'c', b'1', b'2', b'3', b'4', 0, 0, 0, 0, 0, // git_short
            ]
        );
        assert_eq!(DeviceInfo::from_bytes(&bytes), Ok(info));
        assert_eq!(info.git_short_str(), Some("abc1234"));
    }

    #[test]
    fn storage_round_trips_and_computes_used() {
        let s = Storage {
            present: true,
            total_bytes: 256_000_000_000,
            free_bytes: 100_000_000_000,
        };
        assert_eq!(Storage::from_bytes(&s.to_bytes()), Ok(s));
        assert_eq!(s.used(), Some(156_000_000_000));
        // Free greater than total never underflows.
        let bogus = Storage {
            present: true,
            total_bytes: 1,
            free_bytes: 9,
        };
        assert_eq!(bogus.used(), Some(0));
        let absent = Storage {
            present: false,
            total_bytes: 0,
            free_bytes: 0,
        };
        assert_eq!(Storage::from_bytes(&absent.to_bytes()), Ok(absent));
    }

    #[test]
    fn storage_free_unknown_sentinel() {
        let unknown = Storage {
            present: true,
            total_bytes: 100,
            free_bytes: Storage::FREE_UNKNOWN,
        };
        assert_eq!(unknown.free(), None);
        assert_eq!(unknown.used(), None);
        assert_eq!(Storage::from_bytes(&unknown.to_bytes()), Ok(unknown));
        let known = Storage {
            present: true,
            total_bytes: 100,
            free_bytes: 30,
        };
        assert_eq!(known.free(), Some(30));
        assert_eq!(known.used(), Some(70));
    }

    #[test]
    fn status_flags_round_trip() {
        let s = Status {
            sd_present: true,
            sd_mounted: true,
            usb_mass_storage_active: false,
            filesystem_error: false,
        };
        assert_eq!(s.to_bits(), 0b0011);
        assert_eq!(Status::from_bytes(&s.to_bytes()), Ok(s));
        // Reserved high bits are ignored on decode.
        assert!(Status::from_bits(0xFFFF_FFFF).sd_present);
        assert_eq!(Status::default(), Status::from_bits(0));
    }

    #[test]
    fn protocol_version_helpers_agree() {
        assert_eq!(decode_protocol_version(&protocol_version_bytes()), Ok(1));
        assert_eq!(decode_protocol_version(&[]), Err(DecodeError::TooShort));
    }

    #[test]
    fn short_buffers_are_rejected() {
        assert_eq!(
            DeviceInfo::from_bytes(&[0u8; DeviceInfo::LEN - 1]),
            Err(DecodeError::TooShort)
        );
        assert_eq!(
            Storage::from_bytes(&[0u8; Storage::LEN - 1]),
            Err(DecodeError::TooShort)
        );
        assert_eq!(
            Status::from_bytes(&[0u8; Status::LEN - 1]),
            Err(DecodeError::TooShort)
        );
    }
}
