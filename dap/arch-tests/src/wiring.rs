//! Helpers the per-ADR tests (`tests/adr_NNNN_*.rs`) share.
//!
//! Some decisions are enforced outside this crate: a shell gate in CI, a test in
//! `dap/sim`, a compile-time `assert!` in the board binary. The per-ADR test for
//! such a decision proves the enforcer still exists and is still wired, so it
//! cannot be deleted or unhooked silently. Every failure names the ADR through
//! [`Adr::see`].

use crate::adr::Adr;
use std::path::PathBuf;

/// The repo root (this crate lives at `dap/arch-tests`).
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root resolves from dap/arch-tests")
}

/// Read a repo-relative file; a missing file fails with the ADR link.
pub fn read(adr: &Adr, rel: &str) -> String {
    std::fs::read_to_string(repo_root().join(rel))
        .unwrap_or_else(|e| panic!("cannot read {rel}: {e}. {}", adr.see()))
}

/// `rel` contains `needle`. `what` says why it must.
pub fn assert_contains(adr: &Adr, rel: &str, needle: &str, what: &str) {
    assert!(
        read(adr, rel).contains(needle),
        "{rel} no longer contains `{needle}` ({what}). {}",
        adr.see()
    );
}

/// `rel` defines the test `name`, and the test is neither ignored nor empty.
pub fn assert_test_fn(adr: &Adr, rel: &str, name: &str) {
    let text = read(adr, rel);
    let sig = format!("fn {name}(");
    let at = text
        .find(&sig)
        .unwrap_or_else(|| panic!("{rel} no longer defines the test `{name}`. {}", adr.see()));
    // The attributes in the 300 bytes before the fn belong to it.
    let mut from = at.saturating_sub(300);
    while !text.is_char_boundary(from) {
        from -= 1;
    }
    let head = &text[from..at];
    let attrs = head.rsplit("\n\n").next().unwrap_or(head);
    assert!(
        attrs.contains("#[test]"),
        "`{name}` in {rel} is not a #[test]. {}",
        adr.see()
    );
    assert!(
        !attrs.contains(concat!("#[", "ignore")),
        "`{name}` in {rel} is ignored. {}",
        adr.see()
    );
}

/// The CI workflow runs `needle` (a script path or command).
pub fn assert_ci_runs(adr: &Adr, needle: &str) {
    assert_contains(
        adr,
        ".github/workflows/ci-firmware.yml",
        needle,
        "the CI job that enforces this decision",
    );
}
