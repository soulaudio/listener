//! ADR 0004: no heap on the audio path.
//!
//! Enforced by counting-allocator tests in `dap/sim` (they need the sim's
//! global allocator, so they cannot live here). This file keeps them wired.

use dap_arch_tests::adr::NO_HEAP_AUDIO as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0004_the_allocation_tests_are_wired() {
    wiring::assert_test_fn(
        &ADR,
        "dap/sim/tests/no_alloc.rs",
        "audio_path_steady_state_pump_allocates_zero_heap_bytes",
    );
    wiring::assert_test_fn(
        &ADR,
        "dap/sim/tests/alloc_policy.rs",
        "now_playing_display_path_is_alloc_free",
    );
}
