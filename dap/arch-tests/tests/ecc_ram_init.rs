//! ADR 0015: the firmware zero-inits RAM at boot so the STM32H7A3's ECC-protected
//! AXI SRAM doesn't bus-fault on a cold-boot read. The fix is cortex-m-rt's
//! `zero-init-ram` feature plus `_ram_start`/`_ram_end` in memory.x; this gate
//! asserts both stay in place so a dependency bump or a memory.x edit can't
//! silently reintroduce the first-silicon HardFault. Text-only (no toolchain).

use dap_arch_tests::adr;
use std::path::PathBuf;

fn board() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../board-h7a3")
}

#[test]
fn the_firmware_zero_inits_ecc_ram() {
    let cargo = std::fs::read_to_string(board().join("Cargo.toml")).expect("board-h7a3 Cargo.toml");
    assert!(
        cargo.contains("zero-init-ram"),
        "board-h7a3's cortex-m-rt must enable `zero-init-ram` (ECC RAM is uninitialized at cold \
         boot and faults otherwise). {}",
        adr::ZERO_INIT_RAM.see()
    );

    let mem = std::fs::read_to_string(board().join("memory.x")).expect("board-h7a3 memory.x");
    assert!(
        mem.contains("_ram_start") && mem.contains("_ram_end"),
        "memory.x must define `_ram_start`/`_ram_end` for zero-init-ram to know the RAM span. {}",
        adr::ZERO_INIT_RAM.see()
    );
}
