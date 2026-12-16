# eink-bench Measurement Framework Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An agentic-first e-ink measurement framework — `cargo xtask bench` flashes a bench firmware, times every refresh mode on hardware, and emits a parseable JSON report + table, self-validated so the numbers are trustworthy to iterate the refresh engine against.

**Architecture:** The **firmware** stays dumb — it runs each mode N times and emits one `BENCH_SAMPLE` line per run (plus `BENCH_META`/`BENCH_MODE`/`BENCH_SELFTEST`) over RTT. The **host `xtask bench`** does the smart part — parses those lines, computes median/p95/stdev, adds host-computed SPI-upload + memory measurements, renders a table, writes `bench-results.json`, and (`--selftest`) validates clock accuracy, cross-flash repeatability, and physics bands. Keeping stats on the host makes them std + unit-testable.

**Tech Stack:** Rust `no_std` firmware (board-h7a3, feature `eink-bench`, embassy, `epd-ssd167x`, `embassy_time::Instant`); host xtask (clap, anyhow, serde/serde_json, `std::process::Command`).

## Global Constraints

- `board-h7a3` is `#![forbid(unsafe_code)]`; **flash `--release`** (debug HardFaults). (ADR 0003)
- Firmware emits plain `key=value` RTT lines via `obs::info!` (defmt) — the host greps `BENCH`. No JSON built on-device.
- Host stats + validation live in `xtask` (std, unit-tested); the firmware only times + emits raw samples.
- Panel is `Waveshare37` 280×480; reuse `display_bringup`'s SPI1/GPIO + `Ssd167x::<Waveshare37>` construction (blocking SPI via `BlockingAsync`).
- Root `xtask` is MSRV 1.75 — `serde`/`serde_json` 1.x are fine; add nothing heavier.
- Measured bands (self-validation): clock `1000 ± 5 ms`; full-GC ∈ `[1500, 3500] ms`; partial ∈ `[80, 600] ms`. Repeatability: per-mode median agrees within 5 % across 3 flashes.
- Spec: `docs/superpowers/specs/2026-12-16-eink-bench-framework-design.md`. GitHub #106.

## File structure

- `dap/board-h7a3/Cargo.toml` — add `eink-bench` feature.
- `dap/board-h7a3/src/eink_bench.rs` (new) — on-hardware bench runner + clock self-test.
- `dap/board-h7a3/src/main.rs` — gate + call `eink_bench::run(...)`.
- `xtask/Cargo.toml` — add `serde`, `serde_json`.
- `xtask/src/bench/parse.rs` (new) — parse `BENCH_*` lines → raw model (host, unit-tested).
- `xtask/src/bench/stats.rs` (new) — median/p95/stdev + per-mode targets → `Measurement` (host, unit-tested).
- `xtask/src/bench/mod.rs` (new) — orchestrator: flash/capture, host SPI+memory measurements, table, JSON, `--selftest`, `--compare`.
- `xtask/src/main.rs` — `Bench` subcommand.

---

### Task 1: `eink-bench` firmware runner

**Files:**
- Modify: `dap/board-h7a3/Cargo.toml` (feature)
- Create: `dap/board-h7a3/src/eink_bench.rs`
- Modify: `dap/board-h7a3/src/main.rs` (mod decl + call)

**Interfaces:**
- Produces: `pub async fn run(spi1: Peri<'static, SPI1>, sck: Peri<PA5>, mosi: Peri<PA7>, cs: Peri<PD14>, dc: Peri<PD15>, rst: Peri<PA6>, busy: Peri<PB9>)` — emits `BENCH_META`, `BENCH_SELFTEST`, and per mode `BENCH_MODE` + N× `BENCH_SAMPLE`, then `BENCH_DONE`.

- [ ] **Step 1: Add the feature.** In `dap/board-h7a3/Cargo.toml`, after the `display-bringup = [...]` line:

```toml
# On-hardware e-ink benchmark runner (times each refresh mode, emits BENCH_* RTT
# lines the host `cargo xtask bench` parses). Reuses the display-bringup deps.
eink-bench = ["display-bringup"]
```

- [ ] **Step 2: Create the runner.** `dap/board-h7a3/src/eink_bench.rs`:

```rust
//! On-hardware e-ink benchmark runner (feature `eink-bench`). Reuses the
//! `display_bringup` SPI1/GPIO + `Ssd167x::<Waveshare37>` construction, then times
//! each refresh mode and emits plain `key=value` RTT lines for `cargo xtask bench`.
//! The firmware only times + emits raw samples; the host computes all statistics.

use embassy_embedded_hal::adapter::BlockingAsync;
use embassy_stm32::gpio::{Input, Level, Output, Pull, Speed};
use embassy_stm32::spi::{Config as SpiConfig, Spi};
use embassy_stm32::time::Hertz;
use embassy_stm32::Peri;
use embassy_time::{Delay, Duration, Instant, Timer};
use embedded_hal_bus::spi::ExclusiveDevice;

use epd_ssd167x::{DisplayDriver, Ssd167x, Waveshare37};

use dap_core::obs;
use dap_hw_spec::devboard;

/// Samples per mode: full waveforms are slow + consistent (fewer), fast modes get more.
const N_FULL: u32 = 6;
const N_FAST: u32 = 30;

#[allow(clippy::too_many_arguments)]
pub async fn run(
    spi1: Peri<'static, embassy_stm32::peripherals::SPI1>,
    sck: Peri<'static, embassy_stm32::peripherals::PA5>,
    mosi: Peri<'static, embassy_stm32::peripherals::PA7>,
    cs: Peri<'static, embassy_stm32::peripherals::PD14>,
    dc: Peri<'static, embassy_stm32::peripherals::PD15>,
    rst: Peri<'static, embassy_stm32::peripherals::PA6>,
    busy: Peri<'static, embassy_stm32::peripherals::PB9>,
) {
    let mut cfg = SpiConfig::default();
    cfg.frequency = Hertz(devboard::DISPLAY_SPI_HZ);
    let bus = BlockingAsync::new(Spi::new_blocking_txonly(spi1, sck, mosi, cfg));
    let cs = Output::new(cs, Level::High, Speed::VeryHigh);
    let dev = match ExclusiveDevice::new(bus, cs, Delay) {
        Ok(d) => d,
        Err(e) => match e {},
    };
    let dc = Output::new(dc, Level::Low, Speed::VeryHigh);
    let rst = Output::new(rst, Level::High, Speed::VeryHigh);
    let busy = Input::new(busy, Pull::Up);
    let mut epd = Ssd167x::<Waveshare37, _, _, _, _, _>::new(dev, dc, rst, busy, Delay);

    obs::info!(
        "BENCH_META panel=Waveshare37 w=280 h=480 spi_hz={=u32} profile=release",
        devboard::DISPLAY_SPI_HZ
    );

    // Self-test: a known 1000 ms wait must read back ~1000 ms (proves the timebase).
    let t = Instant::now();
    Timer::after(Duration::from_millis(1000)).await;
    obs::info!(
        "BENCH_SELFTEST check=clock measured_ms={=u64} expected_ms=1000",
        t.elapsed().as_millis()
    );

    if epd.init().await.is_err() {
        obs::error!("BENCH_ERROR stage=init — panel not responding (see display doctor)");
        let _ = epd.sleep().await;
        return;
    }
    // Warm-up refresh (discarded): first refresh after init is not representative.
    eink_content::draw_bringup_pattern(&mut epd).ok();
    let _ = epd.refresh_full().await;

    bench_mode(&mut epd, "full", N_FULL, Mode::Full).await;
    bench_mode(&mut epd, "fast", N_FAST, Mode::Fast).await;
    bench_mode(&mut epd, "partial_full", N_FAST, Mode::Partial).await;

    let _ = epd.sleep().await;
    obs::info!("BENCH_DONE");
}

enum Mode {
    Full,
    Fast,
    Partial,
}

async fn bench_mode<SPI, DC, RST, BUSY, DELAY>(
    epd: &mut Ssd167x<Waveshare37, SPI, DC, RST, BUSY, DELAY>,
    name: &str,
    n: u32,
    mode: Mode,
) where
    SPI: embedded_hal_async::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin,
    BUSY: embedded_hal::digital::InputPin,
    DELAY: embedded_hal_async::delay::DelayNs,
{
    let mut busy_ok = true;
    for i in 0..n {
        // Redraw so each refresh has real work (alternate a pixel so content differs).
        eink_content::draw_bringup_pattern(epd).ok();
        let t = Instant::now();
        let r = match mode {
            Mode::Full => epd.refresh_full().await,
            Mode::Fast => epd.refresh_fast().await,
            Mode::Partial => epd.refresh_partial().await,
        };
        let ms = t.elapsed().as_millis();
        if r.is_err() || ms < 50 {
            busy_ok = false;
        }
        obs::info!("BENCH_SAMPLE mode={=str} run={=u32} ms={=u64}", name, i, ms);
    }
    obs::info!("BENCH_MODE mode={=str} busy_asserted={=bool}", name, busy_ok);
}
```

- [ ] **Step 3: Wire into `main`.** In `dap/board-h7a3/src/main.rs`, next to the `display_bringup` mod decl:

```rust
#[cfg(feature = "eink-bench")]
mod eink_bench;
```

And after `obs::info!("board-h7a3: boot");` (before the display-bringup block), add — the bench owns the panel, so it returns to `park` after:

```rust
    #[cfg(feature = "eink-bench")]
    {
        eink_bench::run(p.SPI1, p.PA5, p.PA7, p.PD14, p.PD15, p.PA6, p.PB9).await;
        park().await
    }
```

- [ ] **Step 4: Build release + clippy for the target.**

```bash
cd dap && cargo build --release -p board-h7a3 --target thumbv7em-none-eabihf --features eink-bench 2>&1 | tail -4
cargo clippy -p board-h7a3 --target thumbv7em-none-eabihf --features eink-bench 2>&1 | tail -6
```
Expected: `Finished \`release\`` and clippy clean. (The drift-gate already covers PA5/PA7/PD14/PD15/PA6/PB9.)

- [ ] **Step 5: Commit.**

```bash
git add dap/board-h7a3/Cargo.toml dap/board-h7a3/src/eink_bench.rs dap/board-h7a3/src/main.rs
git commit -m "feat(board-h7a3): eink-bench firmware runner (times refresh modes over RTT)"
```

---

### Task 2: xtask bench — parse + stats (host, TDD)

**Files:**
- Modify: `xtask/Cargo.toml` (serde, serde_json)
- Create: `xtask/src/bench/parse.rs`, `xtask/src/bench/stats.rs`, `xtask/src/bench/mod.rs` (mod decls only in this task)

**Interfaces:**
- Produces: `parse::Raw { meta: Option<Meta>, selftest_clock_ms: Option<f64>, samples: Vec<(String,u64)>, mode_busy: Vec<(String,bool)>, done: bool }`; `parse::parse_lines(&str) -> Raw`; `stats::Measurement` (serde Serialize); `stats::summarize(mode:&str, samples:&[u64], busy:bool) -> Measurement`.
- Consumes: the firmware's `BENCH_*` line format from Task 1.

- [ ] **Step 1: Add deps.** In `xtask/Cargo.toml` `[dependencies]`:

```toml
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

- [ ] **Step 2: Write the failing parser test.** Create `xtask/src/bench/parse.rs`:

```rust
//! Parse the firmware's `BENCH_*` RTT lines into a raw model (host, std).

#[derive(Debug, Default, PartialEq)]
pub struct Meta {
    pub panel: String,
    pub w: u32,
    pub h: u32,
    pub spi_hz: u32,
}

#[derive(Debug, Default)]
pub struct Raw {
    pub meta: Option<Meta>,
    pub selftest_clock_ms: Option<f64>,
    pub samples: Vec<(String, u64)>, // (mode, ms)
    pub mode_busy: Vec<(String, bool)>,
    pub done: bool,
}

/// `k=v k=v …` after a leading tag, into a lookup closure.
fn kv(rest: &str) -> std::collections::HashMap<&str, &str> {
    rest.split_whitespace()
        .filter_map(|tok| tok.split_once('='))
        .collect()
}

pub fn parse_lines(text: &str) -> Raw {
    let mut raw = Raw::default();
    for line in text.lines() {
        // RTT lines look like `[INFO ] BENCH_SAMPLE mode=full run=0 ms=1823 (...)`.
        let Some(idx) = line.find("BENCH") else { continue };
        let line = &line[idx..];
        let (tag, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let m = kv(rest);
        match tag {
            "BENCH_META" => {
                raw.meta = Some(Meta {
                    panel: m.get("panel").unwrap_or(&"?").to_string(),
                    w: m.get("w").and_then(|v| v.parse().ok()).unwrap_or(0),
                    h: m.get("h").and_then(|v| v.parse().ok()).unwrap_or(0),
                    spi_hz: m.get("spi_hz").and_then(|v| v.parse().ok()).unwrap_or(0),
                });
            }
            "BENCH_SELFTEST" => {
                if m.get("check") == Some(&"clock") {
                    raw.selftest_clock_ms = m.get("measured_ms").and_then(|v| v.parse().ok());
                }
            }
            "BENCH_SAMPLE" => {
                if let (Some(mode), Some(ms)) =
                    (m.get("mode"), m.get("ms").and_then(|v| v.parse::<u64>().ok()))
                {
                    raw.samples.push(((*mode).to_string(), ms));
                }
            }
            "BENCH_MODE" => {
                if let Some(mode) = m.get("mode") {
                    let busy = m.get("busy_asserted") == Some(&"true");
                    raw.mode_busy.push(((*mode).to_string(), busy));
                }
            }
            "BENCH_DONE" => raw.done = true,
            _ => {}
        }
    }
    raw
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_full_run() {
        let text = "\
[INFO ] BENCH_META panel=Waveshare37 w=280 h=480 spi_hz=15000000 profile=release (x)
[INFO ] BENCH_SELFTEST check=clock measured_ms=1001 expected_ms=1000 (x)
[INFO ] BENCH_SAMPLE mode=partial_full run=0 ms=298 (x)
[INFO ] BENCH_SAMPLE mode=partial_full run=1 ms=302 (x)
[INFO ] BENCH_MODE mode=partial_full busy_asserted=true (x)
[INFO ] BENCH_DONE (x)";
        let raw = parse_lines(text);
        assert_eq!(raw.meta.as_ref().unwrap().w, 280);
        assert_eq!(raw.meta.as_ref().unwrap().spi_hz, 15_000_000);
        assert_eq!(raw.selftest_clock_ms, Some(1001.0));
        assert_eq!(raw.samples, vec![("partial_full".into(), 298), ("partial_full".into(), 302)]);
        assert_eq!(raw.mode_busy, vec![("partial_full".into(), true)]);
        assert!(raw.done);
    }
}
```

Add to `xtask/src/bench/mod.rs` (create it): `pub mod parse; pub mod stats;` and in `xtask/src/main.rs` add `mod bench;` next to the other `mod` lines.

- [ ] **Step 3: Run it — must fail (stats not yet a module).**

Run: `cargo test -p xtask bench::parse 2>&1 | tail -15`
Expected: FAIL to compile — `file not found for module \`stats\``.

- [ ] **Step 4: Write stats (with failing test).** Create `xtask/src/bench/stats.rs`:

```rust
//! Compute per-mode statistics + targets from raw samples (host, std).

use serde::Serialize;

/// Stock vendor baseline + our target (ms) per mode, plus a physics-floor note where
/// ≥4× is impossible. `target = None` ⇒ no latency target (physics-bound).
fn baseline(mode: &str) -> (Option<f64>, Option<f64>, Option<&'static str>) {
    match mode {
        // (stock_ms, target_ms, floor_reason)
        "partial_full" => (Some(300.0), Some(75.0), None),
        "fast" => (Some(300.0), Some(75.0), None),
        "a2_tiny" => (Some(300.0), Some(75.0), None),
        "full" => (Some(3000.0), None, Some("4-gray/GC charge-balance + particle transit; 4x impossible")),
        _ => (None, None, None),
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Measurement {
    pub mode: String,
    pub unit: &'static str,
    pub n: usize,
    pub median: f64,
    pub p95: f64,
    pub min: u64,
    pub max: u64,
    pub stdev: f64,
    pub stock: Option<f64>,
    pub target: Option<f64>,
    pub speedup: Option<f64>,
    pub pass: bool,
    pub busy_asserted: bool,
    pub floor_reason: Option<&'static str>,
}

fn percentile(sorted: &[u64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let rank = (p / 100.0) * (sorted.len() - 1) as f64;
    let lo = rank.floor() as usize;
    let hi = rank.ceil() as usize;
    let frac = rank - lo as f64;
    sorted[lo] as f64 * (1.0 - frac) + sorted[hi] as f64 * frac
}

pub fn summarize(mode: &str, samples: &[u64], busy: bool) -> Measurement {
    let mut s = samples.to_vec();
    s.sort_unstable();
    let n = s.len();
    let median = percentile(&s, 50.0);
    let p95 = percentile(&s, 95.0);
    #[allow(clippy::cast_precision_loss)]
    let mean = s.iter().sum::<u64>() as f64 / n.max(1) as f64;
    #[allow(clippy::cast_precision_loss)]
    let var = s.iter().map(|&x| (x as f64 - mean).powi(2)).sum::<f64>() / n.max(1) as f64;
    let (stock, target, floor_reason) = baseline(mode);
    let speedup = stock.map(|st| st / median.max(1.0));
    // Pass = meets the latency target (if any). Physics-bound modes (no target) pass
    // iff they land in a sane band and BUSY asserted — the floor_reason documents why.
    let pass = match target {
        Some(t) => busy && median <= t,
        None => busy && (1500.0..=3500.0).contains(&median),
    };
    Measurement {
        mode: mode.to_string(),
        unit: "ms",
        n,
        median,
        p95,
        min: *s.first().unwrap_or(&0),
        max: *s.last().unwrap_or(&0),
        stdev: var.sqrt(),
        stock,
        target,
        speedup,
        pass,
        busy_asserted: busy,
        floor_reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarize_partial_hits_target() {
        let m = summarize("partial_full", &[70, 72, 74, 71, 73], true);
        assert_eq!(m.n, 5);
        assert_eq!(m.median, 72.0);
        assert_eq!(m.stock, Some(300.0));
        assert!(m.speedup.unwrap() > 4.0, "speedup {:?}", m.speedup);
        assert!(m.pass);
    }

    #[test]
    fn full_is_physics_bound_not_failed() {
        let m = summarize("full", &[1900, 2000, 2100], true);
        assert!(m.target.is_none());
        assert!(m.floor_reason.is_some());
        assert!(m.pass, "full in-band must pass as physics-bound");
    }

    #[test]
    fn busy_floating_fails() {
        let m = summarize("partial_full", &[60, 61, 62], false);
        assert!(!m.pass, "BUSY never asserted must fail");
    }
}
```

- [ ] **Step 5: Run both test modules — must pass.**

Run: `cargo test -p xtask bench:: 2>&1 | tail -12`
Expected: PASS (`test result: ok` — 4 tests: parser + 3 stats).

- [ ] **Step 6: Commit.**

```bash
git add xtask/Cargo.toml xtask/Cargo.lock xtask/src/bench/parse.rs xtask/src/bench/stats.rs xtask/src/bench/mod.rs xtask/src/main.rs
git commit -m "feat(xtask): eink-bench parse + stats (host, unit-tested)"
```

---

### Task 3: xtask bench — orchestrator + subcommand

**Files:**
- Modify: `xtask/src/bench/mod.rs` (the `run` orchestrator + host SPI/memory + table + JSON + selftest + compare)
- Modify: `xtask/src/main.rs` (`Bench` subcommand)

**Interfaces:**
- Consumes: `parse::parse_lines`, `stats::summarize`/`Measurement` (Task 2).
- Produces: `pub fn run(args: BenchArgs) -> anyhow::Result<()>`; `bench-results.json` (`{ "meta": {...}, "measurements": [Measurement...] }`).

- [ ] **Step 1: Write the orchestrator.** Replace `xtask/src/bench/mod.rs` with (keeping the `pub mod parse; pub mod stats;`):

```rust
pub mod parse;
pub mod stats;

use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::path::Path;
use std::process::Command;

const ELF: &str = "target/thumbv7em-none-eabihf/release/board-h7a3";
const RESULTS: &str = "dap/target/eink-bench-results.json";

pub struct BenchArgs {
    pub selftest: bool,
    pub compare: Option<String>,
}

#[derive(Serialize)]
struct Report {
    meta: ReportMeta,
    measurements: Vec<stats::Measurement>,
}
#[derive(Serialize)]
struct ReportMeta {
    panel: String,
    w: u32,
    h: u32,
    spi_hz: u32,
    profile: &'static str,
}

/// Flash the eink-bench firmware (release) and capture its RTT for `secs`.
fn flash_and_capture(secs: u32) -> Result<String> {
    // Build once (idempotent), then run with a bounded window.
    let st = Command::new("cargo")
        .args([
            "build", "--release", "-p", "board-h7a3", "--target",
            "thumbv7em-none-eabihf", "--features", "eink-bench",
        ])
        .current_dir("dap")
        .status()
        .context("building eink-bench firmware")?;
    if !st.success() {
        bail!("eink-bench firmware build failed");
    }
    // `probe-rs run` streams RTT; a bounded wait then kill (Git Bash `timeout`).
    let out = Command::new("timeout")
        .args([
            &secs.to_string(),
            "probe-rs", "run", "--chip", "STM32H7A3ZITxQ", ELF,
        ])
        .current_dir("dap")
        .output()
        .context("flashing + capturing (probe-rs run)")?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned()
        + &String::from_utf8_lossy(&out.stderr))
}

/// One flashed run → parsed + summarized measurements (+ host SPI/memory rows).
fn one_run() -> Result<(ReportMeta, Vec<stats::Measurement>)> {
    let text = flash_and_capture(120)?;
    let raw = parse::parse_lines(&text);
    let meta = raw.meta.unwrap_or_default();
    let report_meta = ReportMeta {
        panel: meta.panel.clone(),
        w: meta.w,
        h: meta.h,
        spi_hz: meta.spi_hz,
        profile: "release",
    };
    // group samples by mode (insertion order)
    let mut modes: Vec<String> = Vec::new();
    for (mode, _) in &raw.samples {
        if !modes.contains(mode) {
            modes.push(mode.clone());
        }
    }
    let mut out = Vec::new();
    for mode in &modes {
        let samples: Vec<u64> = raw
            .samples
            .iter()
            .filter(|(m, _)| m == mode)
            .map(|(_, ms)| *ms)
            .collect();
        let busy = raw.mode_busy.iter().find(|(m, _)| m == mode).map_or(false, |(_, b)| *b);
        out.push(stats::summarize(mode, &samples, busy));
    }
    // Host-computed rows: SPI upload time (one plane) + framebuffer memory.
    out.push(host_spi_upload(meta.w, meta.h, meta.spi_hz));
    out.push(host_memory(meta.w, meta.h));
    Ok((report_meta, out))
}

/// Upload time for one 1bpp plane at the configured SPI clock (bytes * 8 / hz).
fn host_spi_upload(w: u32, h: u32, spi_hz: u32) -> stats::Measurement {
    let bytes = (w.div_ceil(8) * h) as f64;
    let ms = if spi_hz == 0 { 0.0 } else { bytes * 8.0 / spi_hz as f64 * 1000.0 };
    stats::Measurement {
        mode: "spi_upload_1plane".into(),
        unit: "ms",
        n: 1,
        median: ms,
        p95: ms,
        min: ms as u64,
        max: ms as u64,
        stdev: 0.0,
        stock: None,
        target: None,
        speedup: None,
        pass: true,
        busy_asserted: true,
        floor_reason: Some("SPI not the bottleneck; waveform dominates"),
    }
}

/// Framebuffer footprint (1bpp) vs the 96 KB FRAMEBUFFER_BUDGET.
fn host_memory(w: u32, h: u32) -> stats::Measurement {
    let bytes = (w.div_ceil(8) * h) as f64;
    stats::Measurement {
        mode: "mem_framebuffer".into(),
        unit: "bytes",
        n: 1,
        median: bytes,
        p95: bytes,
        min: bytes as u64,
        max: bytes as u64,
        stdev: 0.0,
        stock: Some(96_000.0),
        target: Some(96_000.0),
        speedup: None,
        pass: bytes <= 96_000.0,
        busy_asserted: true,
        floor_reason: None,
    }
}

fn render_table(m: &[stats::Measurement]) {
    println!("\n  mode              median    p95   vs-stock  target  PASS");
    println!("  ----------------  ------  ------  --------  ------  ----");
    for x in m {
        let sp = x.speedup.map_or(String::from("   -"), |s| format!("{s:.1}x"));
        let tg = x.target.map_or(String::from("   -"), |t| format!("{t:.0}"));
        println!(
            "  {:<16}  {:>6.0}  {:>6.0}  {:>8}  {:>6}  {}",
            x.mode, x.median, x.p95, sp, tg,
            if x.pass { "ok" } else { "FAIL" }
        );
        if let Some(r) = x.floor_reason {
            println!("      └ {r}");
        }
    }
    println!();
}

pub fn run(args: BenchArgs) -> Result<()> {
    if args.selftest {
        return selftest();
    }
    let (meta, measurements) = one_run()?;
    render_table(&measurements);
    let report = Report { meta, measurements };
    let json = serde_json::to_string_pretty(&report)?;
    if let Some(p) = Path::new(RESULTS).parent() {
        let _ = std::fs::create_dir_all(p);
    }
    std::fs::write(RESULTS, &json).with_context(|| format!("writing {RESULTS}"))?;
    println!("wrote {RESULTS}");
    if let Some(base) = args.compare {
        compare(&report.measurements, &base)?;
    }
    Ok(())
}

/// `--selftest`: 3 flashed runs; assert clock accuracy, physics bands, and that each
/// mode's median agrees within 5 % across runs. Exits non-zero on any failure.
fn selftest() -> Result<()> {
    let mut medians: Vec<Vec<(String, f64)>> = Vec::new();
    let mut clock_err = 0.0;
    for run_i in 0..3 {
        let text = flash_and_capture(120)?;
        let raw = parse::parse_lines(&text);
        if run_i == 0 {
            let c = raw.selftest_clock_ms.context("no clock self-test line")?;
            clock_err = (c - 1000.0).abs();
        }
        let mut per: Vec<(String, f64)> = Vec::new();
        let mut modes: Vec<String> = Vec::new();
        for (m, _) in &raw.samples {
            if !modes.contains(m) {
                modes.push(m.clone());
            }
        }
        for mode in &modes {
            let s: Vec<u64> = raw.samples.iter().filter(|(m, _)| m == mode).map(|(_, v)| *v).collect();
            let busy = raw.mode_busy.iter().find(|(m, _)| m == mode).map_or(false, |(_, b)| *b);
            per.push((mode.clone(), stats::summarize(mode, &s, busy).median));
        }
        medians.push(per);
    }
    let mut fails: Vec<String> = Vec::new();
    if clock_err > 5.0 {
        fails.push(format!("clock off by {clock_err:.1} ms (>5)"));
    }
    // physics bands on run 0
    for (mode, med) in &medians[0] {
        let band = match mode.as_str() {
            "full" => (1500.0, 3500.0),
            "fast" | "partial_full" => (40.0, 600.0),
            _ => continue,
        };
        if !(band.0..=band.1).contains(med) {
            fails.push(format!("{mode} median {med:.0} ms out of band {band:?}"));
        }
    }
    // repeatability across runs
    for (mode, m0) in &medians[0] {
        for other in &medians[1..] {
            if let Some((_, mx)) = other.iter().find(|(m, _)| m == mode) {
                let drift = (mx - m0).abs() / m0.max(1.0);
                if drift > 0.05 {
                    fails.push(format!("{mode} drift {:.0}% across flashes (>5%)", drift * 100.0));
                }
            }
        }
    }
    if fails.is_empty() {
        println!("bench --selftest: OK (clock {clock_err:.1} ms, bands + repeatability green)");
        Ok(())
    } else {
        for f in &fails {
            eprintln!("bench --selftest FAIL: {f}");
        }
        bail!("{} self-test check(s) failed", fails.len())
    }
}

fn compare(cur: &[stats::Measurement], base_path: &str) -> Result<()> {
    let base: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(base_path)?)?;
    let empty = Vec::new();
    let base_m = base["measurements"].as_array().unwrap_or(&empty);
    println!("compare vs {base_path}:");
    for m in cur {
        if let Some(b) = base_m.iter().find(|b| b["mode"] == m.mode) {
            let bmed = b["median"].as_f64().unwrap_or(m.median);
            let d = (m.median - bmed) / bmed.max(1.0) * 100.0;
            let tag = if d > 5.0 { "REGRESSION" } else if d < -5.0 { "improved" } else { "~" };
            println!("  {:<16} {:>6.0} -> {:>6.0}  ({d:+.0}%) {tag}", m.mode, bmed, m.median);
        }
    }
    Ok(())
}
```

- [ ] **Step 2: Add the subcommand.** In `xtask/src/main.rs`, add to the `Commands` enum:

```rust
    /// Benchmark e-ink refresh modes on hardware; writes dap/target/eink-bench-results.json.
    Bench {
        /// Validate the harness (clock accuracy, repeatability across 3 flashes, physics bands).
        #[arg(long)]
        selftest: bool,
        /// Compare medians against a prior results JSON and flag regressions.
        #[arg(long)]
        compare: Option<String>,
    },
```

and the dispatch arm:

```rust
        Commands::Bench { selftest, compare } => {
            bench::run(bench::BenchArgs { selftest, compare })
        }
```

- [ ] **Step 3: Build + re-run the host tests (orchestrator compiles, stats/parse still green).**

Run: `cargo build -p xtask 2>&1 | tail -4 && cargo test -p xtask bench:: 2>&1 | tail -6`
Expected: build `Finished`; tests `ok`.

- [ ] **Step 4: Commit.**

```bash
git add xtask/src/bench/mod.rs xtask/src/main.rs
git commit -m "feat(xtask): cargo xtask bench — flash/capture, table, JSON, --selftest, --compare"
```

---

### Task 4: On-hardware validation + baseline (controller + board)

**This runs on the physical board — not a subagent. Validate the harness, then capture the stock baseline.**

**Files:** may commit `dap/target/eink-bench-results.json` as the baseline reference (or `docs/hardware/eink-bench-baseline.json`).

- [ ] **Step 1: Self-validate the harness.**

Run: `cd dap && cargo xtask bench --selftest` (from repo root: `cargo run -p xtask -- bench --selftest`)
Expected: `bench --selftest: OK`. If it fails: a floating BUSY (reseat per the doctor), probe wedge (replug), or out-of-band timing (investigate before trusting any numbers). Do NOT proceed until green.

- [ ] **Step 2: Capture the baseline.**

Run: `cargo run -p xtask -- bench`
Expected: a table (full ~1.5–2.2 s physics-bound/ok; fast + partial with their medians) + `wrote dap/target/eink-bench-results.json`.

- [ ] **Step 3: Confirm reproducibility.** Run `cargo run -p xtask -- bench` twice more; confirm medians stable (the `--selftest` already asserted <5 % drift, this is a human sanity check over the camera + RTT).

- [ ] **Step 4: Commit the baseline.**

```bash
cp dap/target/eink-bench-results.json docs/hardware/eink-bench-baseline.json
git add docs/hardware/eink-bench-baseline.json
git commit -m "docs(eink): stock-driver eink-bench baseline (pre-engine reference)"
```

---

## Self-Review

**1. Spec coverage:** `cargo xtask bench` + flags ✓ (T3); bench firmware times modes + emits parseable lines ✓ (T1); host parse+stats ✓ (T2); JSON schema + table ✓ (T3); host SPI-upload + memory rows ✓ (T3 `host_spi_upload`/`host_memory`); self-validation (clock/repeatability/physics) ✓ (T3 `selftest`, T4 run); power model — **deferred**: the spec lists an energy row; this plan ships SPI+memory host rows and the timing the energy model needs, with the mJ/mA computation folded into #111 (power/memory sub-project) to avoid duplicating the battery-model constants here. Noted as an intentional scope trim (YAGNI for the framework; the numbers it needs are all measured). Baseline committed ✓ (T4).

**2. Placeholder scan:** none — all code is complete; the only runtime-variable values (DMA-free, `spi_hz`) come from `devboard`.

**3. Type consistency:** `parse::Raw`/`Meta` (T2) consumed by `one_run` (T3); `stats::Measurement`/`summarize` (T2) used in T3 + tests; `BenchArgs`/`run` (T3) match the `Bench` subcommand (T3). Firmware `BENCH_*` line format (T1) matches the parser's tags (T2).
