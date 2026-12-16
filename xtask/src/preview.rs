//! `cargo xtask preview` — render the shared e-ink content (`eink_content`) to a PNG
//! via dap-sim's `eink_preview` bin, so the UI/pattern can be eyeballed on a PC in
//! sync with exactly what `board-h7a3` draws on the panel (one source of truth).
//!
//! The root xtask stays dependency-light (MSRV-bound); the actual rendering lives in
//! the `dap/` workspace (`dap-sim`'s `eink_preview` bin), invoked as a subprocess —
//! the same shell-out pattern as the `gate`/`verify` tasks.

use anyhow::{bail, Context, Result};
use std::process::Command;

/// Render the preview PNG. `out` is relative to `dap/`; defaults to
/// `target/eink_preview.png` (i.e. `dap/target/eink_preview.png`).
pub fn run(out: Option<String>) -> Result<()> {
    let out = out.unwrap_or_else(|| "target/eink_preview.png".to_string());
    println!("+ (cd dap && cargo run -p dap-sim --bin eink_preview -- {out})");
    let status = Command::new("cargo")
        .args(["run", "-p", "dap-sim", "--bin", "eink_preview", "--", &out])
        .current_dir("dap")
        .status()
        .context("spawning the dap-sim eink_preview bin")?;
    if !status.success() {
        bail!("eink_preview failed ({status})");
    }
    println!("preview written to dap/{out} — open it to see the current e-ink content");
    Ok(())
}
