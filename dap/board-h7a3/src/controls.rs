//! `BoardControls` — the dev board's real [`Controls`] input.
//!
//! Merges three sources into the App's [`InputEvent`] stream
//! (`docs/hardware/DEV-BOARD-WIRING-PLAN.md` §5):
//! - **Rotary encoder** (HW-040) A/B on PC6/PC7, decoded in hardware by **TIM3 in
//!   quadrature mode** ([`Qei`]); [`EncoderDecoder`] turns the running count into
//!   `Rotate(n)` detent steps.
//! - **Encoder switch** (the "scroll-button click") on PB15 — **active-low**
//!   (`is_low()` == pressed).
//! - **On-board B1 USER button** on PC13 — **active-HIGH** (`is_high()` == pressed).
//!
//! Both buttons feed a [`ButtonDecoder`] (debounce + Press/LongPress); the
//! polarity difference is normalised at the read, so `map_input` sees uniform
//! events. Pins are declared once in [`dap_hw_spec::devboard::CONTROLS`]
//! (ADR 0007 drift gate).
//!
//! **Polling model:** [`App::tick`](dap_core::app) drains `poll()` in a loop each
//! 20 ms tick. `poll()` samples all three sources **once per millisecond** (so the
//! decoders advance at a steady cadence), buffers whatever events that produced,
//! and returns them one per call until drained — then `None` ends the loop.

use dap_core::input::{ButtonDecoder, EncoderDecoder};
use dap_core::obs::{Health, HealthCheck};
use dap_core::ports::{Controls, InputEvent};
use embassy_stm32::gpio::Input;
use embassy_stm32::peripherals::TIM3;
use embassy_stm32::timer::qei::Qei;
use embassy_time::Instant;

/// Debounce window for a button line, milliseconds.
const DEBOUNCE_MS: u32 = 25;
/// Hold duration that turns a press into a long-press, milliseconds.
const LONG_PRESS_MS: u32 = 600;
/// TIM3 counts per encoder detent. TIM3 runs in x4 (both-edge) mode, so a
/// 1-cycle-per-detent EC11 yields 4 counts/detent. The HW-040's detents can rest on
/// a full cycle ("advances every other click"), so this is the knob to tune on
/// hardware if a click maps to 0 or 2 steps.
const COUNTS_PER_DETENT: i32 = 4;

/// Real [`Controls`] for the dev board: encoder + its switch + B1.
pub struct BoardControls {
    qei: Qei<'static, TIM3>,
    enc: EncoderDecoder,
    /// Encoder push-switch (PB15), active-low.
    sw: Input<'static>,
    sw_dec: ButtonDecoder,
    /// On-board B1 USER button (PC13), active-HIGH.
    b1: Input<'static>,
    b1_dec: ButtonDecoder,
    /// Last millisecond we sampled at (`u64::MAX` forces a sample on the first poll).
    last_ms: u64,
    /// Events produced by the last sample, drained one per `poll` call.
    pending: [Option<InputEvent>; 3],
    cursor: usize,
}

impl BoardControls {
    /// Build from the configured TIM3 quadrature decoder (PC6/PC7), the encoder
    /// switch input (PB15, `Pull::Up`), and the B1 input (PC13, `Pull::Down`).
    #[must_use]
    pub fn new(qei: Qei<'static, TIM3>, sw: Input<'static>, b1: Input<'static>) -> Self {
        Self {
            qei,
            enc: EncoderDecoder::new(COUNTS_PER_DETENT),
            sw,
            sw_dec: ButtonDecoder::new(DEBOUNCE_MS, LONG_PRESS_MS),
            b1,
            b1_dec: ButtonDecoder::new(DEBOUNCE_MS, LONG_PRESS_MS),
            last_ms: u64::MAX,
            pending: [None, None, None],
            cursor: 0,
        }
    }
}

impl Controls for BoardControls {
    fn poll(&mut self) -> Option<InputEvent> {
        let now = Instant::now().as_millis();
        if now != self.last_ms {
            self.last_ms = now;
            self.pending = [
                self.enc.update(self.qei.count()),
                // Encoder switch is active-low; B1 is active-HIGH.
                self.sw_dec.update(self.sw.is_low(), now),
                self.b1_dec.update(self.b1.is_high(), now),
            ];
            self.cursor = 0;
        }
        while self.cursor < self.pending.len() {
            let ev = self.pending[self.cursor].take();
            self.cursor += 1;
            if ev.is_some() {
                return ev;
            }
        }
        None
    }
}

impl HealthCheck for BoardControls {
    const COMPONENT: &'static str = "controls";
    fn check(&mut self) -> Health {
        // GPIO inputs + a timer counter have no boot-time failure mode to probe.
        Health::Ok
    }
    fn last(&self) -> Health {
        Health::Ok
    }
}
