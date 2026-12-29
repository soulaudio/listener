//! ADR 0010: one `firmware::step` run-loop that the board and the sim both drive.

use dap_arch_tests::adr::ONE_RUN_LOOP as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0010_the_board_drives_firmware_step() {
    wiring::assert_contains(
        &ADR,
        "dap/board-h7a3/src/main.rs",
        "firmware::step(",
        "the board runs the shared run-loop",
    );
}

#[test]
fn adr_0010_the_sim_tests_are_wired() {
    let file = "dap/sim/tests/firmware_step.rs";
    wiring::assert_test_fn(
        &ADR,
        file,
        "firmware_step_runs_the_boards_stub_wiring_without_panicking",
    );
    wiring::assert_test_fn(
        &ADR,
        file,
        "firmware_step_pumps_real_audio_and_refreshes_the_display",
    );
}
