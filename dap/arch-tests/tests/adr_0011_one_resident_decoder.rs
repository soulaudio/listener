//! ADR 0011: one resident decoder; gapless playback via the output ring.

use dap_arch_tests::adr::GAPLESS_ONE_DECODER as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0011_the_board_preloads_no_second_decoder() {
    wiring::assert_contains(
        &ADR,
        "dap/board-h7a3/src/main.rs",
        "const PRELOAD: usize = 0;",
        "the board keeps one resident decoder",
    );
}
