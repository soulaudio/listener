//! Host-only perf-budget test: wraps the RAM block device in a counting proxy
//! and asserts embedded-sdmmc's `VolumeManager` keeps its documented
//! single-block read pattern (one 512-byte block per `BlockDevice::read()`
//! call) through the `SdStorage`/`SdSource` adapter path. No SD hardware.

use std::cell::{Cell, RefCell};

use dap_core::ports::Storage;
use embedded_io::Read;
use embedded_sdmmc::{Block, BlockCount, BlockDevice, BlockIdx, TimeSource, Timestamp, VolumeIdx};
use storage_fat32::SdStorage;

// --- Host test infrastructure: a RAM-backed BlockDevice + a dummy clock ---
// Copied verbatim from `tests/fat32.rs` (the two test binaries don't share code).

struct RamDisk {
    data: RefCell<Vec<u8>>,
}
impl RamDisk {
    fn new(data: Vec<u8>) -> Self {
        Self {
            data: RefCell::new(data),
        }
    }
}
#[derive(Debug)]
struct RamError;
impl core::fmt::Display for RamError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "ram oob")
    }
}
impl core::error::Error for RamError {}
impl BlockDevice for RamDisk {
    type Error = RamError;
    fn read(&self, blocks: &mut [Block], start: BlockIdx) -> Result<(), RamError> {
        let d = self.data.borrow();
        for (i, blk) in blocks.iter_mut().enumerate() {
            let off = (start.0 as usize + i) * 512;
            blk.contents
                .copy_from_slice(d.get(off..off + 512).ok_or(RamError)?);
        }
        Ok(())
    }
    fn write(&self, blocks: &[Block], start: BlockIdx) -> Result<(), RamError> {
        let mut d = self.data.borrow_mut();
        for (i, blk) in blocks.iter().enumerate() {
            let off = (start.0 as usize + i) * 512;
            d.get_mut(off..off + 512)
                .ok_or(RamError)?
                .copy_from_slice(&blk.contents);
        }
        Ok(())
    }
    fn num_blocks(&self) -> Result<BlockCount, RamError> {
        Ok(BlockCount((self.data.borrow().len() / 512) as u32))
    }
}

struct DummyTime;
impl TimeSource for DummyTime {
    fn get_timestamp(&self) -> Timestamp {
        Timestamp {
            year_since_1970: 55,
            zero_indexed_month: 0,
            zero_indexed_day: 0,
            hours: 0,
            minutes: 0,
            seconds: 0,
        }
    }
}

const PART_START_LBA: u32 = 2048;

/// Big fixture file bytes (spans many sectors — exercises streaming).
fn big_bytes() -> Vec<u8> {
    (0..5000u32).map(|i| (i % 251) as u8).collect()
}

/// A partitioned (MBR, type 0x0C) FAT32 image with two root files.
fn make_fat32_image() -> Vec<u8> {
    let size = 48 * 1024 * 1024usize;
    let total_sectors = (size / 512) as u32;
    let mut buf = vec![0u8; size];

    let part_sectors = total_sectors - PART_START_LBA;
    let e = 446;
    buf[e + 4] = 0x0C; // FAT32 (LBA)
    buf[e + 8..e + 12].copy_from_slice(&PART_START_LBA.to_le_bytes());
    buf[e + 12..e + 16].copy_from_slice(&part_sectors.to_le_bytes());
    buf[510] = 0x55;
    buf[511] = 0xAA;

    let part_off = PART_START_LBA as usize * 512;
    {
        let cursor = std::io::Cursor::new(&mut buf[part_off..]);
        let opts = fatfs::FormatVolumeOptions::new().fat_type(fatfs::FatType::Fat32);
        fatfs::format_volume(fscommon::BufStream::new(cursor), opts).expect("format fat32");
    }
    {
        let cursor = std::io::Cursor::new(&mut buf[part_off..]);
        let fs = fatfs::FileSystem::new(fscommon::BufStream::new(cursor), fatfs::FsOptions::new())
            .expect("mount for write");
        let root = fs.root_dir();
        use std::io::Write;
        root.create_file("HELLO.TXT")
            .unwrap()
            .write_all(b"hello from fat32")
            .unwrap();
        root.create_file("AUDIO.BIN")
            .unwrap()
            .write_all(&big_bytes())
            .unwrap();
    }
    buf
}

/// Wraps a BlockDevice and counts device-interface reads — the storage-systems
/// "read amplification" metric. `read` is `&self`, so counters are `Cell`.
struct CountingBlockDevice<D> {
    inner: D,
    reads: Cell<u32>,
    blocks: Cell<u32>,
}
impl<D: BlockDevice> CountingBlockDevice<D> {
    fn new(inner: D) -> Self {
        Self {
            inner,
            reads: Cell::new(0),
            blocks: Cell::new(0),
        }
    }
}
impl<D: BlockDevice> BlockDevice for CountingBlockDevice<D> {
    type Error = D::Error;
    fn read(&self, blocks: &mut [Block], start: BlockIdx) -> Result<(), D::Error> {
        self.reads.set(self.reads.get() + 1);
        self.blocks.set(self.blocks.get() + blocks.len() as u32);
        self.inner.read(blocks, start)
    }
    fn write(&self, blocks: &[Block], start: BlockIdx) -> Result<(), D::Error> {
        self.inner.write(blocks, start)
    }
    fn num_blocks(&self) -> Result<BlockCount, D::Error> {
        self.inner.num_blocks()
    }
}

fn read_all<S: Read>(src: &mut S) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf = [0u8; 512];
    loop {
        let n = src.read(&mut buf).expect("read");
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
    }
    out
}

#[test]
fn read_amplification_is_single_block_and_within_budget() {
    let dev = CountingBlockDevice::new(RamDisk::new(make_fat32_image()));
    let vm: &'static embedded_sdmmc::VolumeManager<CountingBlockDevice<RamDisk>, DummyTime> =
        Box::leak(Box::new(embedded_sdmmc::VolumeManager::new(dev, DummyTime)));
    static NAMES: &[&str] = &["AUDIO.BIN"];
    let mut st = SdStorage::new(vm, VolumeIdx(0), NAMES).expect("mount");
    let mut src = st.open(0).expect("open");
    let bytes = read_all(&mut src).len();

    // embedded-sdmmc 0.10's `VolumeManager::device()` is closure-based
    // (`fn device<R, F>(&self, f: F) -> R where F: FnOnce(&mut D) -> R`), not a
    // `&D` accessor, so read the counters out through it rather than holding a
    // second handle to the device.
    let reads = vm.device(|d| d.reads.get());
    let blocks = vm.device(|d| d.blocks.get());
    let blocks_per_call = blocks as f64 / reads as f64;
    let calls_per_kib = reads as f64 / (bytes as f64 / 1024.0);
    println!(
        "read-amplification: bytes={bytes} reads={reads} blocks={blocks} \
         blocks_per_call={blocks_per_call:.2} calls_per_KiB={calls_per_kib:.2}"
    );

    // BUDGET (embedded-sdmmc single-block BlockCache): every read is exactly one
    // block. If multi-block batching ever lands, blocks_per_call rises and this
    // budget is ratcheted up. Guards BATCHING, not clock/wiring.
    assert_eq!(
        blocks_per_call, 1.0,
        "read must stay single-block until multi-block lands"
    );
    // Measured baseline for this fixture (mount + root-dir lookup + small-cluster
    // FAT-chain traversal interleaved with 512B data reads) is calls_per_KiB =
    // 4.71, well above a naive bytes/512 estimate because the FAT32 image's
    // cluster size is small relative to AUDIO.BIN, so most data blocks also incur
    // a FAT-sector lookup. Budget set with headroom over that baseline so this
    // still catches a real regression (e.g. losing the single-block cache, or
    // re-walking the FAT/root-dir per read) without being a flaky exact match.
    assert!(
        calls_per_kib <= 6.0,
        "calls per KiB regressed above the single-block budget"
    );
}
