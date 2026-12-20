//! Debounce + press/long-press decoding for a single button line.
//!
//! The board samples a GPIO at its tick rate and feeds the already-normalised
//! "pressed" level (true = pressed, whatever the electrical polarity — so B1's
//! active-HIGH line and an active-LOW wired button both arrive as `true =
//! pressed`) plus a millisecond clock into [`ButtonDecoder::update`]. The decoder
//! debounces the raw level and emits [`InputEvent::Press`] on a short
//! press-and-release or [`InputEvent::LongPress`] once a hold crosses the
//! long-press threshold.
//!
//! Pure and host-testable: no HAL and no clock of its own — the board owns the
//! GPIO read and the time source, exactly as [`crate::ports::Controls`] requires
//! ("a board driver … owns debouncing … and the long-press timing threshold").

use crate::ports::InputEvent;

/// Decodes one debounced button line into [`InputEvent::Press`] /
/// [`InputEvent::LongPress`]. One per physical button.
#[derive(Debug, Clone)]
pub struct ButtonDecoder {
    debounce_ms: u32,
    long_ms: u32,
    /// Last raw sample fed in.
    raw: bool,
    /// Last debounced (accepted) level.
    stable: bool,
    /// When `raw` last flipped — the debounce window is measured from here.
    changed_ms: u64,
    /// When the current stable press began (`None` while released).
    pressed_ms: Option<u64>,
    /// Whether a [`InputEvent::LongPress`] has already fired for this hold.
    long_fired: bool,
}

impl ButtonDecoder {
    /// `debounce_ms` = how long a raw level must hold steady to be accepted;
    /// `long_ms` = hold duration (from the debounced press) that turns a press
    /// into a long-press.
    #[must_use]
    pub const fn new(debounce_ms: u32, long_ms: u32) -> Self {
        Self {
            debounce_ms,
            long_ms,
            raw: false,
            stable: false,
            changed_ms: 0,
            pressed_ms: None,
            long_fired: false,
        }
    }

    /// Feed one sample: `pressed` = normalised button level (`true` = pressed),
    /// `now_ms` = monotonic milliseconds. Returns an event the moment one is
    /// decided — at most one per call. Safe to call several times with the same
    /// `now_ms` (e.g. if the caller drains in a loop): only a genuine edge or a
    /// crossed threshold yields an event, repeats return `None`.
    pub fn update(&mut self, pressed: bool, now_ms: u64) -> Option<InputEvent> {
        // A bouncing line keeps flipping `raw`, each flip restarting the window,
        // so `stable` only commits once the level truly settles.
        if pressed != self.raw {
            self.raw = pressed;
            self.changed_ms = now_ms;
        }

        // Accept the raw level once it has held past the debounce window.
        if self.stable != self.raw
            && now_ms.saturating_sub(self.changed_ms) >= u64::from(self.debounce_ms)
        {
            self.stable = self.raw;
            if self.stable {
                // Press accepted — arm it; the event is decided on release (short)
                // or when the hold crosses the long-press threshold below.
                self.pressed_ms = Some(now_ms);
                self.long_fired = false;
            } else {
                // Release accepted — a press that never became a long-press emits a
                // short Press now.
                let short = self.pressed_ms.is_some() && !self.long_fired;
                self.pressed_ms = None;
                if short {
                    return Some(InputEvent::Press);
                }
            }
        }

        // Held past the threshold → exactly one LongPress, mid-hold (so the user
        // gets feedback without waiting for release).
        if self.stable && !self.long_fired {
            if let Some(t) = self.pressed_ms {
                if now_ms.saturating_sub(t) >= u64::from(self.long_ms) {
                    self.long_fired = true;
                    return Some(InputEvent::LongPress);
                }
            }
        }

        None
    }
}

/// Decodes a quadrature encoder's running hardware count into
/// [`InputEvent::Rotate`] detent steps.
///
/// The board reads the timer's QEI counter each poll and feeds it here; the
/// decoder tracks the wrap-safe delta over the 16-bit counter, accumulates
/// sub-detent counts, and emits `Rotate(n)` once a whole detent (or more) has
/// turned. Pure and host-testable — the timer read is the board's job.
#[derive(Debug, Clone)]
pub struct EncoderDecoder {
    /// Hardware counts per mechanical detent (e.g. 4 for an x4-mode timer reading a
    /// 1-cycle-per-detent EC11). Tuned per encoder on hardware.
    counts_per_detent: i32,
    last: u16,
    accum: i32,
}

impl EncoderDecoder {
    /// `counts_per_detent` = timer counts in one mechanical click (≥ 1).
    #[must_use]
    pub const fn new(counts_per_detent: i32) -> Self {
        Self {
            counts_per_detent,
            last: 0,
            accum: 0,
        }
    }

    /// Feed the encoder's current running count. Returns `Rotate(n)` when the net
    /// rotation since the last event crosses one or more detents (`n` sign =
    /// direction); `None` for no movement or a sub-detent nudge.
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    pub fn update(&mut self, count: u16) -> Option<InputEvent> {
        // Wrap-safe signed delta over the 16-bit counter: reinterpret the u16
        // wrapping difference as i16 (so 0xFFFC reads as -4), then widen.
        let delta = i32::from(count.wrapping_sub(self.last) as i16);
        self.last = count;
        if delta == 0 {
            return None;
        }
        self.accum += delta;
        let cpd = self.counts_per_detent.max(1);
        let detents = self.accum / cpd;
        if detents == 0 {
            return None;
        }
        self.accum -= detents * cpd;
        Some(InputEvent::Rotate(detents.clamp(-127, 127) as i8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 20 ms debounce, 500 ms long-press — the board's intended values.
    fn dec() -> ButtonDecoder {
        ButtonDecoder::new(20, 500)
    }

    #[test]
    fn idle_line_emits_nothing() {
        let mut d = dec();
        for t in (0..200).step_by(20) {
            assert_eq!(d.update(false, t), None);
        }
    }

    #[test]
    fn short_press_emits_press_on_release() {
        let mut d = dec();
        assert_eq!(d.update(true, 0), None); // raw rising edge, not yet debounced
        assert_eq!(d.update(true, 20), None); // press accepted, armed — no event yet
        assert_eq!(d.update(true, 100), None); // still held, below long threshold
        assert_eq!(d.update(false, 120), None); // raw falling edge
        assert_eq!(d.update(false, 140), Some(InputEvent::Press)); // release accepted → Press
    }

    #[test]
    fn long_hold_emits_one_longpress_then_silent_release() {
        let mut d = dec();
        assert_eq!(d.update(true, 0), None);
        assert_eq!(d.update(true, 20), None); // press accepted at t=20
        assert_eq!(d.update(true, 400), None); // 380 ms < 500
        assert_eq!(d.update(true, 520), Some(InputEvent::LongPress)); // 500 ms → LongPress
        assert_eq!(d.update(true, 600), None); // already fired
        assert_eq!(d.update(false, 620), None); // release — no Press (long consumed it)
        assert_eq!(d.update(false, 640), None);
    }

    #[test]
    fn bounce_within_window_never_commits_a_press() {
        let mut d = dec();
        assert_eq!(d.update(true, 0), None);
        assert_eq!(d.update(false, 5), None);
        assert_eq!(d.update(true, 10), None);
        assert_eq!(d.update(false, 15), None);
        assert_eq!(d.update(false, 40), None); // settled low, never held → no event
        assert_eq!(d.update(false, 60), None);
    }

    #[test]
    fn press_released_before_debounce_is_ignored() {
        let mut d = dec();
        assert_eq!(d.update(true, 0), None);
        assert_eq!(d.update(true, 10), None); // only 10 ms, below the 20 ms window
        assert_eq!(d.update(false, 12), None); // released before the press committed
        assert_eq!(d.update(false, 40), None);
    }

    #[test]
    fn two_distinct_presses_each_emit() {
        let mut d = dec();
        assert_eq!(d.update(true, 0), None);
        assert_eq!(d.update(true, 20), None);
        assert_eq!(d.update(false, 40), None);
        assert_eq!(d.update(false, 60), Some(InputEvent::Press)); // first
        assert_eq!(d.update(true, 200), None);
        assert_eq!(d.update(true, 220), None);
        assert_eq!(d.update(false, 240), None);
        assert_eq!(d.update(false, 260), Some(InputEvent::Press)); // second
    }

    #[test]
    fn encoder_emits_a_detent_per_four_counts() {
        let mut e = EncoderDecoder::new(4);
        assert_eq!(e.update(0), None);
        assert_eq!(e.update(4), Some(InputEvent::Rotate(1)));
        assert_eq!(e.update(6), None); // +2, sub-detent accumulates
        assert_eq!(e.update(8), Some(InputEvent::Rotate(1))); // +2 more = one detent
        assert_eq!(e.update(16), Some(InputEvent::Rotate(2))); // +8 = two detents at once
    }

    #[test]
    fn encoder_decodes_reverse() {
        let mut e = EncoderDecoder::new(4);
        assert_eq!(e.update(0), None);
        assert_eq!(e.update(8), Some(InputEvent::Rotate(2)));
        assert_eq!(e.update(4), Some(InputEvent::Rotate(-1)));
        assert_eq!(e.update(0), Some(InputEvent::Rotate(-1)));
    }

    #[test]
    fn encoder_is_wrap_safe_across_the_16bit_counter() {
        let mut e = EncoderDecoder::new(4);
        assert_eq!(e.update(0), None);
        assert_eq!(e.update(65_532), Some(InputEvent::Rotate(-1))); // -4, wrapped down
        assert_eq!(e.update(0), Some(InputEvent::Rotate(1))); // +4, wrapped up
    }
}
