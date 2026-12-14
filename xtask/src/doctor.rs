//! Preflight: verify the sibling `soul-audio-core` checkout resolves.
//!
//! `dap/` path-depends on `../soul-audio-core/crates/{core,engine,index}` — the
//! shortened crate layout adopted upstream and pinned in
//! `.github/soul-audio-core.pin`. When the sibling checkout is missing, or sits
//! at an older revision that still uses the long `crates/soul-audio-*` names,
//! every `cargo` command in `dap/` fails deep inside `cargo metadata` with a
//! cryptic "failed to read .../crates/core/Cargo.toml". The gates
//! (`precommit`/`verify`) call [`check_sibling`] first so that becomes a fast,
//! actionable error, and `cargo xtask doctor` lets a dev check on demand.

use anyhow::{bail, Result};
use std::path::Path;

/// Repo-root-relative path to the sibling (mirrors `dap/`'s `../../soul-audio-core`).
const SIBLING: &str = "../soul-audio-core";

/// Crate dirs `dap/Cargo.toml` path-depends on, relative to the sibling root.
const REQUIRED: &[&str] = &["crates/core", "crates/engine", "crates/index"];

/// Fail fast (with a fix) when the sibling cannot satisfy `dap/`'s path deps.
pub fn check_sibling() -> Result<()> {
    let sibling = Path::new(SIBLING);
    if !sibling.is_dir() {
        bail!(
            "sibling `soul-audio-core` not found at `{SIBLING}`.\n\
             `dap/` path-depends on it. Clone it next to this repo:\n    \
             git clone https://github.com/soulaudio/core soul-audio-core\n\
             See CONTRIBUTING.md (\"The soul-audio-core pin\")."
        );
    }
    let missing: Vec<&str> = REQUIRED
        .iter()
        .copied()
        .filter(|rel| !sibling.join(rel).join("Cargo.toml").is_file())
        .collect();
    if !missing.is_empty() {
        let pin = read_pin().unwrap_or_else(|| "<the SHA in .github/soul-audio-core.pin>".into());
        bail!(
            "sibling `soul-audio-core` is at a revision without the shortened crate layout \
             (missing: {missing:?}).\n\
             `dap/` needs `crates/{{core,engine,index}}` (adopted upstream, pinned in \
             .github/soul-audio-core.pin); your checkout predates it, so every `cargo` \
             command in `dap/` fails in `cargo metadata`.\n\
             Fix — check the sibling out at a current revision, e.g. the pin:\n    \
             git -C {SIBLING} checkout {pin}\n\
             (or update it to origin/main). See CONTRIBUTING.md (\"The soul-audio-core pin\")."
        );
    }
    Ok(())
}

/// First non-comment, non-blank line of `.github/soul-audio-core.pin`.
fn read_pin() -> Option<String> {
    std::fs::read_to_string(".github/soul-audio-core.pin")
        .ok()?
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
}

/// `cargo xtask doctor` — check the dev environment's sibling dependency.
pub fn run() -> Result<()> {
    check_sibling()?;
    println!("doctor: soul-audio-core sibling OK ({SIBLING}/crates/{{core,engine,index}} present)");
    Ok(())
}
