//! Host-testable USB Mass Storage core: Bulk-Only Transport (BOT) + the minimal
//! SCSI transparent command set, as pure logic.
//!
//! `no_std`, no `unsafe`, no alloc, no USB/SD/embassy: the board (`board-h7a3`)
//! owns the bulk endpoints and the SD `BlockDevice` and pumps bytes through this
//! core; the host tests + golden assertions pin the exact descriptor/command
//! bytes (the same pattern as `dap_core::identity`). See
//! `docs/superpowers/specs/2026-12-17-sd-over-usb-msc-design.md` (#102).
//!
//! BOT flow: the host sends a 31-byte **CBW** on bulk-OUT; the device runs the
//! SCSI command (an optional data phase on bulk-IN/OUT); the device returns a
//! 13-byte **CSW**. One LUN. Fixed 512-byte logical blocks.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

/// Logical block size in bytes (fixed for SD/FAT).
pub const BLOCK_SIZE: u32 = 512;
/// Command Block Wrapper length.
pub const CBW_LEN: usize = 31;
/// Command Status Wrapper length.
pub const CSW_LEN: usize = 13;

const CBW_SIGNATURE: u32 = 0x4342_5355; // 'U''S''B''C' little-endian
const CSW_SIGNATURE: u32 = 0x5342_5355; // 'U''S''B''S' little-endian

/// Data-transfer direction a CBW declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Device → host (bulk-IN).
    In,
    /// Host → device (bulk-OUT).
    Out,
    /// No data phase.
    None,
}

/// A parsed Command Block Wrapper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cbw {
    pub tag: u32,
    pub data_transfer_len: u32,
    pub direction: Direction,
    pub lun: u8,
    pub cb_len: u8,
    pub cb: [u8; 16],
}

impl Cbw {
    /// Parse a 31-byte CBW. Returns `None` if the length is wrong, the signature
    /// is invalid, or `bCBWCBLength` is out of range (a "not valid" CBW the BOT
    /// spec says to stall + fail).
    pub fn parse(buf: &[u8]) -> Option<Cbw> {
        if buf.len() != CBW_LEN {
            return None;
        }
        if u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) != CBW_SIGNATURE {
            return None;
        }
        let tag = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let data_transfer_len = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let flags = buf[12];
        let lun = buf[13] & 0x0F;
        let cb_len = buf[14] & 0x1F;
        if cb_len == 0 || cb_len > 16 {
            return None;
        }
        let mut cb = [0u8; 16];
        cb.copy_from_slice(&buf[15..31]);
        let direction = if data_transfer_len == 0 {
            Direction::None
        } else if flags & 0x80 != 0 {
            Direction::In
        } else {
            Direction::Out
        };
        Some(Cbw {
            tag,
            data_transfer_len,
            direction,
            lun,
            cb_len,
            cb,
        })
    }

    /// The SCSI operation code (first CDB byte).
    pub fn opcode(&self) -> u8 {
        self.cb[0]
    }
}

/// Command Status Wrapper status byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CswStatus {
    Passed = 0x00,
    Failed = 0x01,
    PhaseError = 0x02,
}

/// Write a 13-byte CSW into `out` (which must be at least [`CSW_LEN`]).
pub fn write_csw(tag: u32, data_residue: u32, status: CswStatus, out: &mut [u8]) {
    out[0..4].copy_from_slice(&CSW_SIGNATURE.to_le_bytes());
    out[4..8].copy_from_slice(&tag.to_le_bytes());
    out[8..12].copy_from_slice(&data_residue.to_le_bytes());
    out[12] = status as u8;
}

/// What the board must do for a dispatched command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action<'a> {
    /// Send these bytes on bulk-IN (truncate to the host's `data_transfer_len`),
    /// then a CSW with `Passed`.
    DataIn(&'a [u8]),
    /// Read `blocks` logical blocks from the medium starting at `lba` and send
    /// them on bulk-IN, then a CSW (`Passed` on SD success, else `Failed`).
    Read { lba: u32, blocks: u32 },
    /// Receive `blocks` logical blocks on bulk-OUT and write them to the medium
    /// at `lba`, then a CSW.
    Write { lba: u32, blocks: u32 },
    /// No data phase; send a CSW with this status.
    NoData(CswStatus),
}

/// SCSI fixed-format sense (key + ASC/ASCQ) returned by REQUEST SENSE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sense {
    key: u8,
    asc: u8,
    ascq: u8,
}

impl Sense {
    const NO_SENSE: Sense = Sense {
        key: 0x00,
        asc: 0x00,
        ascq: 0x00,
    };
    /// Illegal request / invalid command operation code.
    const ILLEGAL_REQUEST: Sense = Sense {
        key: 0x05,
        asc: 0x20,
        ascq: 0x00,
    };
}

// SCSI operation codes (minimal set + safe-eject).
const OP_TEST_UNIT_READY: u8 = 0x00;
const OP_REQUEST_SENSE: u8 = 0x03;
const OP_INQUIRY: u8 = 0x12;
const OP_MODE_SENSE_6: u8 = 0x1A;
const OP_START_STOP_UNIT: u8 = 0x1B;
const OP_PREVENT_ALLOW_REMOVAL: u8 = 0x1E;
const OP_READ_FORMAT_CAPACITIES: u8 = 0x23;
const OP_READ_CAPACITY_10: u8 = 0x25;
const OP_READ_10: u8 = 0x28;
const OP_WRITE_10: u8 = 0x2A;
const OP_SYNCHRONIZE_CACHE_10: u8 = 0x35;

/// The SCSI target: one removable direct-access block device of `block_count`
/// 512-byte blocks. Holds the pending sense (for REQUEST SENSE) and a small
/// response buffer the data-in commands render into.
pub struct Scsi {
    block_count: u32,
    read_only: bool,
    sense: Sense,
    resp: [u8; 64],
}

impl Scsi {
    /// Create a writable target over a medium of `block_count` 512-byte blocks.
    pub fn new(block_count: u32) -> Self {
        Self {
            block_count,
            read_only: false,
            sense: Sense::NO_SENSE,
            resp: [0u8; 64],
        }
    }

    /// Create a **read-only** target: MODE SENSE reports write-protected, so the
    /// host mounts the medium read-only and does not attempt writes (Phase 1a).
    pub fn new_read_only(block_count: u32) -> Self {
        Self {
            read_only: true,
            ..Self::new(block_count)
        }
    }

    /// Current medium capacity in 512-byte blocks.
    pub fn block_count(&self) -> u32 {
        self.block_count
    }

    /// Dispatch one CBW to an [`Action`]. Borrows `self` mutably because data-in
    /// commands render into the internal response buffer and some commands update
    /// the pending sense.
    pub fn dispatch(&mut self, cbw: &Cbw) -> Action<'_> {
        match cbw.opcode() {
            OP_TEST_UNIT_READY => Action::NoData(CswStatus::Passed),

            OP_INQUIRY => {
                let n = self.build_inquiry();
                Action::DataIn(&self.resp[..n])
            }

            OP_READ_FORMAT_CAPACITIES => {
                let n = self.build_read_format_capacities();
                Action::DataIn(&self.resp[..n])
            }

            OP_READ_CAPACITY_10 => {
                let n = self.build_read_capacity();
                Action::DataIn(&self.resp[..n])
            }

            OP_REQUEST_SENSE => {
                let n = self.build_request_sense();
                // REQUEST SENSE clears the pending sense (it has been reported).
                self.sense = Sense::NO_SENSE;
                Action::DataIn(&self.resp[..n])
            }

            OP_MODE_SENSE_6 => {
                let n = self.build_mode_sense_6();
                Action::DataIn(&self.resp[..n])
            }

            OP_READ_10 => {
                let (lba, blocks) = rw10_lba_blocks(&cbw.cb);
                Action::Read { lba, blocks }
            }

            OP_WRITE_10 => {
                let (lba, blocks) = rw10_lba_blocks(&cbw.cb);
                Action::Write { lba, blocks }
            }

            // No medium state to change here; acknowledge so the host can mount /
            // flush / safe-eject cleanly.
            OP_PREVENT_ALLOW_REMOVAL | OP_SYNCHRONIZE_CACHE_10 | OP_START_STOP_UNIT => {
                Action::NoData(CswStatus::Passed)
            }

            _ => {
                // Unknown command: record the sense so the host's follow-up
                // REQUEST SENSE explains the failure, and fail the command.
                self.sense = Sense::ILLEGAL_REQUEST;
                Action::NoData(CswStatus::Failed)
            }
        }
    }

    /// Standard INQUIRY data (36 bytes).
    fn build_inquiry(&mut self) -> usize {
        let r = &mut self.resp;
        r[..36].fill(0);
        r[0] = 0x00; // peripheral qualifier 000b + device type 00h (direct-access block)
        r[1] = 0x80; // RMB=1 (removable medium)
        r[2] = 0x04; // version = SPC-2
        r[3] = 0x02; // response data format = 2
        r[4] = 31; // additional length (36 - 5)
        r[8..16].copy_from_slice(b"SoulAud "); // T10 vendor id (8)
        r[16..32].copy_from_slice(b"Listener SD     "); // product id (16)
        r[32..36].copy_from_slice(b"0001"); // product revision (4)
        36
    }

    /// READ CAPACITY(10) data (8 bytes): last LBA + block length, both big-endian.
    fn build_read_capacity(&mut self) -> usize {
        let last_lba = self.block_count.saturating_sub(1);
        let r = &mut self.resp;
        r[0..4].copy_from_slice(&last_lba.to_be_bytes());
        r[4..8].copy_from_slice(&BLOCK_SIZE.to_be_bytes());
        8
    }

    /// READ FORMAT CAPACITIES data: a 4-byte Capacity List Header + one 8-byte
    /// Current/Maximum Capacity Descriptor (Windows sends this during init). 12
    /// bytes total; the host asks for more and accepts the short response.
    fn build_read_format_capacities(&mut self) -> usize {
        let blocks = self.block_count;
        let r = &mut self.resp;
        r[..12].fill(0);
        r[3] = 8; // capacity list length = one 8-byte descriptor
        r[4..8].copy_from_slice(&blocks.to_be_bytes()); // number of blocks
        r[8] = 0x02; // descriptor type = formatted media
                     // block length, 24-bit big-endian = 512.
        r[9] = (BLOCK_SIZE >> 16) as u8;
        r[10] = (BLOCK_SIZE >> 8) as u8;
        r[11] = BLOCK_SIZE as u8;
        12
    }

    /// Fixed-format REQUEST SENSE data (18 bytes).
    fn build_request_sense(&mut self) -> usize {
        let s = self.sense;
        let r = &mut self.resp;
        r[..18].fill(0);
        r[0] = 0x70; // response code = current error, fixed format
        r[2] = s.key & 0x0F; // sense key
        r[7] = 10; // additional sense length (18 - 8)
        r[12] = s.asc;
        r[13] = s.ascq;
        18
    }

    /// MODE SENSE(6) data: a 4-byte mode parameter header, no block descriptor,
    /// no pages. Device-specific param bit7 (write-protect) = 0 ⇒ writable.
    fn build_mode_sense_6(&mut self) -> usize {
        let r = &mut self.resp;
        r[0] = 3; // mode data length (bytes after this one)
        r[1] = 0; // medium type
        r[2] = if self.read_only { 0x80 } else { 0x00 }; // device-specific: WP bit
        r[3] = 0; // block descriptor length
        4
    }
}

/// Parse the LBA (bytes 2..6, big-endian) and transfer length (bytes 7..9,
/// big-endian) of a READ(10)/WRITE(10) CDB.
fn rw10_lba_blocks(cb: &[u8; 16]) -> (u32, u32) {
    let lba = u32::from_be_bytes([cb[2], cb[3], cb[4], cb[5]]);
    let blocks = u16::from_be_bytes([cb[7], cb[8]]) as u32;
    (lba, blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a 31-byte CBW for tests.
    fn cbw(tag: u32, data_len: u32, dir_in: bool, cdb: &[u8]) -> [u8; CBW_LEN] {
        let mut b = [0u8; CBW_LEN];
        b[0..4].copy_from_slice(&CBW_SIGNATURE.to_le_bytes());
        b[4..8].copy_from_slice(&tag.to_le_bytes());
        b[8..12].copy_from_slice(&data_len.to_le_bytes());
        b[12] = if dir_in { 0x80 } else { 0x00 };
        b[13] = 0; // lun 0
        b[14] = cdb.len() as u8;
        b[15..15 + cdb.len()].copy_from_slice(cdb);
        b
    }

    #[test]
    fn cbw_parses_a_valid_wrapper() {
        let raw = cbw(0xDEAD_BEEF, 36, true, &[OP_INQUIRY, 0, 0, 0, 36, 0]);
        let c = Cbw::parse(&raw).expect("valid CBW");
        assert_eq!(c.tag, 0xDEAD_BEEF);
        assert_eq!(c.data_transfer_len, 36);
        assert_eq!(c.direction, Direction::In);
        assert_eq!(c.lun, 0);
        assert_eq!(c.opcode(), OP_INQUIRY);
    }

    #[test]
    fn cbw_rejects_bad_signature_length_and_cblen() {
        let mut raw = cbw(1, 0, false, &[OP_TEST_UNIT_READY]);
        assert!(Cbw::parse(&raw).is_some());
        raw[0] ^= 0xFF; // corrupt signature
        assert!(Cbw::parse(&raw).is_none());
        assert!(Cbw::parse(&raw[..30]).is_none()); // wrong length
        let mut zerocb = cbw(1, 0, false, &[OP_TEST_UNIT_READY]);
        zerocb[14] = 0; // cb_len 0 is invalid
        assert!(Cbw::parse(&zerocb).is_none());
    }

    #[test]
    fn cbw_zero_length_transfer_is_direction_none() {
        let raw = cbw(1, 0, true, &[OP_TEST_UNIT_READY]); // flags-in ignored when len 0
        assert_eq!(Cbw::parse(&raw).unwrap().direction, Direction::None);
    }

    #[test]
    fn csw_is_written_little_endian() {
        let mut out = [0u8; CSW_LEN];
        write_csw(0xA1B2_C3D4, 7, CswStatus::Passed, &mut out);
        assert_eq!(&out[0..4], b"USBS"); // dCSWSignature 53425355h, little-endian
        assert_eq!(&out[4..8], &0xA1B2_C3D4u32.to_le_bytes());
        assert_eq!(&out[8..12], &7u32.to_le_bytes());
        assert_eq!(out[12], 0x00);
    }

    #[test]
    fn test_unit_ready_passes() {
        let mut s = Scsi::new(1000);
        let c = Cbw::parse(&cbw(1, 0, false, &[OP_TEST_UNIT_READY])).unwrap();
        assert_eq!(s.dispatch(&c), Action::NoData(CswStatus::Passed));
    }

    #[test]
    fn inquiry_golden() {
        let mut s = Scsi::new(1000);
        let c = Cbw::parse(&cbw(1, 36, true, &[OP_INQUIRY, 0, 0, 0, 36, 0])).unwrap();
        match s.dispatch(&c) {
            Action::DataIn(d) => {
                assert_eq!(d.len(), 36);
                assert_eq!(d[0], 0x00); // direct-access block device
                assert_eq!(d[1], 0x80); // removable
                assert_eq!(d[4], 31); // additional length
                assert_eq!(&d[8..16], b"SoulAud ");
                assert_eq!(&d[16..32], b"Listener SD     ");
                assert_eq!(&d[32..36], b"0001");
            }
            other => panic!("expected DataIn, got {other:?}"),
        }
    }

    #[test]
    fn read_capacity_reports_last_lba_and_512() {
        let mut s = Scsi::new(0x0010_0000); // 1,048,576 blocks = 512 MiB
        let c = Cbw::parse(&cbw(
            1,
            8,
            true,
            &[OP_READ_CAPACITY_10, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        ))
        .unwrap();
        match s.dispatch(&c) {
            Action::DataIn(d) => {
                assert_eq!(d.len(), 8);
                assert_eq!(
                    u32::from_be_bytes([d[0], d[1], d[2], d[3]]),
                    0x0010_0000 - 1
                );
                assert_eq!(u32::from_be_bytes([d[4], d[5], d[6], d[7]]), 512);
            }
            other => panic!("expected DataIn, got {other:?}"),
        }
    }

    #[test]
    fn read_format_capacities_reports_blocks_and_512() {
        let mut s = Scsi::new(0x0010_0000);
        let cdb = [OP_READ_FORMAT_CAPACITIES, 0, 0, 0, 0, 0, 0, 0, 252u8, 0];
        let c = Cbw::parse(&cbw(1, 252, true, &cdb)).unwrap();
        match s.dispatch(&c) {
            Action::DataIn(d) => {
                assert_eq!(d.len(), 12);
                assert_eq!(d[3], 8); // capacity list length (one descriptor)
                assert_eq!(u32::from_be_bytes([d[4], d[5], d[6], d[7]]), 0x0010_0000);
                assert_eq!(d[8], 0x02); // formatted media
                assert_eq!([d[9], d[10], d[11]], [0x00, 0x02, 0x00]); // block len 512
            }
            other => panic!("expected DataIn, got {other:?}"),
        }
    }

    #[test]
    fn read10_and_write10_parse_lba_and_count_big_endian() {
        let mut s = Scsi::new(1_000_000);
        // READ(10): LBA = 0x0001_0002, transfer length = 8 blocks.
        let read = [OP_READ_10, 0, 0x00, 0x01, 0x00, 0x02, 0, 0x00, 0x08, 0];
        let c = Cbw::parse(&cbw(1, 8 * 512, true, &read)).unwrap();
        assert_eq!(
            s.dispatch(&c),
            Action::Read {
                lba: 0x0001_0002,
                blocks: 8
            }
        );
        // WRITE(10): LBA = 1, 1 block.
        let write = [OP_WRITE_10, 0, 0, 0, 0, 1, 0, 0, 1, 0];
        let c = Cbw::parse(&cbw(2, 512, false, &write)).unwrap();
        assert_eq!(s.dispatch(&c), Action::Write { lba: 1, blocks: 1 });
    }

    #[test]
    fn unknown_opcode_fails_then_request_sense_reports_illegal_request() {
        let mut s = Scsi::new(1000);
        let bad = Cbw::parse(&cbw(1, 0, false, &[0xFF])).unwrap();
        assert_eq!(s.dispatch(&bad), Action::NoData(CswStatus::Failed));
        // The host now asks why: REQUEST SENSE must report ILLEGAL REQUEST (0x05)
        // with ASC 0x20 (invalid command operation code), then clear.
        let rs = Cbw::parse(&cbw(2, 18, true, &[OP_REQUEST_SENSE, 0, 0, 0, 18, 0])).unwrap();
        match s.dispatch(&rs) {
            Action::DataIn(d) => {
                assert_eq!(d[0], 0x70);
                assert_eq!(d[2] & 0x0F, 0x05); // ILLEGAL REQUEST
                assert_eq!(d[12], 0x20); // ASC: invalid command op code
                assert_eq!(d[7], 10); // additional sense length
            }
            other => panic!("expected DataIn, got {other:?}"),
        }
        // Sense was cleared: a second REQUEST SENSE reports NO SENSE.
        let rs2 = Cbw::parse(&cbw(3, 18, true, &[OP_REQUEST_SENSE, 0, 0, 0, 18, 0])).unwrap();
        if let Action::DataIn(d) = s.dispatch(&rs2) {
            assert_eq!(d[2] & 0x0F, 0x00);
            assert_eq!(d[12], 0x00);
        } else {
            panic!("expected DataIn");
        }
    }

    #[test]
    fn mode_sense_6_header_is_writable() {
        let mut s = Scsi::new(1000);
        let c = Cbw::parse(&cbw(1, 4, true, &[OP_MODE_SENSE_6, 0, 0, 0, 4, 0])).unwrap();
        if let Action::DataIn(d) = s.dispatch(&c) {
            assert_eq!(d.len(), 4);
            assert_eq!(d[0], 3); // mode data length
            assert_eq!(d[2] & 0x80, 0x00); // WP bit clear ⇒ writable
        } else {
            panic!("expected DataIn");
        }
    }

    #[test]
    fn mode_sense_6_read_only_sets_wp() {
        let mut s = Scsi::new_read_only(1000);
        let c = Cbw::parse(&cbw(1, 4, true, &[OP_MODE_SENSE_6, 0, 0, 0, 4, 0])).unwrap();
        if let Action::DataIn(d) = s.dispatch(&c) {
            assert_eq!(d[2] & 0x80, 0x80); // WP bit set ⇒ read-only
        } else {
            panic!("expected DataIn");
        }
    }

    #[test]
    fn safe_eject_commands_are_acknowledged() {
        let mut s = Scsi::new(1000);
        for op in [
            OP_PREVENT_ALLOW_REMOVAL,
            OP_SYNCHRONIZE_CACHE_10,
            OP_START_STOP_UNIT,
        ] {
            let c = Cbw::parse(&cbw(1, 0, false, &[op, 0, 0, 0, 0, 0])).unwrap();
            assert_eq!(s.dispatch(&c), Action::NoData(CswStatus::Passed));
        }
    }
}
