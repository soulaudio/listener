# SD Storage Quality Harness Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Raise SPI3 off its 400 kHz init speed to a conservative, hardware-verified clock (the ~10–20× storage win), and build the measurement + regression-guard + e2e harness around it.

**Architecture:** The dominant lever is a missing post-`acquire()` SPI re-clock, reached via `SdCard::spi(|dev| dev.bus_mut().set_config(&cfg))` **before** the card moves into the `VolumeManager`, with a verify-at-run-clock read and fall-back to the init clock. Measurement is a hardware-free `CountingBlockDevice` read-amplification proxy (host, CI-guarded) plus an on-hardware throughput bench timed with `embassy_time::Instant` (not DWT — see Global Constraints) and logged via `obs`. The read buffer and multi-block reads are deliberately untouched (no-ops through embedded-sdmmc's single-block cache).

**Tech Stack:** Rust (2021, `no_std` firmware), embedded-sdmmc 0.10, embassy-stm32 0.6 (`Spi::set_config`), embedded-hal-bus 0.3 (`ExclusiveDevice::bus_mut`), embassy-time, the `obs` facade, probe-rs 0.32 (flash + RTT), soul-audio-core `testdata` fixtures.

## Global Constraints

- All firmware crates stay `#![forbid(unsafe_code)]` and `no_std` (`storage-fat32`, `dap-hw-spec`, `board-h7a3`). No allocation on the audio path.
- **Timing uses `embassy_time::Instant`, NOT DWT CYCCNT** (a plan-level refinement of the spec's §6 suggestion): enabling DWT on the STM32H7 M7 can require a `DWT->LAR` unlock that is a raw register write — incompatible with `#![forbid(unsafe_code)]`. SD reads are I/O-bound (ms-scale), so `embassy_time::Instant` resolution is more than adequate. Note this deviation in the bench's doc comment.
- The re-clock target lives ONLY in `dap_hw_spec::devboard` (ADR 0007 — dev-board wiring facts in one declared place). Default `SD_SPI_RUN_HZ = 8_000_000` (conservative for jumper wiring).
- All firmware logging goes through `dap_core::obs::{info,warn,error}!` (ADR 0017). The bench is new firmware code, so it must use `obs`.
- `dap/` is its own Cargo workspace — run cargo from `D:/dev/soulaudio/listener/dap`.
- Multi-block reads and oversized `CAP` are OUT OF SCOPE (spec §2 non-goals).
- Before finishing any task, run `cargo fmt --all` then `cargo fmt --all -- --check` (the pre-commit hook enforces fmt).

---

### Task 1: `CountingBlockDevice` + read-amplification perf budget (host)

**Files:**
- Create: `dap/storage-fat32/tests/read_amplification.rs`

**Interfaces:**
- Consumes: `embedded_sdmmc::{Block, BlockCount, BlockDevice, BlockIdx}`, `storage_fat32::SdStorage`, `dap_core::ports::Storage`.
- Produces: `CountingBlockDevice<D>` (test-local) — wraps a `BlockDevice`, counts `read()` calls and total blocks; a measured read-amplification budget assertion.

- [ ] **Step 1: Write the failing test**

Create `dap/storage-fat32/tests/read_amplification.rs`. It reuses the SAME RamDisk/FAT32 fixture shape as `tests/fat32.rs` (copy the `RamDisk`, `DummyTime`, `make_fat32_image`, `PART_START_LBA`, `big_bytes` helpers verbatim from that file — the two test binaries don't share code), then wraps the RamDisk in a counter:

```rust
use core::cell::Cell;

use dap_core::ports::Storage;
use embedded_io::Read;
use embedded_sdmmc::{Block, BlockCount, BlockDevice, BlockIdx, VolumeIdx};
use storage_fat32::SdStorage;

// --- paste RamDisk, RamError, DummyTime, PART_START_LBA, big_bytes,
// --- make_fat32_image VERBATIM from tests/fat32.rs here ---

/// Wraps a BlockDevice and counts device-interface reads — the storage-systems
/// "read amplification" metric. `read` is `&self`, so counters are `Cell`.
struct CountingBlockDevice<D> {
    inner: D,
    reads: Cell<u32>,
    blocks: Cell<u32>,
}
impl<D: BlockDevice> CountingBlockDevice<D> {
    fn new(inner: D) -> Self {
        Self { inner, reads: Cell::new(0), blocks: Cell::new(0) }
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
        if n == 0 { break; }
        out.extend_from_slice(&buf[..n]);
    }
    out
}

#[test]
fn read_amplification_is_single_block_and_within_budget() {
    // AUDIO.BIN is `big_bytes()` (5000 B ~= 10 sectors) written by make_fat32_image.
    let dev = CountingBlockDevice::new(RamDisk::new(make_fat32_image()));
    let vm: &'static embedded_sdmmc::VolumeManager<CountingBlockDevice<RamDisk>, DummyTime> =
        Box::leak(Box::new(embedded_sdmmc::VolumeManager::new(dev, DummyTime)));
    static NAMES: &[&str] = &["AUDIO.BIN"];
    let mut st = SdStorage::new(vm, VolumeIdx(0), NAMES).expect("mount");
    let mut src = st.open(0).expect("open");
    let bytes = read_all(&mut src).len();

    let reads = vm.device().reads.get();
    let blocks = vm.device().blocks.get();
    let blocks_per_call = blocks as f64 / reads as f64;
    let calls_per_kib = reads as f64 / (bytes as f64 / 1024.0);
    println!(
        "read-amplification: bytes={bytes} reads={reads} blocks={blocks} \
         blocks_per_call={blocks_per_call:.2} calls_per_KiB={calls_per_kib:.2}"
    );

    // BUDGET (embedded-sdmmc single-block BlockCache): every read is exactly one
    // block. If multi-block batching ever lands, blocks_per_call rises and this
    // budget is ratcheted up. Guards BATCHING, not clock/wiring (see spec).
    assert_eq!(blocks_per_call, 1.0, "read must stay single-block until multi-block lands");
    assert!(calls_per_kib <= 2.0 + 0.01, "calls per KiB regressed above the single-block budget");
}
```

> `VolumeManager::device()` returns `&D` (the wrapped block device). Confirm it exists in embedded-sdmmc 0.10 (`grep 'pub fn device' $(cargo registry path)/embedded-sdmmc-0.10.0/src/lib.rs`); if the accessor is named differently, use that name. If no accessor exists, keep a `&'static CountingBlockDevice` handle alongside the leaked VolumeManager and read the counters from it directly.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p storage-fat32 --test read_amplification`
Expected: FAIL to compile (`CountingBlockDevice`/fixtures not yet complete) or assertion detail wrong — iterate until it compiles and the printed numbers are real.

- [ ] **Step 3: Make it pass** — complete the pasted fixtures + the wrapper above until the test compiles and passes with `blocks_per_call == 1.0`.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test -p storage-fat32 --test read_amplification -- --nocapture`
Expected: PASS; prints `blocks_per_call=1.00 calls_per_KiB=2.00` (or lower).

- [ ] **Step 5: fmt + commit**

```bash
cd D:/dev/soulaudio/listener/dap && cargo fmt --all
cd D:/dev/soulaudio/listener
git add dap/storage-fat32/tests/read_amplification.rs
git commit -m "test(storage-fat32): read-amplification proxy + single-block perf budget"
```

---

### Task 2: on-hardware storage benchmark (baseline, behind a `bench` feature)

**Files:**
- Modify: `dap/board-h7a3/Cargo.toml` (add a `bench` feature)
- Create: `dap/board-h7a3/src/bench.rs`
- Modify: `dap/board-h7a3/src/main.rs` (`mod bench;` + a gated call after `run_doctor`)

**Interfaces:**
- Consumes: `storage_fat32::SdStorage` + `dap_core::ports::Storage`, `soul_audio_core::{BufSource, SeekSource}` (for `fill_buf`/`seek`), `embassy_time::Instant`, `dap_core::obs`.
- Produces: `pub fn run(storage: &mut DapStorage)` in `bench.rs` — logs TTFB, sustained KB/s, and seek latency via `obs`.

- [ ] **Step 1: Add the feature + module**

In `dap/board-h7a3/Cargo.toml`, add under `[features]`:
```toml
# Dev-only storage benchmark: after the boot doctor, time a reference-track read
# and log throughput/TTFB/seek over RTT. Not part of a shipped boot.
bench = []
```

Create `dap/board-h7a3/src/bench.rs`:
```rust
//! Dev-only storage benchmark (feature `bench`). Times a reference-track read with
//! `embassy_time::Instant` and logs the numbers over RTT via `obs`.
//!
//! Timing note: `embassy_time::Instant` (not DWT CYCCNT) — SD reads are I/O-bound
//! (ms-scale), so this resolution is ample, and it needs no `DWT->LAR` unlock
//! (which would be a raw register write, breaking `#![forbid(unsafe_code)]`).

use dap_core::obs;
use dap_core::ports::Storage;
use embassy_time::Instant;
use soul_audio_core::{BufSource, SeekSource};

use crate::DapStorage;

/// Read `track` end to end, timing time-to-first-byte and sustained throughput;
/// then time a mid-file seek. Logs the active SPI clock (passed in) for disclosure.
pub fn run(storage: &mut DapStorage, spi_hz: u32) {
    obs::info!("[bench] storage read, spi={=u32} Hz", spi_hz);
    let mut src = match storage.open(0) {
        Ok(s) => s,
        Err(_) => {
            obs::error!("[bench] open(0) failed; skipping");
            return;
        }
    };

    // Time-to-first-byte: first fill_buf.
    let t0 = Instant::now();
    let first = src.fill_buf().map(|b| b.len()).unwrap_or(0);
    let ttfb_us = t0.elapsed().as_micros();
    obs::info!("[bench] TTFB {=u64} us ({=usize} B)", ttfb_us, first);

    // Sustained read: drain the file, counting bytes and time.
    let t1 = Instant::now();
    let mut total: u64 = first as u64;
    src.consume(first);
    loop {
        let n = match src.fill_buf() {
            Ok(b) => b.len(),
            Err(_) => {
                obs::error!("[bench] read error mid-stream");
                break;
            }
        };
        if n == 0 {
            break;
        }
        total += n as u64;
        src.consume(n);
    }
    let us = t1.elapsed().as_micros().max(1);
    // KB/s = bytes * 1000 / us (bytes/us * 1e6 / 1024 ~= *977); keep integer math.
    let kib_per_s = total.saturating_mul(1_000_000) / us / 1024;
    obs::info!("[bench] read {=u64} B in {=u64} us -> {=u64} KiB/s", total, us, kib_per_s);

    // Seek latency: seek to mid-file, read one buffer.
    drop(src);
    if let Ok(mut src2) = storage.open(0) {
        let mid = (total / 2) as i64;
        let t2 = Instant::now();
        let _ = src2.seek(soul_audio_core::SeekFrom::Start(mid as u64));
        let _ = src2.fill_buf();
        obs::info!("[bench] seek+read {=u64} us", t2.elapsed().as_micros());
    }
}
```

> `SeekFrom` path: confirm the re-export — it is `soul_audio_core::SeekFrom` (the ladder's seek type). If the type is re-exported elsewhere (e.g. `embedded_io::SeekFrom`), use the one `SeekSource::seek` accepts. `BufSource`/`SeekSource` are the traits on `Storage::Source`.

In `dap/board-h7a3/src/main.rs`: add `#[cfg(feature = "bench")] mod bench;` near the top module declarations, and after the `app.run_doctor()` block add:
```rust
    #[cfg(feature = "bench")]
    {
        // Re-open storage for the bench by rebuilding it from the same vm+names is
        // not needed — bench against the App's storage port.
        bench::run(app.player_mut().storage_mut(), dap_hw_spec::devboard::SD_SPI_INIT_HZ);
    }
```

> `SD_SPI_INIT_HZ` doesn't exist until Task 3; for THIS task (baseline), pass the literal `400_000` and leave a `// TODO(Task 3): devboard::SD_SPI_INIT_HZ` — then Task 3 swaps it. (This is the one sanctioned forward-reference; it is a literal, not a missing symbol.) `app.player_mut().storage_mut()` reaches the real `SdStorage` (accessors added in the observability work).

- [ ] **Step 2: Build with the feature (target)**

Run: `cargo build -p board-h7a3 --release --features "hardware,bench" --target thumbv7em-none-eabihf`
Expected: `Finished`.

- [ ] **Step 3: Flash + capture the baseline over RTT**

Run: `probe-rs run --chip STM32H7A3ZITxQ target/thumbv7em-none-eabihf/release/board-h7a3` (Ctrl-C after the bench lines)
Expected: RTT shows `[bench] TTFB … us`, `[bench] read … -> N KiB/s`, `[bench] seek+read … us`. At 400 kHz, KiB/s will be tens of KiB/s — the baseline to beat. Record the numbers in the commit message.

- [ ] **Step 4: fmt + commit**

```bash
cd D:/dev/soulaudio/listener/dap && cargo fmt --all
cd D:/dev/soulaudio/listener
git add dap/board-h7a3/Cargo.toml dap/board-h7a3/src/bench.rs dap/board-h7a3/src/main.rs
git commit -m "feat(board-h7a3): dev storage benchmark (feature bench) — 400kHz baseline <N> KiB/s"
```

---

### Task 3: the SPI clock ramp — declared run clock + re-clock + verify + fall-back (THE WIN)

**Files:**
- Modify: `dap/hw-spec/src/devboard.rs` (add `SD_SPI_INIT_HZ`, `SD_SPI_RUN_HZ`)
- Modify: `dap/board-h7a3/src/main.rs` (`mount_sd`: re-clock after `num_bytes`, verify, fall back; use the constants in the SPI config and the bench call)

**Interfaces:**
- Consumes: `embassy_stm32::spi::Config` (`set_config`), `embedded_hal_bus::spi::ExclusiveDevice::bus_mut`, `embedded_sdmmc::{Block, BlockIdx, BlockDevice}`.
- Produces: `dap_hw_spec::devboard::{SD_SPI_INIT_HZ, SD_SPI_RUN_HZ}`; `mount_sd` returns the vm mounted with SPI3 at the verified run clock (or init clock on verify failure).

- [ ] **Step 1: Add the declared clocks**

In `dap/hw-spec/src/devboard.rs`, after `SD_SPI3`:
```rust
/// microSD SPI clock, Hz. **Init** must stay in the SD spec's 100–400 kHz window
/// (the card identification sequence requires it). **Run** is raised after init for
/// throughput; 8 MHz is conservative for the hand-wired dupont/jumper bus (breadboard
/// SPI is unreliable much above ~8–10 MHz — see docs/hardware). Raise only after
/// re-validating on a soldered connection. The board verifies the run clock at boot
/// and falls back to the init clock if a read fails.
pub const SD_SPI_INIT_HZ: u32 = 400_000;
/// See [`SD_SPI_INIT_HZ`].
pub const SD_SPI_RUN_HZ: u32 = 8_000_000;
```

- [ ] **Step 2: Re-clock + verify + fall back in `mount_sd`**

In `dap/board-h7a3/src/main.rs`, replace `mount_sd`'s body after the `num_bytes()` success (the `Some(VOLUME_MGR.init(...))` return) so it re-clocks the card to the run speed, verifies with a raw block-0 read, and falls back on failure — all BEFORE the card moves into the `VolumeManager`:

```rust
    // Card is initialised at the init clock (num_bytes above ran the identification
    // sequence). Raise SPI to the run clock for throughput, then VERIFY the new clock
    // with a raw read (embedded-sdmmc has CRC on): a failure means the jumper wiring
    // can't sustain it, so fall back to the init clock (correct but slow) rather than
    // risk corrupt reads. Done BEFORE the card moves into the VolumeManager.
    let mut run_cfg = SpiConfig::default();
    run_cfg.frequency = Hertz(devboard::SD_SPI_RUN_HZ);
    let reclocked = sdcard
        .spi(|dev| dev.bus_mut().set_config(&run_cfg))
        .is_ok();
    let mut active_hz = devboard::SD_SPI_INIT_HZ;
    if reclocked {
        let mut probe = [embedded_sdmmc::Block::new()];
        if sdcard.read(&mut probe, embedded_sdmmc::BlockIdx(0)).is_ok() {
            active_hz = devboard::SD_SPI_RUN_HZ;
            obs::info!("[storage] SPI re-clocked to {=u32} Hz (verified)", active_hz);
        } else {
            let mut init_cfg = SpiConfig::default();
            init_cfg.frequency = Hertz(devboard::SD_SPI_INIT_HZ);
            let _ = sdcard.spi(|dev| dev.bus_mut().set_config(&init_cfg));
            obs::warn!(
                "[storage] run clock {=u32} Hz failed verify — fell back to {=u32} Hz",
                devboard::SD_SPI_RUN_HZ,
                devboard::SD_SPI_INIT_HZ
            );
        }
    } else {
        obs::warn!("[storage] SPI set_config failed; staying at init clock");
    }
    ACTIVE_SD_HZ.store(active_hz, core::sync::atomic::Ordering::Relaxed);
    Some(VOLUME_MGR.init(VolumeManager::new(sdcard, FixedTime)))
```

Add near the top-level statics in `main.rs`:
```rust
/// The SPI clock the card is actually running at after `mount_sd` (run clock if the
/// verify passed, init clock if it fell back) — so the bench can disclose the real number.
static ACTIVE_SD_HZ: core::sync::atomic::AtomicU32 =
    core::sync::atomic::AtomicU32::new(dap_hw_spec::devboard::SD_SPI_INIT_HZ);
```

Change `mount_sd`'s initial `spi_cfg.frequency = Hertz(400_000)` to `Hertz(devboard::SD_SPI_INIT_HZ)` (the SPI is built at the init clock in `main` before `mount_sd`; update that line in `main` too). And change the bench call to disclose the real clock:
```rust
    #[cfg(feature = "bench")]
    bench::run(
        app.player_mut().storage_mut(),
        ACTIVE_SD_HZ.load(core::sync::atomic::Ordering::Relaxed),
    );
```

> `sdcard` must still be in scope at the re-clock point (it is — `mount_sd` owns it until `VolumeManager::new`). `embassy_stm32::spi::Config` is already imported as `SpiConfig`. `Block::new()` zero-inits a 512 B block.

- [ ] **Step 3: Build (host unaffected, target with+without bench)**

Run: `cargo build -p dap-hw-spec` (host) → `Finished`.
Run: `cargo build -p board-h7a3 --release --features hardware --target thumbv7em-none-eabihf` → `Finished`.
Run: `cargo build -p board-h7a3 --release --features "hardware,bench" --target thumbv7em-none-eabihf` → `Finished`.

- [ ] **Step 4: Flash + verify the win on hardware**

Run: `probe-rs run --chip STM32H7A3ZITxQ target/thumbv7em-none-eabihf/release/board-h7a3` (the `bench` build)
Expected: RTT shows `[storage] SPI re-clocked to 8000000 Hz (verified)`, the boot doctor still `worst=0`, and `[bench] read … -> N KiB/s` is **~10–20× the Task 2 baseline** and above the 176 KiB/s audio floor. If instead it logs the fall-back warning, the wiring won't sustain 8 MHz — lower `SD_SPI_RUN_HZ` (e.g. 4 MHz) and re-flash. Record the new KiB/s.

- [ ] **Step 5: fmt + commit**

```bash
cd D:/dev/soulaudio/listener/dap && cargo fmt --all
cd D:/dev/soulaudio/listener
git add dap/hw-spec/src/devboard.rs dap/board-h7a3/src/main.rs
git commit -m "feat(board-h7a3): re-clock SPI3 to 8MHz after SD init (verified, falls back) — <N> KiB/s"
```

---

### Task 4: broaden the host e2e pipeline (FLAC + ALAC + WAV + seek)

**Files:**
- Modify: `dap/sim/tests/fat32_pipeline_e2e.rs` (parameterize over multiple formats + add a seek-then-decode case)

**Interfaces:**
- Consumes: the existing `RamDisk`/`make_fat32_image`-style fixture already in that file, `dap_core::audio::AudioPlayer`, `storage_fat32::SdStorage`, `dap_sim::{sac_scratch, SimSink}`, the real decoders.

- [ ] **Step 1: Write the new failing tests**

In `dap/sim/tests/fat32_pipeline_e2e.rs`, generalize the image builder to take the file bytes + name, and add tests for FLAC and ALAC alongside the existing WAV, plus a seek case. Add:

```rust
fn fixture(rel: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .join(rel),
    )
    .unwrap_or_else(|_| panic!("read fixture {rel}"))
}

/// Build a one-file FAT32 image carrying `bytes` under 8.3 name `name`.
fn image_with(name: &str, bytes: &[u8]) -> Vec<u8> {
    // (refactor make_fat32_image to call this with ("TONE.WAV", tone_wav); reuse here)
    // ... same MBR + fatfs format + create_file(name).write_all(bytes) ...
    build_single_file_image(name, bytes)
}

fn plays_through(name: &'static str, bytes: &[u8]) {
    let dev = RamDisk::new(image_with(name, bytes));
    let vm = Box::leak(Box::new(embedded_sdmmc::VolumeManager::new(dev, DummyTime)));
    let names: &'static [&'static str] = Box::leak(Box::new([name]));
    let storage = SdStorage::new(vm, VolumeIdx(0), names).expect("mount");
    let mut player: AudioPlayer<SimSink, _, _, PRELOAD> =
        AudioPlayer::new(SimSink::default(), storage, sac_scratch(), Quality::Fast);
    player.set_queue(1, 0);
    // Pump until a decoded block reaches the sink or we hit a bounded cap.
    let mut progressed = false;
    for _ in 0..64 {
        if let Ok(Progress::Made) = player.pump() {
            progressed = true;
            break;
        }
    }
    assert!(progressed, "{name} did not decode a block through the real SdStorage path");
}

#[test]
fn flac_plays_through_real_sd_storage() {
    plays_through("MUSIC.FLA", &fixture("soul-audio-core/testdata/complex.flac"));
}

#[test]
fn alac_plays_through_real_sd_storage() {
    plays_through("MUSIC.M4A", &fixture("soul-audio-core/crates/core/testdata/alac.m4a"));
}

#[test]
fn seek_then_decode_through_real_sd_storage() {
    // Open the WAV, seek partway in via the Source ladder, confirm a later decode still works.
    let bytes = fixture("soul-audio-core/testdata/complex.wav");
    let dev = RamDisk::new(image_with("MUSIC.WAV", &bytes));
    let vm = Box::leak(Box::new(embedded_sdmmc::VolumeManager::new(dev, DummyTime)));
    let names: &'static [&'static str] = Box::leak(Box::new(["MUSIC.WAV"]));
    let mut st = SdStorage::new(vm, VolumeIdx(0), names).expect("mount");
    let mut src = st.open(0).expect("open");
    use embedded_io::{Read, Seek, SeekFrom};
    let _ = src.seek(SeekFrom::Start(2048)).expect("seek");
    let mut b = [0u8; 64];
    assert!(src.read(&mut b).expect("read after seek") > 0);
}
```

> Match the ACTUAL `AudioPlayer::new`/`Progress` signatures already used at the top of this file and in `audio_headless.rs` — the snippet mirrors the existing WAV test's construction; copy that test's exact `AudioPlayer::new(...)` form and `Progress` variant (`Progress::Made` vs the real name). Keep the existing `plays_tone_wav…` test; the refactor of `make_fat32_image` into `build_single_file_image(name, bytes)` must leave it green. Confirm `complex.wav`/`complex.flac` are stereo and within the embedded-profile's decodable set (FLAC + WAV + ALAC are; they are not AAC, which ADR 0013 bans).

- [ ] **Step 2: Run to verify fail → implement the refactor → pass**

Run: `cargo test -p dap-sim --test fat32_pipeline_e2e -- --nocapture`
Expected: first FAIL (missing helpers / wrong signature), then PASS (4 tests: existing WAV + FLAC + ALAC + seek).

- [ ] **Step 3: fmt + commit**

```bash
cd D:/dev/soulaudio/listener/dap && cargo fmt --all
cd D:/dev/soulaudio/listener
git add dap/sim/tests/fat32_pipeline_e2e.rs
git commit -m "test(dap-sim): broaden FAT32->decode->sink e2e (FLAC, ALAC, seek)"
```

---

### Task 5: on-hardware byte-exact small-file check

**Files:**
- Modify: `dap/board-h7a3/src/bench.rs` (add a byte-exact read of a known small file prefix)
- Modify: `dap/board-h7a3/src/main.rs` (call it in the `bench` block)

**Interfaces:**
- Consumes: `storage_fat32::SdStorage` + the Source ladder; `dap_core::obs`.

- [ ] **Step 1: Add the check**

In `dap/board-h7a3/src/bench.rs`, add:
```rust
/// Read the first bytes of track 0 and log them, so an RTT capture can be compared
/// byte-for-byte against the known on-card file. Deterministic full byte-exactness is
/// covered on the host (fat32.rs / read_amplification.rs); this is the on-silicon spot check.
pub fn byte_exact_probe(storage: &mut DapStorage) {
    use soul_audio_core::BufSource;
    if let Ok(mut src) = storage.open(0) {
        if let Ok(head) = src.fill_buf() {
            let n = head.len().min(16);
            obs::info!("[bench] track0 first {=usize} bytes: {=[u8]:02x}", n, &head[..n]);
        }
    }
}
```

In `main.rs`'s `#[cfg(feature = "bench")]` block, after `bench::run(...)`:
```rust
        bench::byte_exact_probe(app.player_mut().storage_mut());
```

- [ ] **Step 2: Build + flash + confirm**

Run: `cargo build -p board-h7a3 --release --features "hardware,bench" --target thumbv7em-none-eabihf` → `Finished`.
Run: `probe-rs run --chip STM32H7A3ZITxQ target/thumbv7em-none-eabihf/release/board-h7a3`
Expected: RTT logs `[bench] track0 first 16 bytes: …` — a stable hex prefix across reboots (the same file reads the same bytes at the run clock), confirming read integrity at speed.

- [ ] **Step 3: fmt + commit**

```bash
cd D:/dev/soulaudio/listener/dap && cargo fmt --all
cd D:/dev/soulaudio/listener
git add dap/board-h7a3/src/bench.rs dap/board-h7a3/src/main.rs
git commit -m "feat(board-h7a3): on-hardware byte-exact track-0 prefix probe in the bench path"
```

---

## Self-Review

**Spec coverage:** clock ramp (§4.1) → Task 3; on-hw bench DWT→Instant (§4.2/§6) → Task 2 (+ disclosure in Task 3); CountingBlockDevice read-amplification (§4.3) → Task 1; perf budget (§4.4) → Task 1; host e2e FLAC/ALAC/WAV+seek (§4.5) → Task 4; on-hw byte-exact (§4.5) → Task 5; sequencing measure→clock→broaden → Task order 1-2 (measure) / 3 (clock) / 4-5 (broaden). Multi-block + buffer (non-goals) → not implemented, as intended. The one spec deviation (DWT → embassy_time) is called out in Global Constraints + the bench doc comment with rationale.

**Placeholder scan:** The "confirm the exact signature" notes (VolumeManager::device, AudioPlayer::new/Progress, SeekFrom path) are verification prompts against real existing code that the step's own code mirrors — not missing content. The single forward-reference (Task 2 passing `400_000`, swapped to the constant in Task 3) is a literal, flagged, and resolved. No "TBD/handle errors".

**Type consistency:** `CountingBlockDevice`, `SD_SPI_INIT_HZ`/`SD_SPI_RUN_HZ`, `ACTIVE_SD_HZ`, `bench::run`/`byte_exact_probe`, `DapStorage`, and the read-amplification metric names (`blocks_per_call`, `calls_per_KiB`) are used identically across tasks. `set_config`/`bus_mut`/`SdCard::spi` match the resolved dependency APIs.
