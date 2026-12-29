//! ADR 0009: banned dependencies (`epd-waveshare`, `minimp3`).
//!
//! CI also greps `cargo tree`; this checks the committed lock files, which hold
//! the same graph and need no network.

use dap_arch_tests::adr::BANNED_DEPS as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0009_no_lock_file_contains_a_banned_crate() {
    for lock in ["Cargo.lock", "dap/Cargo.lock", "eink-ui/Cargo.lock"] {
        let text = wiring::read(&ADR, lock);
        for banned in ["epd-waveshare", "minimp3"] {
            assert!(
                !text.contains(&format!("name = \"{banned}\"")),
                "{lock} contains the banned crate `{banned}`. {}",
                ADR.see()
            );
        }
    }
}
