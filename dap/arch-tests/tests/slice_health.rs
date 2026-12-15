//! ADR 0018: every port adapter implements `HealthCheck`, and the doctor runs at
//! least one integration check. Source-level (text) assertions, like ADR 0016's
//! `smps_supply_config`.

use dap_arch_tests::adr;
use std::path::PathBuf;

fn read(rel: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|_| panic!("read {rel}"))
}

#[test]
fn every_slice_reports_health() {
    // Every stub port adapter implements HealthCheck (the real drivers each add
    // their own as Phase E lands them; the stubs are the complete set today).
    let stub = read("core/src/stub.rs");
    for ty in [
        "StubSink",
        "StubStorage",
        "StubControls",
        "StubPower",
        "StubDisplay",
    ] {
        assert!(
            stub.contains(&format!("impl HealthCheck for {ty}")),
            "{ty} must implement HealthCheck — every port adapter reports health. {}",
            adr::SLICE_HEALTH.see()
        );
    }

    // The real storage adapter implements it too.
    let sd = read("storage-fat32/src/lib.rs");
    assert!(
        sd.contains("HealthCheck for SdStorage"),
        "SdStorage must implement HealthCheck. {}",
        adr::SLICE_HEALTH.see()
    );

    // The doctor (App::run_doctor) registers at least one integration check.
    let app = read("core/src/app.rs");
    assert!(
        app.contains("\"storage->decode\""),
        "the doctor must register >=1 integration check (storage->decode). {}",
        adr::SLICE_HEALTH.see()
    );
}
