//! `BoardControls` — the dev board's real [`Controls`] input.
//!
//! Phase 1 of the controls bring-up (see `docs/hardware/DEV-BOARD-WIRING-PLAN.md`
//! §5/§8): the on-board **B1 USER button (PC13)**, which needs no wiring. B1 is
//! **active-HIGH** (input, pull-down), so a press reads `is_high()`; the shared
//! [`dap_core::input::ButtonDecoder`] debounces it and decides Press vs LongPress.
//! The App's `map_input` turns Press into "advance selection" and LongPress into
//! "toggle the header toolbar", so a single button already drives the list +
//! toolbar on the panel.
//!
//! The rotary encoder (TIM3 QEI on PC6/PC7) and the wired buttons join here as
//! they are wired — `poll` simply gains more sources to merge.
//!
//! Pins are declared once in [`dap_hw_spec::devboard::CONTROLS`] (ADR 0007 drift
//! gate), not named ad-hoc here.

use dap_core::input::ButtonDecoder;
use dap_core::obs::{Health, HealthCheck};
use dap_core::ports::{Controls, InputEvent};
use embassy_stm32::gpio::Input;
use embassy_time::Instant;

/// Debounce window for a button line, milliseconds.
const DEBOUNCE_MS: u32 = 25;
/// Hold duration that turns a press into a long-press, milliseconds.
const LONG_PRESS_MS: u32 = 600;

/// Real [`Controls`] for the dev board. Phase 1: the on-board B1 button only.
pub struct BoardControls {
    /// B1 USER button on PC13 — active-HIGH, so `is_high()` means pressed.
    b1: Input<'static>,
    b1_decoder: ButtonDecoder,
}

impl BoardControls {
    /// Build from the configured B1 input (PC13, `Pull::Down` — active-HIGH).
    #[must_use]
    pub fn new(b1: Input<'static>) -> Self {
        Self {
            b1,
            b1_decoder: ButtonDecoder::new(DEBOUNCE_MS, LONG_PRESS_MS),
        }
    }
}

impl Controls for BoardControls {
    fn poll(&mut self) -> Option<InputEvent> {
        let now_ms = Instant::now().as_millis();
        // B1 is active-HIGH (pull-down): high == pressed, no inversion.
        self.b1_decoder.update(self.b1.is_high(), now_ms)
    }
}

impl HealthCheck for BoardControls {
    const COMPONENT: &'static str = "controls";
    fn check(&mut self) -> Health {
        // A GPIO input line has no boot-time failure mode to probe — it is always
        // available once configured.
        Health::Ok
    }
    fn last(&self) -> Health {
        Health::Ok
    }
}
