//! ADR 0020: over-USB firmware update via embassy-boot A/B; `dap/bootloader` is
//! the one embedded crate allowed `unsafe`.

use dap_arch_tests::adr::FIRMWARE_UPDATE_EMBASSY_BOOT as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0020_the_bootloader_is_the_documented_exception() {
    let script = wiring::read(&ADR, "tools/check-forbid-unsafe.sh");
    assert!(
        script.contains("dap/bootloader"),
        "tools/check-forbid-unsafe.sh must name dap/bootloader as the one exception. {}",
        ADR.see()
    );
    let listed = script
        .lines()
        .map(str::trim)
        .any(|l| l.starts_with('"') && l.contains("dap/bootloader/"));
    assert!(
        !listed,
        "dap/bootloader is listed as a forbid(unsafe) crate, but it is the exception. {}",
        ADR.see()
    );
    wiring::assert_contains(
        &ADR,
        "dap/bootloader/Cargo.toml",
        "embassy-boot",
        "the bootloader is built on embassy-boot",
    );
}
