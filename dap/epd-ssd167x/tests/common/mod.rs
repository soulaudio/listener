//! Shared SPI-capture test harness for the `epd-ssd167x` integration tests.
//!
//! `LogSpi`/`LogDc` capture every byte the driver writes, bucketed by the DC
//! pin's state at write time (DC low = command byte, DC high = data bytes,
//! coalesced into a single trailing [`Event::Data`]). `driver::<P>()` wires a
//! fresh [`Ssd167x`] to a shared log with never-fail RST/BUSY stubs
//! (`IdleOut`/`NeverBusy`), so callers don't need to budget exact BUSY-poll
//! counts.
//!
//! Used by `golden_spi.rs` (Layer 3/4: driver command-stream oracle) and
//! `pipeline.rs` (Layer 5: unified UI -> `Gray4Adapter` -> driver -> SPI e2e)
//! — both declare `mod common;` to pull this module in as part of their own
//! test binary crate (the idiomatic `tests/common/mod.rs` pattern; a bare
//! `tests/common.rs` would be compiled as its own, test-less, test binary).
use std::{cell::RefCell, rc::Rc};

use embedded_hal::digital::{ErrorType as PinErr, InputPin, OutputPin};
use embedded_hal_async::spi::{ErrorType as SpiErr, Operation, SpiDevice};
use embedded_hal_mock::eh1::delay::NoopDelay;
use epd_ssd167x::{Panel, Ssd167x};

/// One SPI command byte, or a coalesced run of data bytes (DC-bucketed).
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Command(u8),
    Data(Vec<u8>),
}

#[derive(Clone)]
struct Shared {
    log: Rc<RefCell<Vec<Event>>>,
    dc_high: Rc<RefCell<bool>>,
}

pub struct LogSpi(Shared);

#[derive(Debug)]
pub struct NoErr;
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

pub struct LogDc(Rc<RefCell<bool>>);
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
/// SPI command-stream oracle these tests check).
pub struct IdleOut;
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
pub struct NeverBusy;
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
pub type LoggedDriver<P> = Ssd167x<P, LogSpi, LogDc, IdleOut, NeverBusy, NoopDelay>;

/// Build a driver whose SPI+DC feed one shared log; RST/BUSY are never-fail stubs.
pub fn driver<P: Panel>() -> (LoggedDriver<P>, Rc<RefCell<Vec<Event>>>) {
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

pub fn cmd(c: u8) -> Event {
    Event::Command(c)
}
pub fn data(d: &[u8]) -> Event {
    Event::Data(d.to_vec())
}
