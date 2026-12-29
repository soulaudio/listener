//! ADR 0002: vertical feature slices never import each other.
//!
//! Enforced by `firmware_layering.rs` (the slice graph) and the CI gate
//! `tools/check-arch-boundaries.sh`. This file keeps both wired.

use dap_arch_tests::adr::SLICES_DONT_CROSS_IMPORT as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0002_the_slice_tests_are_wired() {
    let file = "dap/arch-tests/tests/firmware_layering.rs";
    wiring::assert_test_fn(&ADR, file, "slices_talk_to_each_other_only_through_ports");
    wiring::assert_test_fn(&ADR, file, "the_contracts_depend_on_nothing");
    wiring::assert_ci_runs(&ADR, "bash tools/check-arch-boundaries.sh");
}
