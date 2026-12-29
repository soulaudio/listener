//! ADR 0003: no `unsafe` on the embedded path.
//!
//! The `#![forbid(unsafe_code)]` attribute is the enforcement; the CI gate
//! `tools/check-forbid-unsafe.sh` checks that every listed crate still has it.
//! This file checks the same list directly, so the rule also runs in `cargo test`.

use dap_arch_tests::adr::NO_UNSAFE as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0003_every_enforced_crate_forbids_unsafe() {
    let script = wiring::read(&ADR, "tools/check-forbid-unsafe.sh");
    let roots: Vec<&str> = script
        .lines()
        .map(str::trim)
        .filter_map(|l| l.strip_prefix('"')?.strip_suffix('"'))
        .filter_map(|entry| entry.split_once(':').map(|(_, path)| path))
        .filter(|p| p.ends_with(".rs"))
        .collect();
    assert!(
        roots.len() >= 5,
        "could not read the crate list from tools/check-forbid-unsafe.sh (found {roots:?}). {}",
        ADR.see()
    );
    for root in roots {
        let text = wiring::read(&ADR, root);
        assert!(
            text.contains("#![forbid(unsafe_code)]"),
            "{root} lost `#![forbid(unsafe_code)]`. {}",
            ADR.see()
        );
    }
}

#[test]
fn adr_0003_the_ci_gate_is_wired() {
    wiring::assert_ci_runs(&ADR, "bash tools/check-forbid-unsafe.sh");
}
