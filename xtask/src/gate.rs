//! Format/lint/test gating for lefthook (`pre-commit` / `pre-push`) and CI.
//!
//! Soul Audio Listener has three workspaces (see the root `Cargo.toml`'s
//! `workspace.exclude` comment for why they can't share one `Cargo.lock`):
//!
//! - the ROOT workspace: after the v1 Embassy-0.1 firmware stack was retired it
//!   holds just two crates — `eink-specs` (pure panel-spec data the dap board
//!   consumes cross-workspace) and `xtask` (this tooling). It is only
//!   `fmt --check`'d here; clippy/test for those two is cheap and could be wired
//!   up as a follow-up now that the bit-rotted v1 code is gone.
//! - the `dap/` workspace (`dap/core` = dap-core, `dap/sim` = dap-sim,
//!   `dap/board-h7a3`): the active code. It is fully gated here: fmt,
//!   clippy (host + the `board-h7a3` thumbv7em cross-build), and
//!   `cargo test`.
//! - the `eink-ui/` workspace: the standalone, publishable e-ink UI toolkit
//!   (see docs/plans/2026-11-16-eink-ui-toolkit-design.md). It is fully
//!   gated here too: fmt, clippy (host, `--all-features`), and
//!   `cargo test --features std` (the golden-test harness is std-gated).
//!
//! `precommit` is the fast pre-commit hook; `verify` is the fuller pre-push
//! gate (also what CI's authoritative jobs run). Pure Rust (no shell script)
//! so both behave identically on Windows, macOS, and Linux.

use anyhow::{bail, Context, Result};
use std::process::Command;

/// The `thumbv7em-none-eabihf` linker-script rustflags — the canonical single
/// copy, mirroring `.cargo/config.toml`'s `target.thumbv7em-none-eabihf.rustflags`.
///
/// Why the gate sets these explicitly instead of relying on `.cargo/config.toml`:
/// cargo discovers config by walking CWD → filesystem root and **joins**
/// `target.<triple>.rustflags` across every `.cargo/config.toml` it finds. When
/// this repo is checked out as a git **worktree nested inside another checkout**
/// (e.g. a `<repo>/.../worktrees/<id>/` layout, as some agent worktree tooling
/// creates by default), cargo
/// finds *two* root configs — the worktree's own and the parent checkout's — each
/// carrying these flags, and joins them. `-Tlink.x` is then passed twice, so
/// cortex-m-rt's `INCLUDE memory.x` runs twice and the board link dies with
/// `rust-lld: region 'FLASH' already defined`. Setting `RUSTFLAGS` (which
/// **replaces** config rustflags rather than joining them) for the cross-build
/// steps makes the gate immune to that nesting. `--target` is always explicit on
/// these steps, so host build scripts/proc-macros never see `-Tlink.x`. A flat
/// checkout is unchanged (same single set). Keep in sync with `.cargo/config.toml`.
const THUMBV7EM_RUSTFLAGS: &str = "-C link-arg=-Tlink.x -C link-arg=-Tdefmt.x";

/// Run `cargo <args>` with the given working directory, streaming
/// stdout/stderr directly (not captured) so output appears live.
fn run_in(dir: &str, args: &[&str]) -> Result<()> {
    println!("+ (cd {dir} && cargo {})", args.join(" "));
    let status = Command::new("cargo")
        .args(args)
        .current_dir(dir)
        .status()
        .with_context(|| format!("spawning `cargo {}` in {dir}", args.join(" ")))?;
    if !status.success() {
        bail!("`cargo {}` failed in {dir} ({status})", args.join(" "));
    }
    Ok(())
}

/// Like [`run_in`], but pins `RUSTFLAGS` to [`THUMBV7EM_RUSTFLAGS`] so the
/// thumbv7em linker script is passed exactly once regardless of how many
/// `.cargo/config.toml` ancestors cargo merged. Use for every
/// `--target thumbv7em-none-eabihf` invocation (see [`THUMBV7EM_RUSTFLAGS`]).
fn run_in_target(dir: &str, args: &[&str]) -> Result<()> {
    println!(
        "+ (cd {dir} && RUSTFLAGS=\"{THUMBV7EM_RUSTFLAGS}\" cargo {})",
        args.join(" ")
    );
    let status = Command::new("cargo")
        .args(args)
        .current_dir(dir)
        .env("RUSTFLAGS", THUMBV7EM_RUSTFLAGS)
        .status()
        .with_context(|| format!("spawning `cargo {}` in {dir}", args.join(" ")))?;
    if !status.success() {
        bail!("`cargo {}` failed in {dir} ({status})", args.join(" "));
    }
    Ok(())
}

/// `cargo xtask precommit` — the fast pre-commit hook.
///
/// fmt-checks ALL THREE workspaces (cheap and tree-wide), then clippies the
/// active `dap/` workspace and the standalone `eink-ui/` workspace. The
/// root workspace's clippy/tests stay red (tracked separately) and are
/// deliberately never run here — see the module doc comment.
pub fn precommit() -> Result<()> {
    // Fail fast with a fix when the sibling soul-audio-core checkout can't
    // satisfy dap/'s path deps — otherwise the dap fmt/clippy below die inside
    // `cargo metadata` with a cryptic "failed to read .../crates/core/Cargo.toml".
    crate::doctor::check_sibling()?;
    run_in(".", &["fmt", "--all", "--", "--check"])?;
    run_in("dap", &["fmt", "--all", "--", "--check"])?;
    run_in(
        "dap",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    run_in("eink-ui", &["fmt", "--all", "--", "--check"])?;
    run_in(
        "eink-ui",
        &[
            "clippy",
            "--all-targets",
            "--all-features",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    println!("precommit: OK");
    Ok(())
}

/// `cargo xtask verify` — the pre-push / CI gate.
///
/// Everything `precommit` does, plus the thumbv7em cross-checks for
/// `board-h7a3` (clippy + build) and the dap host test suite, and the
/// `eink-ui/` crate's own no_std/no-alloc host build, its thumbv7em
/// cross-build, and its (std-gated) golden-test suite. flip-link and the
/// thumbv7em target are assumed installed — true in CI (see the
/// `fmt-dap`/`clippy-dap`/`test-dap`/`build-board-h7a3` jobs in
/// `.github/workflows/ci.yml`) and for any contributor who has run the
/// hardware setup described in `dap/board-h7a3`'s README.
pub fn verify() -> Result<()> {
    precommit()?;
    run_in_target(
        "dap",
        &[
            "clippy",
            "-p",
            "board-h7a3",
            "--target",
            "thumbv7em-none-eabihf",
            "--features",
            "hardware",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    run_in("dap", &["test"])?;
    run_in_target(
        "dap",
        &[
            "build",
            "-p",
            "board-h7a3",
            "--target",
            "thumbv7em-none-eabihf",
            "--features",
            "hardware",
        ],
    )?;
    run_in("eink-ui", &["build"])?;
    run_in_target("eink-ui", &["build", "--target", "thumbv7em-none-eabihf"])?;
    run_in("eink-ui", &["test", "--features", "std"])?;
    println!("verify: OK");
    Ok(())
}
