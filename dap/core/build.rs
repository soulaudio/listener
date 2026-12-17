//! Emit build-time firmware provenance for `dap_core::identity`.
//!
//! Dependency-free: shells to `git` to set VERGEN_GIT_SHA / VERGEN_GIT_DESCRIBE /
//! VERGEN_GIT_DIRTY and VERGEN_BUILD_TIMESTAMP as `rustc-env`, read with
//! `option_env!` in the `identity` module. Best-effort: a build with no git (CI
//! tarball, shallow clone, no `git` on PATH) emits nothing and the `option_env!`
//! sites fall back to `None` — the firmware still builds and reports its semver.
//!
//! The pure-Rust `vergen-gix` backend (#95's stated preference) could not be used:
//! vergen-gix 10.x requires rustc 1.96 while this toolchain is pinned at 1.93.1 and
//! the workspace MSRV is 1.75. See docs/adr/0019 and dap/core/Cargo.toml.
use std::process::Command;

/// Run `git <args>` and return trimmed stdout on success, else `None`.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
}

fn main() {
    // Short commit SHA (e.g. `9f3a2c1`).
    if let Some(sha) = git(&["rev-parse", "--short", "HEAD"]) {
        println!("cargo:rustc-env=VERGEN_GIT_SHA={sha}");
    }
    // `git describe` with tags, always emitting at least the short SHA, marking a
    // dirty tree.
    if let Some(desc) = git(&["describe", "--tags", "--always", "--dirty"]) {
        println!("cargo:rustc-env=VERGEN_GIT_DESCRIBE={desc}");
    }
    // Dirty flag: any staged/unstaged change to a TRACKED file makes
    // `git status --porcelain` non-empty. `--untracked-files=no` so this matches
    // `git describe --dirty` (which ignores untracked files) — otherwise a stray
    // untracked file reports git_dirty=true while git_describe shows clean, i.e.
    // contradictory provenance in the same device.json. Absent git ⇒ clean.
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some();
    println!("cargo:rustc-env=VERGEN_GIT_DIRTY={dirty}");
    // Build-provenance timestamp: the committer ISO-8601 date of HEAD. Using the
    // commit date (not wall-clock) keeps the value reproducible across rebuilds of
    // the same commit.
    if let Some(ts) = git(&["show", "-s", "--format=%cI", "HEAD"]) {
        println!("cargo:rustc-env=VERGEN_BUILD_TIMESTAMP={ts}");
    }
    // Rerun when HEAD/index change. `--git-path` resolves the real location, which
    // matters in a linked worktree where `.git` is a file, not a directory.
    for p in ["HEAD", "index"] {
        if let Some(path) = git(&["rev-parse", "--git-path", p]) {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
}
