//! The boot `Doctor` over a full stub-backed `App`, run on the host.
//!
//! `App::run_doctor` aggregates the five unit health checks plus the
//! `storage->decode` integration check; `App::system_health` reports the cached
//! unit states with no I/O. This mirrors exactly what `board-h7a3` runs at boot.
//!
//! It lives in `dap-sim` rather than `dap-core` because constructing a
//! stub-backed `App` is edge/harness wiring: a `dap-core` slice may not name the
//! `stub` adapters (`dap-arch-tests`' `firmware_layering::
//! slices_talk_to_each_other_only_through_ports`), but a host harness is exactly
//! where substituting adapters is the point.

use dap_core::app::{App, AppConfig};
use dap_core::diagnostics::Code;
use dap_core::obs::Health;
use dap_core::stub::{StubControls, StubDisplay, StubPower, StubSink, StubStorage};

/// A full `App` wired from the no-op stub adapters. `StubStorage::open` always
/// fails (`NoMedia`), so the `storage->decode` integration check fails while every
/// unit check is `Ok` — the exact split this test asserts.
fn stub_app() -> App<StubSink, StubStorage, [i32; 16], StubPower, StubControls, StubDisplay, 0> {
    App::new(
        StubSink,
        StubStorage,
        StubPower,
        StubControls,
        StubDisplay,
        AppConfig::default(),
        || [0i32; 16],
    )
}

#[test]
fn run_doctor_passes_units_but_fails_storage_integration_on_stub_media() {
    let mut app = stub_app();
    let h = app.run_doctor();

    // The five unit checks pass (stubs report Ok); the integration check fails
    // because StubStorage has no media to open.
    let integ = h
        .iter()
        .find(|(name, _)| *name == "storage->decode")
        .map(|(_, hh)| hh);
    assert_eq!(integ, Some(Health::Failed(Code::DecodeOpenFailed)));
    assert_eq!(h.worst(), Health::Failed(Code::DecodeOpenFailed));

    // The live rollup (cached `last()`, no I/O) shows every unit Ok.
    let live = app.system_health();
    assert!(live
        .iter()
        .filter(|(n, _)| *n != "storage->decode")
        .all(|(_, hh)| hh.is_ok()));
}
