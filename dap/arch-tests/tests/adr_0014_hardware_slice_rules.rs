//! ADR 0014: hardware slice rules (`main.ato` is the sole namer; every module
//! has a check build). Enforced by `hardware_slices.rs`; this file keeps it wired.

use dap_arch_tests::adr::HARDWARE_SLICE_RULES as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0014_the_slice_tests_are_wired() {
    let file = "dap/arch-tests/tests/hardware_slices.rs";
    wiring::assert_test_fn(&ADR, file, "every_ato_module_has_a_check_build");
    wiring::assert_test_fn(&ADR, file, "vendored_parts_match_the_specs_picks");
}
