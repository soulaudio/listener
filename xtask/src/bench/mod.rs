//! `cargo xtask bench` — benchmark the e-ink refresh modes on hardware.
//!
//! The firmware emits `BENCH_*` key=value RTT lines; the host parses them, computes
//! statistics, adds host-computed SPI-upload + memory rows, renders a table, writes
//! `bench-results.json`, and (`--selftest`) validates clock/repeatability/physics.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

pub mod parse;
pub mod stats;

use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const ELF: &str = "target/thumbv7em-none-eabihf/release/board-h7a3";
const RESULTS: &str = "dap/target/eink-bench-results.json";
const CAPTURE_SECS: u64 = 150;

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

/// Build the eink-bench firmware (release), flash + run it via `probe-rs run`, and
/// capture its RTT output until `BENCH_DONE` or `CAPTURE_SECS`, then kill the probe.
/// (A Rust-side bounded read — not a `timeout` shell, which differs on Windows.)
fn flash_and_capture() -> Result<String> {
    let st = Command::new("cargo")
        .args([
            "build",
            "--release",
            "-p",
            "board-h7a3",
            "--target",
            "thumbv7em-none-eabihf",
            "--features",
            "eink-bench",
        ])
        .current_dir("dap")
        .status()
        .context("building eink-bench firmware")?;
    if !st.success() {
        bail!("eink-bench firmware build failed");
    }

    let mut child = Command::new("probe-rs")
        .args(["run", "--chip", "STM32H7A3ZITxQ", ELF])
        .current_dir("dap")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("spawning probe-rs run")?;

    // Merge stdout + stderr line streams into one channel (defmt may be on either).
    let (tx, rx) = mpsc::channel::<String>();
    for pipe in [
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let tx = tx.clone();
        thread::spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);

    let deadline = Instant::now() + Duration::from_secs(CAPTURE_SECS);
    let mut out = String::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        match rx.recv_timeout(remaining) {
            Ok(line) => {
                let done = line.contains("BENCH_DONE");
                out.push_str(&line);
                out.push('\n');
                if done {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    Ok(out)
}

/// One flashed run → parsed + summarized measurements (+ host SPI/memory rows).
fn one_run() -> Result<(ReportMeta, Vec<stats::Measurement>)> {
    let text = flash_and_capture()?;
    let raw = parse::parse_lines(&text);
    if raw.samples.is_empty() {
        bail!("no BENCH_SAMPLE lines captured — is the panel connected? (run with the display doctor / check probe)");
    }
    let meta = raw.meta.unwrap_or_default();
    let report_meta = ReportMeta {
        panel: meta.panel.clone(),
        w: meta.w,
        h: meta.h,
        spi_hz: meta.spi_hz,
        profile: "release",
    };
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
        let busy = raw
            .mode_busy
            .iter()
            .find(|(m, _)| m == mode)
            .is_some_and(|(_, b)| *b);
        out.push(stats::summarize(mode, &samples, busy));
    }
    out.push(host_spi_upload(meta.w, meta.h, meta.spi_hz));
    out.push(host_memory(meta.w, meta.h));
    Ok((report_meta, out))
}

/// Upload time for one 1bpp plane at the configured SPI clock (bytes * 8 / hz).
fn host_spi_upload(w: u32, h: u32, spi_hz: u32) -> stats::Measurement {
    let bytes = f64::from(w.div_ceil(8) * h);
    let ms = if spi_hz == 0 {
        0.0
    } else {
        bytes * 8.0 / f64::from(spi_hz) * 1000.0
    };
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
    let bytes = f64::from(w.div_ceil(8) * h);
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
        let sp = x
            .speedup
            .map_or_else(|| "   -".to_string(), |s| format!("{s:.1}x"));
        let tg = x
            .target
            .map_or_else(|| "   -".to_string(), |t| format!("{t:.0}"));
        println!(
            "  {:<16}  {:>6.0}  {:>6.0}  {:>8}  {:>6}  {}",
            x.mode,
            x.median,
            x.p95,
            sp,
            tg,
            if x.pass { "ok" } else { "FAIL" }
        );
        if let Some(r) = x.floor_reason {
            println!("      \u{2514} {r}");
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

/// Per-mode medians for one flashed run (hardware modes only).
fn run_medians() -> Result<(Option<f64>, Vec<(String, f64)>)> {
    let text = flash_and_capture()?;
    let raw = parse::parse_lines(&text);
    let mut modes: Vec<String> = Vec::new();
    for (m, _) in &raw.samples {
        if !modes.contains(m) {
            modes.push(m.clone());
        }
    }
    let mut per: Vec<(String, f64)> = Vec::new();
    for mode in &modes {
        let s: Vec<u64> = raw
            .samples
            .iter()
            .filter(|(m, _)| m == mode)
            .map(|(_, v)| *v)
            .collect();
        let busy = raw
            .mode_busy
            .iter()
            .find(|(m, _)| m == mode)
            .is_some_and(|(_, b)| *b);
        per.push((mode.clone(), stats::summarize(mode, &s, busy).median));
    }
    Ok((raw.selftest_clock_ms, per))
}

/// `--selftest`: 3 flashed runs; assert clock accuracy, physics bands, and that each
/// mode's median agrees within 5 % across runs. Exits non-zero on any failure.
fn selftest() -> Result<()> {
    let mut runs: Vec<Vec<(String, f64)>> = Vec::new();
    let mut clock_err = 0.0;
    for i in 0..3 {
        let (clock, per) = run_medians()?;
        if i == 0 {
            clock_err = (clock.context("no clock self-test line captured")? - 1000.0).abs();
        }
        if per.is_empty() {
            bail!("run {i}: no samples captured — panel not responding");
        }
        runs.push(per);
    }
    let mut fails: Vec<String> = Vec::new();
    if clock_err > 5.0 {
        fails.push(format!("clock off by {clock_err:.1} ms (>5)"));
    }
    for (mode, med) in &runs[0] {
        // Physics-plausibility bands (harness trust = not cut-short, not runaway) —
        // deliberately wide; the ≥4× optimization targets live in `stats::baseline`,
        // not here. Measured stock WS37_1GRAY: full ~1059, fast ~856, partial ~526 ms.
        let band = match mode.as_str() {
            "full" => (600.0, 2500.0),
            "fast" | "partial_full" => (40.0, 1500.0),
            _ => continue,
        };
        if !(band.0..=band.1).contains(med) {
            fails.push(format!("{mode} median {med:.0} ms out of band {band:?}"));
        }
    }
    for (mode, m0) in &runs[0] {
        for other in &runs[1..] {
            if let Some((_, mx)) = other.iter().find(|(m, _)| m == mode) {
                let drift = (mx - m0).abs() / m0.max(1.0);
                if drift > 0.05 {
                    fails.push(format!(
                        "{mode} drift {:.0}% across flashes (>5%)",
                        drift * 100.0
                    ));
                }
            }
        }
    }
    if fails.is_empty() {
        println!("bench --selftest: OK (clock {clock_err:.1} ms off; bands + repeatability green)");
        Ok(())
    } else {
        for f in &fails {
            eprintln!("bench --selftest FAIL: {f}");
        }
        bail!("{} self-test check(s) failed", fails.len())
    }
}

fn compare(cur: &[stats::Measurement], base_path: &str) -> Result<()> {
    let base: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(base_path)?)?;
    let empty = Vec::new();
    let base_m = base["measurements"].as_array().unwrap_or(&empty);
    println!("compare vs {base_path}:");
    for m in cur {
        if let Some(b) = base_m.iter().find(|b| b["mode"] == m.mode) {
            let bmed = b["median"].as_f64().unwrap_or(m.median);
            let d = (m.median - bmed) / bmed.max(1.0) * 100.0;
            let tag = if d > 5.0 {
                "REGRESSION"
            } else if d < -5.0 {
                "improved"
            } else {
                "~"
            };
            println!(
                "  {:<16} {bmed:>6.0} -> {:>6.0}  ({d:+.0}%) {tag}",
                m.mode, m.median
            );
        }
    }
    Ok(())
}
