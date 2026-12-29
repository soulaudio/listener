//! ADR 0005: static AXI-SRAM memory budgets.
//!
//! Enforced by `budget.rs` and a compile-time `assert!` in the board binary.
//! This file keeps both in place.

use dap_arch_tests::adr::STATIC_SRAM_BUDGETS as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0005_the_budget_gates_are_wired() {
    wiring::assert_test_fn(
        &ADR,
        "dap/arch-tests/tests/budget.rs",
        "memory_budget_fits_user_sram",
    );
    wiring::assert_contains(
        &ADR,
        "dap/board-h7a3/src/main.rs",
        "<= AXI_SRAM_BYTES",
        "the compile-time static-footprint assert",
    );
}
