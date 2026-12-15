//! ADR 0016: the firmware configures the STM32H7 power supply as `DirectSMPS` to match
//! the NUCLEO-H7A3ZI-Q hardware (wired "Internal SMPS only"). embassy's default
//! (`SupplyConfig::LDO`) mismatches the board, collapses VCORE, and locks the core out of
//! the debugger ("Unable to get core ID") — recoverable only via a BOOT0 ROM-bootloader
//! mass-erase. `PWR_CR3` is write-once per power-on, so a wrong value is a hard brick until
//! that recovery. This gate asserts the correct supply config stays set so a refactor can't
//! silently reintroduce the power deadlock. Text-only (no toolchain, no network).

use dap_arch_tests::adr;
use std::path::PathBuf;

fn board_main() -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../board-h7a3/src/main.rs");
    std::fs::read_to_string(p).expect("board-h7a3 src/main.rs")
}

#[test]
fn the_firmware_configures_direct_smps_power() {
    let src = board_main();

    assert!(
        src.contains("SupplyConfig::DirectSMPS"),
        "board-h7a3 must set the STM32H7 power supply to `DirectSMPS`: the NUCLEO-H7A3ZI-Q is \
         wired 'Internal SMPS only', and any other config (incl. embassy's LDO default) collapses \
         VCORE and locks the core out of the debugger ('Unable to get core ID'). {}",
        adr::SMPS_SUPPLY.see()
    );

    assert!(
        src.contains("supply_config"),
        "board-h7a3 must set `config.rcc.supply_config` explicitly rather than rely on the LDO \
         default. {}",
        adr::SMPS_SUPPLY.see()
    );

    // The naked default init leaves `SupplyConfig::LDO` — the exact value that deadlocks this
    // SMPS board. It must not reappear.
    assert!(
        !src.contains("init(Default::default())"),
        "board-h7a3 must not call `embassy_stm32::init(Default::default())` — its LDO supply \
         default re-triggers the power deadlock on this direct-SMPS board. Build a `Config` and \
         set `DirectSMPS`. {}",
        adr::SMPS_SUPPLY.see()
    );
}
