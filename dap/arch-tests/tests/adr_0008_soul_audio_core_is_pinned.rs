//! ADR 0008: soul-audio-core is pinned for reproducible builds.

use dap_arch_tests::adr::CORE_IS_PINNED as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0008_the_pin_is_one_full_commit_sha() {
    let pin = wiring::read(&ADR, ".github/soul-audio-core.pin");
    let refs: Vec<&str> = pin
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert!(
        refs.len() == 1 && refs[0].len() == 40 && refs[0].bytes().all(|b| b.is_ascii_hexdigit()),
        ".github/soul-audio-core.pin must hold one 40-hex commit SHA, found {refs:?}. {}",
        ADR.see()
    );
}

#[test]
fn adr_0008_ci_checks_out_the_pin() {
    wiring::assert_contains(
        &ADR,
        ".github/actions/checkout-soul-audio-core/action.yml",
        ".github/soul-audio-core.pin",
        "the sibling checkout reads the pin file",
    );
}
