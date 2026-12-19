//! `cargo xtask gallery [out.html] [--open]` — render every DAP screen with
//! sample data to a self-contained HTML gallery via dap-sim's `gallery` bin, so
//! the UI can be reviewed in a browser with no hardware.
//!
//! `--open` launches the result in the default browser. Same shell-out pattern as
//! [`crate::preview`]: the rendering lives in the `dap/` workspace (`dap-sim`'s
//! `gallery` bin), invoked as a subprocess.

use std::process::Command;

use anyhow::{bail, Context, Result};

/// Render the gallery. `args`: an optional output path (relative to `dap/`) and/or
/// `--open` to launch the result.
pub fn run(args: Vec<String>) -> Result<()> {
    let open = args.iter().any(|a| a == "--open");
    let out = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .cloned()
        .unwrap_or_else(|| "target/gallery/soul-dap-screens.html".to_string());

    let cargo_args = [
        "run",
        "-p",
        "dap-sim",
        "--bin",
        "gallery",
        "--",
        out.as_str(),
    ];
    println!("+ (cd dap && cargo {})", cargo_args.join(" "));
    let status = Command::new("cargo")
        .args(cargo_args)
        .current_dir("dap")
        .status()
        .context("spawning the dap-sim gallery bin")?;
    if !status.success() {
        bail!("gallery failed ({status})");
    }

    if open {
        open_in_browser(&format!("dap/{out}"));
    }
    Ok(())
}

/// Open `path` in the OS default browser (best-effort).
fn open_in_browser(path: &str) {
    #[cfg(target_os = "windows")]
    let result = Command::new("cmd").args(["/C", "start", "", path]).status();
    #[cfg(target_os = "macos")]
    let result = Command::new("open").arg(path).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = Command::new("xdg-open").arg(path).status();

    if let Err(e) = result {
        eprintln!("could not open {path} in a browser: {e} (open it manually)");
    }
}
