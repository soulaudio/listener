//! Golden SPI command-stream e2e: assert the driver's emitted command/data stream
//! matches the SSD1677 datasheet + Waveshare `EPD_3in7` oracle (the corrected values).
//!
//! `LogSpi`/`LogDc` capture every byte the driver writes, bucketed by the DC pin's
//! state at write time (DC low = command byte, DC high = data bytes, coalesced into
//! a single trailing `Event::Data`). This is Layer 3 (command/argument structure)
//! plus Layer 1 (bit-packing, observed via the length — and for one test, the exact
//! bytes — of the `0x24` `WriteRamBW` flush): see `tests/render.rs`'s header comment,
//! which explicitly defers framebuffer byte-packing assertions to this file, since
//! the driver's framebuffer is private and only observable through the SPI stream.
use std::{cell::RefCell, rc::Rc};

use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};
use embedded_hal::digital::{ErrorType as PinErr, InputPin, OutputPin};
use embedded_hal_async::spi::{ErrorType as SpiErr, Operation, SpiDevice};
use embedded_hal_mock::eh1::delay::NoopDelay;
use epd_ssd167x::{DisplayDriver, Gdem0397t81p, Panel, Ssd167x, Waveshare37};

#[derive(Debug, Clone, PartialEq)]
enum Event {
    Command(u8),
    Data(Vec<u8>),
}

#[derive(Clone)]
struct Shared {
    log: Rc<RefCell<Vec<Event>>>,
    dc_high: Rc<RefCell<bool>>,
}

struct LogSpi(Shared);

#[derive(Debug)]
struct NoErr;
impl embedded_hal_async::spi::Error for NoErr {
    fn kind(&self) -> embedded_hal_async::spi::ErrorKind {
        embedded_hal_async::spi::ErrorKind::Other
    }
}
impl SpiErr for LogSpi {
    type Error = NoErr;
}
impl SpiDevice<u8> for LogSpi {
    async fn transaction(&mut self, ops: &mut [Operation<'_, u8>]) -> Result<(), NoErr> {
        for op in ops {
            if let Operation::Write(buf) = op {
                let mut log = self.0.log.borrow_mut();
                if *self.0.dc_high.borrow() {
                    // data: coalesce into the trailing Data event
                    if let Some(Event::Data(d)) = log.last_mut() {
                        d.extend_from_slice(buf);
                    } else {
                        log.push(Event::Data(buf.to_vec()));
                    }
                } else {
                    for &b in buf.iter() {
                        log.push(Event::Command(b));
                    }
                }
            }
        }
        Ok(())
    }
}

struct LogDc(Rc<RefCell<bool>>);
impl PinErr for LogDc {
    type Error = core::convert::Infallible;
}
impl OutputPin for LogDc {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        *self.0.borrow_mut() = false;
        Ok(())
    }
    fn set_high(&mut self) -> Result<(), Self::Error> {
        *self.0.borrow_mut() = true;
        Ok(())
    }
}

/// RST stub: accepts the `hardware_reset` set_high/set_low/set_high sequence
/// without recording or asserting anything (RST toggling is irrelevant to the
/// SPI command-stream oracle this file checks).
struct IdleOut;
impl PinErr for IdleOut {
    type Error = core::convert::Infallible;
}
impl OutputPin for IdleOut {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
    fn set_high(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// BUSY stub that always reports LOW (idle), so every `wait_busy` call resolves
/// on its first poll regardless of how many times the exercised operation calls
/// it. This sidesteps needing an exact per-operation BUSY-poll budget (the brief's
/// documented soft spot) — `embedded_hal_mock::eh1::digital::Mock` requires exact
/// expectation counts *and* an explicit `.done()` before drop (panics otherwise),
/// which fights a shared-log test harness that never gets a chance to call it.
struct NeverBusy;
impl PinErr for NeverBusy {
    type Error = core::convert::Infallible;
}
impl InputPin for NeverBusy {
    fn is_high(&mut self) -> Result<bool, Self::Error> {
        Ok(false)
    }
    fn is_low(&mut self) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

/// Driver instance wired to a [`LogSpi`]/[`LogDc`] pair, with never-fail RST/BUSY stubs.
type LoggedDriver<P> = Ssd167x<P, LogSpi, LogDc, IdleOut, NeverBusy, NoopDelay>;

/// Build a driver whose SPI+DC feed one shared log; RST/BUSY are never-fail stubs.
fn driver<P: Panel>() -> (LoggedDriver<P>, Rc<RefCell<Vec<Event>>>) {
    let shared = Shared {
        log: Rc::new(RefCell::new(vec![])),
        dc_high: Rc::new(RefCell::new(false)),
    };
    let log = shared.log.clone();
    (
        Ssd167x::new(
            LogSpi(shared.clone()),
            LogDc(shared.dc_high.clone()),
            IdleOut,
            NeverBusy,
            NoopDelay,
        ),
        log,
    )
}

fn cmd(c: u8) -> Event {
    Event::Command(c)
}
fn data(d: &[u8]) -> Event {
    Event::Data(d.to_vec())
}

// ---------------------------------------------------------------------------
// GDEM0397T81P (Good Display 800x480) — init
// ---------------------------------------------------------------------------

#[tokio::test]
async fn gdem_init_matches_oracle() {
    // `init` makes 3 `wait_busy` calls (SW reset + 2 auto-writes); `NeverBusy`
    // resolves each on its first poll, so no explicit budget is needed here.
    let (mut drv, log) = driver::<Gdem0397t81p>();
    drv.init().await.unwrap();
    let got = log.borrow().clone();
    assert_eq!(
        got,
        vec![
            cmd(0x12),
            cmd(0x18),
            data(&[0x80]),
            cmd(0x0C),
            data(&[0xAE, 0xC7, 0xC3, 0xC0, 0x80]),
            cmd(0x01),
            data(&[0xDF, 0x01, 0x00]), // byte C = 0x00 (fixed)
            cmd(0x3C),
            data(&[0x01]),
            cmd(0x11),
            data(&[0x01]),
            cmd(0x44),
            data(&[0x00, 0x00, 0x1F, 0x03]), // X 0..799 PIXELS (fixed)
            cmd(0x45),
            data(&[0xDF, 0x01, 0x00, 0x00]),
            cmd(0x4E),
            data(&[0x00, 0x00]),
            cmd(0x4F),
            data(&[0xDF, 0x01]),
            cmd(0x46),
            data(&[0xF7]),
            cmd(0x47),
            data(&[0xF7]),
        ]
    );
}

// ---------------------------------------------------------------------------
// GDEM0397T81P — full / fast / partial refresh
// ---------------------------------------------------------------------------

#[tokio::test]
async fn gdem_full_refresh_tail() {
    let (mut drv, log) = driver::<Gdem0397t81p>();
    drv.refresh_full().await.unwrap();
    let got = log.borrow().clone();
    // set_full_window (4 cmd+data pairs = 8 events) precedes the flush; assert
    // only the tail: cmd(0x24) + Data(48_000) + cmd(0x21),data + cmd(0x22),data + cmd(0x20).
    assert!(
        got.len() >= 7,
        "expected at least 7 trailing events, got {got:?}"
    );
    let tail = &got[got.len() - 7..];
    assert_eq!(tail[0], cmd(0x24));
    match &tail[1] {
        Event::Data(d) => assert_eq!(
            d.len(),
            48_000,
            "WriteRamBW flush must be exactly 48,000 bytes"
        ),
        other => panic!("expected Data event after cmd(0x24), got {other:?}"),
    }
    assert_eq!(
        &tail[2..],
        &[
            cmd(0x21),
            data(&[0x40, 0x00]),
            cmd(0x22),
            data(&[0xF7]),
            cmd(0x20),
        ]
    );
}

#[tokio::test]
async fn gdem_full_refresh_packs_pixel_msb_first() {
    // Layer 1: a single black pixel at (0,0) must clear bit 7 of byte 0 of the
    // flushed WriteRamBW payload (1bpp, MSB-first, 1=white/0=black), matching the
    // byte-packing already locked at the unit level in `driver.rs`'s
    // `test_full_refresh_pixel_data` — observed here through the actual SPI bytes.
    let (mut drv, log) = driver::<Gdem0397t81p>();
    drv.draw_iter(core::iter::once(Pixel(Point::new(0, 0), BinaryColor::On)))
        .unwrap();
    drv.refresh_full().await.unwrap();
    let got = log.borrow().clone();
    let tail = &got[got.len() - 7..];
    match &tail[1] {
        Event::Data(d) => {
            assert_eq!(d.len(), 48_000);
            assert_eq!(d[0], 0x7F, "pixel (0,0) black -> bit 7 of byte 0 clear");
            assert_eq!(d[1], 0xFF, "remaining bytes stay white");
        }
        other => panic!("expected Data event after cmd(0x24), got {other:?}"),
    }
}

#[tokio::test]
async fn gdem_fast_uses_0xc7() {
    let (mut drv, log) = driver::<Gdem0397t81p>();
    drv.refresh_fast().await.unwrap();
    let got = log.borrow().clone();
    assert!(got.len() >= 3);
    let tail = &got[got.len() - 3..];
    assert_eq!(tail, &[cmd(0x22), data(&[0xC7]), cmd(0x20)]);
}

#[tokio::test]
async fn gdem_partial_area_window_and_dual_plane() {
    let (mut drv, log) = driver::<Gdem0397t81p>();
    drv.refresh_partial_area(Rectangle::new(Point::new(8, 10), Size::new(16, 10)))
        .await
        .unwrap();
    let got = log.borrow().clone();
    assert_eq!(
        got,
        vec![
            cmd(0x11),
            data(&[0x01]),
            cmd(0x44),
            data(&[0x08, 0x00, 0x17, 0x00]),
            cmd(0x45),
            data(&[0xD5, 0x01, 0xCC, 0x01]),
            cmd(0x4E),
            data(&[0x08, 0x00]),
            cmd(0x4F),
            data(&[0xD5, 0x01]),
            cmd(0x24),
            data(&[0xFF; 20]),
            cmd(0x22),
            data(&[0xCF]),
            cmd(0x20),
            // dual-plane differential baseline sync (0x26, same window)
            cmd(0x4E),
            data(&[0x08, 0x00]),
            cmd(0x4F),
            data(&[0xD5, 0x01]),
            cmd(0x26),
            data(&[0xFF; 20]),
        ]
    );
}

// ---------------------------------------------------------------------------
// Waveshare37 (Waveshare 3.7" 280x480, MCU-loaded LUTs)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn waveshare37_init_x_window() {
    let (mut drv, log) = driver::<Waveshare37>();
    drv.init().await.unwrap();
    let got = log.borrow().clone();
    let idx = got
        .iter()
        .position(|e| *e == cmd(0x44))
        .expect("0x44 SetRamXRange must be emitted");
    assert_eq!(
        got[idx + 1],
        data(&[0x00, 0x00, 0x17, 0x01]),
        "XEA = WIDTH-1 = 279 (0x0117) matches the Waveshare EPD_3in7 reference"
    );
}

#[tokio::test]
async fn waveshare37_full_refresh_emits_lut_before_update_ctrl2() {
    let (mut drv, log) = driver::<Waveshare37>();
    drv.refresh_full().await.unwrap();
    let got = log.borrow().clone();
    let lut_idx = got
        .iter()
        .position(|e| *e == cmd(0x32))
        .expect("0x32 LUT load must be emitted (Waveshare37::LUTS = Some)");
    let ctrl2_idx = got
        .iter()
        .position(|e| *e == cmd(0x22))
        .expect("0x22 DisplayUpdateCtrl2 must be emitted");
    assert!(
        lut_idx < ctrl2_idx,
        "LUT load (0x32) must precede DisplayUpdateCtrl2 (0x22)"
    );
    match &got[lut_idx + 1] {
        Event::Data(d) => assert_eq!(d.len(), 105, "LUT payload must be the 105-byte GC waveform"),
        other => panic!("expected Data event after cmd(0x32), got {other:?}"),
    }
}

#[tokio::test]
async fn waveshare37_fast_emits_lut_before_update_ctrl2() {
    let (mut drv, log) = driver::<Waveshare37>();
    drv.refresh_fast().await.unwrap();
    let got = log.borrow().clone();
    let lut_idx = got
        .iter()
        .position(|e| *e == cmd(0x32))
        .expect("0x32 LUT load must be emitted (Waveshare37::LUTS = Some)");
    let ctrl2_idx = got
        .iter()
        .position(|e| *e == cmd(0x22))
        .expect("0x22 DisplayUpdateCtrl2 must be emitted");
    assert!(
        lut_idx < ctrl2_idx,
        "LUT load (0x32) must precede DisplayUpdateCtrl2 (0x22)"
    );
    match &got[lut_idx + 1] {
        Event::Data(d) => assert_eq!(d.len(), 105, "LUT payload must be the 105-byte DU waveform"),
        other => panic!("expected Data event after cmd(0x32), got {other:?}"),
    }
}

#[tokio::test]
async fn waveshare37_partial_emits_lut_before_update_ctrl2() {
    let (mut drv, log) = driver::<Waveshare37>();
    drv.refresh_partial_area(Rectangle::new(Point::new(0, 0), Size::new(16, 10)))
        .await
        .unwrap();
    let got = log.borrow().clone();
    let lut_idx = got
        .iter()
        .position(|e| *e == cmd(0x32))
        .expect("0x32 LUT load must be emitted (Waveshare37::LUTS = Some)");
    let ctrl2_idx = got
        .iter()
        .position(|e| *e == cmd(0x22))
        .expect("0x22 DisplayUpdateCtrl2 must be emitted");
    assert!(
        lut_idx < ctrl2_idx,
        "LUT load (0x32) must precede DisplayUpdateCtrl2 (0x22)"
    );
    match &got[lut_idx + 1] {
        Event::Data(d) => assert_eq!(d.len(), 105, "LUT payload must be the 105-byte A2 waveform"),
        other => panic!("expected Data event after cmd(0x32), got {other:?}"),
    }
}
