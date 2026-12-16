//! Layer 5 — unified UI -> `Gray4Adapter` -> `Ssd167x` -> golden SPI e2e.
//!
//! One unbroken pipeline: draw a `Gray4` scene through [`Gray4Adapter`] into
//! the `Ssd167x` driver (sharing the Task 4 `LogSpi`/`LogDc` capture harness
//! via `tests/common/mod.rs`), flush it, and assert the resulting SPI
//! command stream against the same golden oracle `golden_spi.rs` locks at
//! the driver layer alone. This is the full slice: `Gray4` UI primitives ->
//! `Gray4`->`BinaryColor` luma thresholding (the adapter) -> 1bpp
//! framebuffer packing -> SSD1677 command/data bytes (the driver).

mod common;

use embedded_graphics::{
    pixelcolor::Gray4,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use epd_ssd167x::{DisplayDriver, Gdem0397t81p, Gray4Adapter};

use common::{cmd, data, driver, Event};

/// Full-refresh pipeline: a `Gray4` scene drawn through the adapter must
/// flush a 48,000-byte `WriteRamBW` payload and end the SPI stream with the
/// full-refresh oracle tail (`0x22`<-`0xF7`, then `0x20`).
#[tokio::test]
async fn full_refresh_pipeline_matches_golden_tail() {
    let (drv, log) = driver::<Gdem0397t81p>();
    let mut ui = Gray4Adapter::new(drv);

    // A progress-bar-like band: a filled Gray4::BLACK rectangle drawn through
    // the Gray4 adapter (not the driver's native BinaryColor DrawTarget).
    Rectangle::new(Point::new(0, 0), Size::new(64, 16))
        .into_styled(PrimitiveStyle::with_fill(Gray4::BLACK))
        .draw(&mut ui)
        .unwrap();

    ui.inner_mut().refresh_full().await.unwrap();

    let got = log.borrow().clone();

    // The flushed WriteRamBW (0x24) payload must be exactly 48,000 bytes
    // (800x480 / 8, the Gdem0397t81p framebuffer size) — the adapter must
    // not change the driver's wire format, regardless of what was drawn.
    let idx24 = got
        .iter()
        .position(|e| *e == cmd(0x24))
        .expect("0x24 WriteRamBW must be emitted");
    match &got[idx24 + 1] {
        Event::Data(d) => {
            assert_eq!(
                d.len(),
                48_000,
                "WriteRamBW flush must be exactly 48,000 bytes"
            );

            // End-to-end pixel-value proof: the scene's top-left 8 pixels
            // (x=0..7, y=0) are drawn with `Gray4::BLACK` *through the
            // adapter*. `Gray4Adapter` thresholds luma 0 < 8 -> `BinaryColor::On`,
            // and the driver packs 1bpp MSB-first with On (black) -> bit 0,
            // Off (white) -> bit 1. So byte 0 of the flushed framebuffer must
            // be 0x00 — proving `Gray4::BLACK` survives the full
            // UI -> adapter -> driver -> SPI path as a black byte on the
            // wire, not just a length/window match.
            assert_eq!(
                d[0], 0x00,
                "top-left byte must be 0x00 (8 black pixels from Gray4::BLACK)"
            );
        }
        other => panic!("expected Data event after cmd(0x24), got {other:?}"),
    }

    // The stream must end with the full-refresh oracle tail: DisplayUpdateCtrl2
    // (0x22) with the OTP full-refresh byte (0xF7), then MasterActivation (0x20).
    assert!(
        got.len() >= 3,
        "expected at least 3 trailing events, got {got:?}"
    );
    let tail = &got[got.len() - 3..];
    assert_eq!(tail, &[cmd(0x22), data(&[0xF7]), cmd(0x20)]);
}

/// Partial-refresh pipeline: after a small `Gray4` change drawn through the
/// adapter, the dirty rect's RAM window (`0x44`/`0x45`) and `WriteRamBW`
/// payload length must match the dirty `Rectangle` exactly, driven
/// end-to-end through the same adapter/driver pair.
#[tokio::test]
async fn partial_refresh_pipeline_matches_dirty_window() {
    let (drv, log) = driver::<Gdem0397t81p>();
    let mut ui = Gray4Adapter::new(drv);

    // Initial scene, unrelated to the dirty area exercised below.
    Rectangle::new(Point::new(0, 0), Size::new(64, 16))
        .into_styled(PrimitiveStyle::with_fill(Gray4::BLACK))
        .draw(&mut ui)
        .unwrap();
    ui.inner_mut().refresh_full().await.unwrap();

    // A small change elsewhere on the panel. `refresh_partial_area` requires
    // the area to be 8-aligned on X and width; x=8, w=16 satisfies that.
    let dirty = Rectangle::new(Point::new(8, 100), Size::new(16, 8));
    dirty
        .into_styled(PrimitiveStyle::with_fill(Gray4::BLACK))
        .draw(&mut ui)
        .unwrap();

    let before = log.borrow().len();
    ui.inner_mut().refresh_partial_area(dirty).await.unwrap();
    let got = log.borrow().clone();
    let new_events = &got[before..];

    // 0x44 SetRamXRange: x=8, w=16 -> RAM-X pixels 8..=23 (X_OFFSET=0).
    let idx44 = new_events
        .iter()
        .position(|e| *e == cmd(0x44))
        .expect("0x44 SetRamXRange must be emitted");
    assert_eq!(new_events[idx44 + 1], data(&[0x08, 0x00, 0x17, 0x00]));

    // 0x45 SetRamYRange: logical y=100..=107 -> RAM y=379..=372 (reversed
    // scan: y_ram = HEIGHT-1-y = 479-y).
    let idx45 = new_events
        .iter()
        .position(|e| *e == cmd(0x45))
        .expect("0x45 SetRamYRange must be emitted");
    assert_eq!(new_events[idx45 + 1], data(&[0x7B, 0x01, 0x74, 0x01]));

    // 0x24 WriteRamBW payload length must equal (w/8)*h = (16/8)*8 = 16 bytes.
    let idx24 = new_events
        .iter()
        .position(|e| *e == cmd(0x24))
        .expect("0x24 WriteRamBW must be emitted");
    match &new_events[idx24 + 1] {
        Event::Data(d) => assert_eq!(
            d.len(),
            16,
            "partial WriteRamBW payload must be (w/8)*h bytes"
        ),
        other => panic!("expected Data event after cmd(0x24), got {other:?}"),
    }
}
