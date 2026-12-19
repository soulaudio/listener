//! `cargo xtask preview [--window] [out.png]` — render the shared e-ink content
//! (`eink_content`) via dap-sim's `eink_preview` bin, so the UI/pattern can be
//! eyeballed on a PC in sync with exactly what `board-h7a3` draws on the panel.
//!
//! `--window` opens a live GUI window (builds dap-sim with its `window` feature);
//! otherwise the bin writes the four orientation PNGs under `dap/target/`.
//!
//! The root xtask stays dependency-light (MSRV-bound); the rendering lives in the
//! `dap/` workspace (`dap-sim`'s `eink_preview` bin), invoked as a subprocess — the
//! same shell-out pattern as the `gate`/`verify` tasks.

use anyhow::{bail, Context, Result};
use std::process::Command;

/// Render the preview. `args` are forwarded to the bin: `--window` for a live
/// window, and/or an output PNG base path (relative to `dap/`).
pub fn run(mut args: Vec<String>) -> Result<()> {
    let window = args.iter().any(|a| a == "--window");
    // Default output base when the caller gave no path (window mode ignores it).
    if !args.iter().any(|a| !a.starts_with("--")) {
        args.push("target/eink_preview.png".to_string());
    }

    let mut cargo_args: Vec<String> = ["run", "-p", "dap-sim", "--bin", "eink_preview"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    if window {
        cargo_args.push("--features".to_string());
        cargo_args.push("window".to_string());
    }
    cargo_args.push("--".to_string());
    cargo_args.extend(args);

    println!("+ (cd dap && cargo {})", cargo_args.join(" "));
    let status = Command::new("cargo")
        .args(&cargo_args)
        .current_dir("dap")
        .status()
        .context("spawning the dap-sim eink_preview bin")?;
    if !status.success() {
        bail!("eink_preview failed ({status})");
    }
    Ok(())
}
