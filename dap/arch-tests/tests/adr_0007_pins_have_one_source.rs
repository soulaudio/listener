//! ADR 0007: pins have one generated, committed source.
//!
//! Enforced by tests in `hardware_slices.rs`. This file keeps them wired.

use dap_arch_tests::adr::PINS_ONE_SOURCE as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0007_the_pin_tests_are_wired() {
    let file = "dap/arch-tests/tests/hardware_slices.rs";
    for name in [
        "the_pinmap_is_current",
        "the_board_takes_its_pins_from_the_generated_map",
        "the_devboard_pins_the_board_uses_are_declared_in_the_profile",
    ] {
        wiring::assert_test_fn(&ADR, file, name);
    }
}
