//! ADR 0021: commits and PR titles follow the shared convention.
//!
//! The checker is `xtask/src/commit_msg.rs` (root workspace). It is compiled
//! into this test too, so the shared vectors run in the architecture suite.

use dap_arch_tests::adr::COMMIT_CONVENTION as ADR;
use dap_arch_tests::wiring;

#[path = "../../../xtask/src/commit_msg.rs"]
#[allow(dead_code, clippy::all, clippy::pedantic)]
mod commit_msg;

#[test]
fn adr_0021_the_checker_passes_every_shared_vector() {
    let path = wiring::repo_root().join("docs/guardrails/commit-vectors.json");
    let (ok, total, fails) = commit_msg::run_vectors(&path)
        .unwrap_or_else(|e| panic!("cannot read the vectors: {e}. {}", ADR.see()));
    assert!(
        fails.is_empty() && total == 53,
        "the commit checker must pass all 53 shared cases, got {ok}/{total}:\n{}\n{}",
        fails.join("\n"),
        ADR.see()
    );
}

#[test]
fn adr_0021_hooks_and_ci_run_the_checker() {
    let wired = [
        ("lefthook.yml", "cargo xtask check-commit-msg {1}"),
        ("lefthook.yml", "cargo xtask commit-vectors"),
        (
            ".github/workflows/pr-title.yml",
            "cargo xtask check-pr-title",
        ),
        (
            ".github/workflows/ci-guardrails.yml",
            "cargo xtask check-commits",
        ),
        (
            ".github/workflows/ci-guardrails.yml",
            "cargo xtask check-main",
        ),
        (
            ".github/workflows/ci-guardrails.yml",
            "cargo xtask commit-vectors",
        ),
    ];
    for (file, cmd) in wired {
        wiring::assert_contains(&ADR, file, cmd, "the commit convention gate");
    }
}
