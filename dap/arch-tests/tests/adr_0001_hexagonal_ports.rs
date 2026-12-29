//! ADR 0001: hexagonal ports and adapters; `dap-core` names no pin or peripheral.
//!
//! The rule is enforced by `firmware_layering.rs` and the CI shell gate
//! `tools/check-arch-boundaries.sh`. This file keeps both wired and checks the
//! cheapest form of the rule directly: `dap-core` takes no HAL dependency.

use dap_arch_tests::adr::HEXAGONAL_PORTS as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0001_dap_core_depends_on_no_hal() {
    let manifest = wiring::read(&ADR, "dap/core/Cargo.toml");
    let deps = manifest.split("[dependencies]").nth(1).unwrap_or("");
    let deps = deps.split("\n[").next().unwrap_or("");
    for hal in [
        "embassy-stm32",
        "stm32-metapac",
        "stm32h7xx-hal",
        "cortex-m-rt",
    ] {
        let declared = deps.lines().map(str::trim_start).any(|l| {
            l.strip_prefix(hal)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        });
        assert!(
            !declared,
            "dap-core declares `{hal}`: the core must stay board-agnostic. {}",
            ADR.see()
        );
    }
}

#[test]
fn adr_0001_the_enforcers_are_wired() {
    wiring::assert_test_fn(
        &ADR,
        "dap/arch-tests/tests/firmware_layering.rs",
        "the_firmware_core_names_no_pin_or_peripheral",
    );
    wiring::assert_ci_runs(&ADR, "bash tools/check-arch-boundaries.sh");
}
