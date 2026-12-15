# SD/FAT32 Storage Quality Harness — Design

- Status: Draft (awaiting review)
- Date: 2026-12-15
- Scope: `dap/` firmware storage slice (`storage-fat32` adapter, `board-h7a3`, `dap-sim`, `dap-arch-tests`)
- Builds on: the obs/doctor observability (ADR 0017/0018) and the dev-board pin profile (ADR 0007), just landed.

## 1. Why — and what the research reframed

The storage read path reads audio off a microSD card over SPI via `embedded-sdmmc`
(`VolumeManager`/`File` over an `embedded-hal` SPI `BlockDevice`). The goal is to make
it fast enough for real-time audio, prove it, guard it against regression, and test it
end-to-end. Web research (cited §9) reframed the work substantially:

- **The SPI clock is stuck at 400 kHz — the SD *init* speed — because the post-init
  re-clock was never wired in.** `embedded-sdmmc` deliberately never auto-ramps; its
  `SdCard::spi()` exists precisely so the caller raises the clock after `acquire()`.
  Fixing this is a **~10–20× throughput win** and the dominant lever. 400 kHz ≈ 50 KB/s;
  the audio floor is 176 KB/s (CD-quality WAV), so today the link is *below* real-time.
- **A larger read buffer buys nothing here.** `VolumeManager::read()` routes every read
  through a `BlockCache` hard-wired to **one 512-byte block** (verified in source; open
  upstream issue #124). `CAP` beyond 512 B changes zero SPI transactions. Multi-block
  (CMD18) exists in the low-level `SdCard` driver but is unreachable through the `File`
  API — reaching it means bypassing the filesystem layer. **Deferred, secondary.**
- **Jumper/dupont wiring caps a reliable clock at ~4–8 MHz** (breadboard ceiling ~10 MHz;
  a classic Adafruit fix was 4 MHz; NUCLEO forums top out ~20 MHz even on good wiring).
  So: a conservative, *declared*, hardware-verified fixed clock — not an aggressive ramp.
- **Audio real-time floor = 176.4 KB/s** (16-bit/44.1 kHz stereo WAV); FLAC/ALAC are
  2–3× lighter. A single-block link at even 4–8 MHz clears it with large margin.

### Current state
- `SdSource` (`storage-fat32/src/lib.rs`): `CAP = 512`, refills one block per
  `fill_buf`/`read` via `VolumeManager::read`. Correct and byte-exact (4 round-trip tests
  in `storage-fat32/tests/fat32.rs`).
- `board-h7a3/src/main.rs`: SPI3 at `Hertz(400_000)`, never raised.
- Host storage→decode→sink e2e already exists: `sim/tests/fat32_pipeline_e2e.rs`
  (real `SdStorage` + RamDisk → decode → `SimSink`, one WAV).

## 2. Goals / Non-goals

**Goals**
1. Raise SPI3 off 400 kHz to a conservative, declared, hardware-verified clock so the link
   clears the real-time audio floor with comfortable margin.
2. A measurement harness: on-hardware throughput/TTFB/seek via DWT CYCCNT over RTT; a
   hardware-free host "read-amplification" proxy (block-device call counting).
3. A perf-budget regression guard (host, `budget.rs` style) on the read-amplification metric.
4. A broadened e2e suite: host (more formats, byte-exact, seek-then-decode) and on-hardware
   (bench + byte-exact real-track read on top of the existing boot doctor).

**Non-goals**
- Multi-block (CMD18) batching / bypassing `VolumeManager`. Deferred — it buys nothing
  until the clock is fixed, and the clock fix alone clears the audio floor. Revisit only
  if a measured need appears (fast library scan, hi-res sources).
- Oversizing `CAP` (research: zero SPI benefit with the single-block cache). `CAP` stays
  512 B unless a bench shows a decode-loop (not SPI) win from matching the decoder chunk.
- DMA SPI (a larger future change; brings the STM32H7 D-cache-coherency concern, out of scope).

## 3. Architecture (fits the existing hexagonal/ADR structure)

```
dap_hw_spec::devboard        SD_SPI_INIT_HZ=400k, SD_SPI_RUN_HZ=8M  (declared dev-board facts, ADR 0007)
        |
board-h7a3  mount_sd: acquire @ init clock -> re-clock to run clock -> verify -> bench (DWT, obs/RTT)
        |
storage-fat32  SdStorage / SdSource over ANY BlockDevice  (unchanged read logic)
        |
   CountingBlockDevice<D>   (host test util: read-amplification instrumentation)
        |
   RamDisk (host) / real SPI SdCard (board)
```

Everything stays behind `BlockDevice`/`Storage`: the counting wrapper is just another
`BlockDevice`; the clock lives in the board's one `mount_sd` adapter (the sole place that
names the board's SPI), declared via `dap_hw_spec::devboard`.

## 4. Components

### 4.1 Clock ramp (the optimization) — `dap_hw_spec::devboard` + `board-h7a3`
- Add to `devboard`: `SD_SPI_INIT_HZ = 400_000` and `SD_SPI_RUN_HZ = 8_000_000` (conservative;
  the one place the dev-board wiring's clock limit is declared — change here to re-tune).
- `mount_sd`: build the SPI at `SD_SPI_INIT_HZ`, `SdCard::acquire()` (first command succeeds =
  init done), then raise the SPI peripheral to `SD_SPI_RUN_HZ`, then **verify**: read a
  multi-block span and confirm no error (CRC is on in `embedded-sdmmc`). On verify failure,
  log via `obs::error!` and fall back to `SD_SPI_INIT_HZ` (correct but slow) rather than risk
  corrupt reads. The re-clock mechanism (embassy `Spi::set_frequency`/`set_config` reached
  through `SdCard::spi()`, vs. rebuilding the `SdCard`) is an embassy-specific detail resolved
  in the plan with a short spike; the design is "re-clock after acquire, verify, fall back".
- `CAP` unchanged (512 B).

### 4.2 On-hardware benchmark — `board-h7a3` (DWT CYCCNT, logged via `obs`)
- A `bench_storage` path that runs after the boot doctor: open a reference track, measure
  **(a)** time-to-first-byte (first `fill_buf`), **(b)** sustained MB/s over a multi-MB read,
  **(c)** seek latency (seek to mid-file + read). Timed with the DWT cycle counter via the
  `cortex-m` safe API (`DWT::enable_cycle_counter` + `DWT::cycle_count`; no `unsafe`, keeping
  ADR 0003). Converts cycles→µs with the known core clock. Logs each metric + the active SPI
  clock + (if available) the card size via `obs::info!`, so an RTT capture is the benchmark
  record. Gated so it does not run in a normal boot of the shipped firmware (a `bench` cargo
  feature, or behind the doctor's control) — it is a dev measurement, not production behavior.

### 4.3 Host read-amplification proxy — `storage-fat32` test util + `dap-sim`
- `CountingBlockDevice<D: BlockDevice>`: wraps a `BlockDevice`, forwards `read`/`write`/
  `num_blocks`, and counts `read()` calls and total blocks read (atomic counters) — the
  storage-systems "read amplification" metric, the standard proxy for device-interface
  efficiency (and the `embedded-hal-mock` transaction-assert pattern). Hardware-free,
  deterministic over the RamDisk fixture.
- A test reads a known reference file through `SdStorage`/`SdSource` and records
  `reads`, `blocks`, `blocks_per_call`, `calls_per_KiB`.

### 4.4 Perf budget — `storage-fat32/tests` (the `budget.rs` measure-print-assert style)
- `read_amplification_stays_within_budget`: read a fixed reference file through
  `CountingBlockDevice`, **print** the measured `blocks_per_call` / `calls_per_KiB`, then
  **assert** they are within a committed budget (today: single-block cache ⇒ `blocks_per_call
  == 1.0`, `calls_per_KiB == 2` for 512 B blocks). If multi-block batching is ever added,
  `blocks_per_call` rises and the budget is ratcheted — the guard turns an improvement into a
  committed floor and catches a silent batching regression. Explicitly documents (per research)
  that it guards *batching*, not clock/wiring — it pairs with, never replaces, the on-hw MB/s.

### 4.5 e2e suite
- **Host** — extend `sim/tests/fat32_pipeline_e2e.rs`: drive FLAC + ALAC + WAV reference files
  (not just one WAV) through the real `SdStorage` → decode → `SimSink`, asserting decoded
  output is byte/-frame-exact against a known reference, plus a seek-then-decode case.
- **On-hardware** — the boot doctor already runs `storage->decode` (open + `fill_buf`). Add the
  §4.2 bench and a byte-exact check of a small known file on the card (e.g. read the first N
  bytes of a fixture file and compare to a baked-in expected prefix), logged via `obs`.

## 5. Read-amplification metric (definition)

For a read of `B` bytes through `SdSource`:
- `reads` = number of `BlockDevice::read()` calls issued.
- `blocks` = sum of block counts across those calls.
- `blocks_per_call = blocks / reads` (batching: 1.0 = single-block; >1 = multi-block).
- `calls_per_KiB = reads / (B / 1024)` (SPI-transaction density; lower is better).

## 6. Benchmark methodology (on-hardware)

- DWT CYCCNT (free-running 32-bit, ~2.08 ns/cycle at 480 MHz, ~1–2 cycle read overhead);
  unsigned wrapping deltas (wraps ≈ every 8.9 s, far above any single measurement).
- Report sustained MB/s over a multi-MB transfer (amortizes one-off command cost), TTFB and
  seek separately, and always disclose the SPI clock + card — command latency varies card to
  card. IRQs that fire mid-window inflate counts; measure over a window large enough that this
  is noise (SD reads are I/O-bound ms-scale), and note the SPI clock in the log line.

## 7. Sequencing (phases, research-driven)

1. **Measure the baseline.** Land the bench infra (§4.2 on-hw, §4.3/§4.4 host) and record the
   400 kHz / single-block numbers, so the win is quantified and the budget has a baseline.
2. **Raise the clock** (§4.1) and validate on hardware (verify + re-benchmark). This is the win.
3. **Broaden e2e + ratchet the budget** (§4.4/§4.5) against the post-clock reality.

Each phase ships working, tested firmware; multi-block stays deferred throughout.

## 8. Testing

- Host (CI, no hardware): `storage-fat32` byte round-trip (existing) + read-amplification
  measurement + the perf-budget assert; `dap-sim` extended pipeline e2e (FLAC/ALAC/WAV +
  seek). All deterministic.
- On-hardware (manual, probe-rs/RTT): the boot doctor's `storage->decode`, the §4.2 bench
  (MB/s/TTFB/seek at init vs run clock), and the byte-exact small-file check — captured over RTT.
- Arch-tests unaffected (the counting wrapper + bench are additive; `budget`/footprint guards
  still hold — `CAP` unchanged, no new large static on the audio path).

## 9. Sources (key, from the research pass)

- SD SPI init 100–400 kHz, 25 MHz SPI ceiling, required pre-init sequence before any re-clock:
  elm-chan MMC/SDC (`elm-chan.org/docs/mmc/mmc_e.html`), SD Physical Layer Simplified Spec.
- `embedded-sdmmc` never auto-ramps (`SdCard::spi()` is the caller's re-clock hook); `BlockCache`
  is a single 512 B block so `File`/`VolumeManager` reads are single-block only; CMD18 is in
  `SdCard` but dead code through the FS API — verified in `embedded-sdmmc/src/sdcard/spi.rs` +
  `src/lib.rs` on `develop`; upstream issue #124.
- Breadboard/dupont SPI ceiling ~4–10 MHz; mitigations (lower clock, <10 cm leads, series
  resistors): electricalflux, Adafruit sdfatlib thread, lonelybinary "four wires one clock".
- DWT CYCCNT method + wraparound + cache/IRQ pitfalls: Memfault Interrupt "Profiling Firmware
  on Cortex-M", freedom251 "Cycle Counting on Cortex-M with DWT".
- Read amplification as the device-interface efficiency metric; `embedded-hal-mock` transaction
  asserts as the counting-wrapper precedent.
- FAT multi-sector-read guidance (don't split): elm-chan FatFs `dread`/`appnote`.
- Audio floor: CD-quality WAV = 176.4 KB/s; FLAC/ALAC 2–3× lighter (Wikipedia CDDA/FLAC/ALAC).

## 10. Risks / open points

- **Clock verify is the safety net.** If `SD_SPI_RUN_HZ` is too high for the wiring, reads
  corrupt; the §4.1 boot verify (error-free multi-block read, CRC on) + fall-back to init speed
  is what makes raising the clock safe to ship on jumper wiring. Re-validate on a soldered
  connection before raising the declared constant past ~8–10 MHz.
- **Embassy re-clock mechanism** (set_frequency vs rebuild `SdCard`) — resolved in the plan.
- **On-hardware byte-exact** needs a known fixture file on the card; keep it to a small
  baked-in prefix check, with the deterministic full byte-exactness covered on the host.
- **DWT access under `forbid(unsafe_code)`** — use the `cortex-m` safe DWT API, not raw regs.
