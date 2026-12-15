//! Dev-only storage benchmark (feature `bench`). Times a reference-file read with
//! `embassy_time::Instant` and logs the numbers over RTT via `obs`.
//!
//! Timing note: `embassy_time::Instant` (not DWT CYCCNT) — SD reads are I/O-bound
//! (ms-scale), so this resolution is ample, and it needs no `DWT->LAR` unlock (a raw
//! register write that would break `#![forbid(unsafe_code)]`).
//!
//! It reads the LARGEST regular file on the card (so the number is meaningful — the
//! App's track 0 is often a tiny config file), capped at [`BENCH_CAP`], via the raw
//! `VolumeManager` — the same reads `SdSource` issues. Raw bytes only, no decode, so
//! it never touches the decoder scratch (keeping clear of the init-once scratch
//! caveat). Seek latency is deferred (it needs `embedded_io::SeekFrom`); the host
//! e2e covers seek.

use dap_core::obs;
use embassy_time::Instant;
use embedded_sdmmc::{Mode, VolumeIdx};

use crate::{render_8_3, DevVolumeMgr};

/// Bound the measured transfer so the bench stays quick even on a multi-MB file at
/// the slow init clock. 256 KiB amortizes the per-command overhead for a stable number.
const BENCH_CAP: usize = 256 * 1024;

/// Read up to [`BENCH_CAP`] of the largest file on the card, timing TTFB + throughput.
pub fn run(vm: &'static DevVolumeMgr, spi_hz: u32) {
    obs::info!("[bench] storage read, spi={=u32} Hz", spi_hz);
    let Ok(volume) = vm.open_raw_volume(VolumeIdx(0)) else {
        obs::error!("[bench] no FAT volume");
        return;
    };
    let Ok(root) = vm.open_root_dir(volume) else {
        obs::error!("[bench] no root dir");
        let _ = vm.close_volume(volume);
        return;
    };

    // Largest regular file -> its 8.3 name in a buffer (the DirEntry borrow ends with
    // the closure, so capture the name as bytes, same as `list_and_pick_first`).
    let mut name_buf = [0u8; 12];
    let mut name_len = 0usize;
    let mut best_size = 0u32;
    let _ = vm.iterate_dir(root, |e| {
        if !e.attributes.is_directory() && !e.attributes.is_volume() && e.size > best_size {
            best_size = e.size;
            name_len = render_8_3(&e.name, &mut name_buf);
        }
        core::ops::ControlFlow::Continue(())
    });
    let name = match core::str::from_utf8(&name_buf[..name_len]) {
        Ok(n) if name_len > 0 => n,
        _ => {
            obs::error!("[bench] no readable file");
            let _ = vm.close_dir(root);
            let _ = vm.close_volume(volume);
            return;
        }
    };
    obs::info!("[bench] file '{=str}' {=u32} B", name, best_size);

    let Ok(file) = vm.open_file_in_dir(root, name, Mode::ReadOnly) else {
        obs::error!("[bench] open file failed");
        let _ = vm.close_dir(root);
        let _ = vm.close_volume(volume);
        return;
    };

    let mut buf = [0u8; 512];
    // Time-to-first-byte: the first block read.
    let t0 = Instant::now();
    let first = vm.read(file, &mut buf).unwrap_or(0);
    let ttfb_us = t0.elapsed().as_micros();
    obs::info!("[bench] TTFB {=u64} us ({=usize} B)", ttfb_us, first);

    // On-hardware byte-exact confirmation: the file's first bytes read at the run clock,
    // stable across reboots (deterministic full byte-exactness is covered on the host).
    let head = first.min(16);
    obs::info!(
        "[bench] first {=usize} bytes: {=[u8]:02x}",
        head,
        &buf[..head]
    );

    // Sustained read, capped at BENCH_CAP.
    let t1 = Instant::now();
    let mut total = first;
    while total < BENCH_CAP {
        let n = vm.read(file, &mut buf).unwrap_or(0);
        if n == 0 {
            break;
        }
        total += n;
    }
    let us = t1.elapsed().as_micros().max(1);
    // KiB/s with integer math: bytes * 1_000_000 us/s / elapsed_us / 1024.
    let kib_per_s = (total as u64).saturating_mul(1_000_000) / us / 1024;
    obs::info!(
        "[bench] read {=usize} B in {=u64} us -> {=u64} KiB/s",
        total,
        us,
        kib_per_s
    );

    let _ = vm.close_file(file);
    let _ = vm.close_dir(root);
    let _ = vm.close_volume(volume);
}
