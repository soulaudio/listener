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
//!
//! A few HEAVY on-target budget gates are enforced in CI but deliberately kept
//! OUT of `verify` (so an unrelated pre-push does not pay for a release build,
//! QEMU, or a nightly toolchain): the `mcu-stack-budget` / `mcu-stack-budget-
//! dynamic` STACK gates (`tools/mcu-stackprobe`) and the `mcu-memory-budget`
//! STATICS gate (`cargo xtask memory`, which builds the board in release and
//! sums the real linked `.bss`). Run `cargo xtask memory` directly when touching
//! anything that moves the static footprint; CI is the authoritative enforcer.

use anyhow::{bail, Context, Result};
use std::process::Command;

/// Read `target.thumbv7em-none-eabihf.rustflags` from the repo-root
/// `.cargo/config.toml` and join them into one `RUSTFLAGS` string.
///
/// Why the gate sets rustflags explicitly instead of relying on cargo's own
/// config discovery: cargo walks CWD → filesystem root and **joins**
/// `target.<triple>.rustflags` across every `.cargo/config.toml` it finds. When
/// this repo is checked out as a git **worktree nested inside another checkout**
/// (e.g. a `<repo>/.../worktrees/<id>/` layout, as some agent worktree tooling
/// creates by default), cargo finds *two* root configs — the worktree's own and
/// the parent checkout's — each carrying these flags, and joins them. `-Tlink.x`
/// is then passed twice, so cortex-m-rt's `INCLUDE memory.x` runs twice and the
/// board link dies with `rust-lld: region 'FLASH' already defined`. Passing these
/// via `RUSTFLAGS` (which **replaces** config rustflags rather than joining) for
/// the cross-build steps makes the gate immune to that nesting. `--target` is
/// always explicit on those steps, so host build scripts never see `-Tlink.x`.
///
/// Reading the flags *from config at runtime* (rather than a hardcoded const)
/// keeps a single source of truth: a flag later added to `.cargo/config.toml` is
/// honored by the gate instead of being silently dropped by the replace.
fn thumbv7em_rustflags() -> Result<String> {
    // xtask's manifest dir is `<repo>/xtask`, so the root config is one up.
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../.cargo/config.toml");
    let cfg = std::fs::read_to_string(path).with_context(|| format!("reading {path}"))?;
    let section = cfg
        .split_once("[target.thumbv7em-none-eabihf]")
        .context("no [target.thumbv7em-none-eabihf] in .cargo/config.toml")?
        .1
        // Stop at the next top-level table so a later section's array isn't read.
        .split("\n[")
        .next()
        .unwrap_or_default();
    let arr = section
        .split_once("rustflags = [")
        .context("no rustflags array under [target.thumbv7em-none-eabihf]")?
        .1
        .split_once(']')
        .context("unterminated rustflags array in .cargo/config.toml")?
        .0;
    // TOML array of double-quoted strings: the quoted contents are the
    // odd-indexed segments of a split on `"`.
    let flags: Vec<&str> = arr
        .split('"')
        .enumerate()
        .filter(|(i, _)| i % 2 == 1)
        .map(|(_, s)| s)
        .collect();
    if flags.is_empty() {
        bail!("parsed no rustflags from .cargo/config.toml [target.thumbv7em-none-eabihf]");
    }
    Ok(flags.join(" "))
}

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

/// Like [`run_in`], but pins `RUSTFLAGS` to `rustflags` so the thumbv7em linker
/// script is passed exactly once regardless of how many `.cargo/config.toml`
/// ancestors cargo merged. Use for every `--target thumbv7em-none-eabihf`
/// invocation; pass the value from [`thumbv7em_rustflags`].
fn run_in_target(dir: &str, args: &[&str], rustflags: &str) -> Result<()> {
    println!(
        "+ (cd {dir} && RUSTFLAGS=\"{rustflags}\" cargo {})",
        args.join(" ")
    );
    let status = Command::new("cargo")
        .args(args)
        .current_dir(dir)
        .env("RUSTFLAGS", rustflags)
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
    let rf = thumbv7em_rustflags()?;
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
        &rf,
    )?;
    run_in("dap", &["test"])?;
    run_in_target(
        "dap",
        &[
            "build",
            // RELEASE, not debug: the board is only ever flashed in release (the
            // measured stack/perf reference — debug HardFaults on stack), and since
            // the OTA bootloader (ADR 0020) split the flash into bootloader/active/dfu
            // slots the debug build no longer links into the smaller active partition
            // (it overflows). Release is both what ships and what fits, so that is
            // what this gate links. (clippy above stays debug — it type-checks without
            // linking, so it never hits the flash region.)
            "--release",
            "-p",
            "board-h7a3",
            "--target",
            "thumbv7em-none-eabihf",
            "--features",
            "hardware",
        ],
        &rf,
    )?;
    run_in("eink-ui", &["build"])?;
    run_in_target(
        "eink-ui",
        &["build", "--target", "thumbv7em-none-eabihf"],
        &rf,
    )?;
    run_in("eink-ui", &["test", "--features", "std"])?;
    println!("verify: OK");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::thumbv7em_rustflags;

    /// The parser must extract the cortex-m-rt + defmt link scripts from the real
    /// `.cargo/config.toml`. Asserts the critical flags are present rather than an
    /// exact string, so legitimately adding a flag to config does NOT break this
    /// (the gate reads config at runtime, so a new flag is honored, not dropped).
    #[test]
    fn reads_the_linker_rustflags_from_cargo_config() {
        let rf = thumbv7em_rustflags().expect("parse .cargo/config.toml rustflags");
        assert!(
            rf.contains("-Tlink.x"),
            "missing cortex-m-rt link.x: {rf:?}"
        );
        assert!(rf.contains("-Tdefmt.x"), "missing defmt.x: {rf:?}");
        // Exactly one copy of each (the whole point — no accidental duplication).
        assert_eq!(
            rf.matches("-Tlink.x").count(),
            1,
            "duplicated link.x: {rf:?}"
        );
    }
}
