//! ADR 0012: the firmware's target MCU is STM32H7A3 — distinct from the
//! STM32H743 the production atopile board is modeled on. Assert the two target
//! facts so an accidental retarget (or a copy-paste of the H743 identity into
//! the firmware) fails the build with the ADR attached.

use dap_arch_tests::adr;
use std::path::PathBuf;

fn board_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../board-h7a3")
}

#[test]
fn the_firmware_target_is_h7a3() {
    let board = board_dir();

    let cargo = std::fs::read_to_string(board.join("Cargo.toml")).expect("board-h7a3 Cargo.toml");
    assert!(
        cargo.contains("stm32h7a3zi"),
        "board-h7a3 must enable the embassy-stm32 `stm32h7a3zi` feature. {}",
        adr::TARGET_IS_H7A3.see()
    );

    let cfg = std::fs::read_to_string(board.join(".cargo/config.toml"))
        .expect("board-h7a3 .cargo/config.toml");
    assert!(
        cfg.contains("STM32H7A3ZITxQ"),
        "the probe-rs runner chip must be STM32H7A3ZITxQ. {}",
        adr::TARGET_IS_H7A3.see()
    );
}
