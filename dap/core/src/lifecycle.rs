//! `lifecycle` — why the device started, and what the UI should do about it.
//!
//! The DAP has two very different "starts":
//!
//! - a **cold boot** (battery inserted, the reset pin, a brown-out) — full
//!   init, and the user should see the loading screen (`screens::loading`);
//! - a **resume** from the deepest sleep (STM32 *Standby*, where RAM was lost) —
//!   the user put it down expecting to come back, so re-init the panel but skip
//!   the "first run" feel.
//!
//! (The *common* sleep — STM32 *Stop* mode, ~32 µA, RAM retained — is not a reset
//! at all: the core resumes right after the `WFI` and the main loop simply
//! continues, driven by [`crate::power::PowerService`]'s `EnterSleep`/`Wake`
//! events. This module is only about the reset-based starts, which the firmware
//! cannot otherwise tell apart.)
//!
//! This module is **hardware-agnostic and host-testable**: the board reads the
//! STM32H7 reset cause out of `RCC->RSR` (plus the `PWR` standby flag) and hands
//! it here as a small [`ResetFlags`] bitset; the classification policy lives here
//! where it can be unit-tested, not in register code. `no_std`, no alloc.
//!
//! The board-side pieces that pair with this — reading/clearing `RCC->RSR`,
//! entering Stop mode on `EnterSleep`, and arming the wake sources (the control
//! wheel/button EXTI, an RTC wakeup) — are tracked for a hardware session
//! (soulaudio/listener#117); they can't be host-tested.

/// The STM32H7 reset cause, as a board-agnostic bitset. The board sets each flag
/// from the corresponding `RCC->RSR` bit (and the `PWR` standby flag) at boot,
/// before clearing them. Several can be asserted at once — a power-on also
/// latches the brown-out and pin bits — which is why [`ResetReason::classify`]
/// applies a precedence rather than reading a single bit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResetFlags {
    /// Power-on / brown-out reset — the supply came up from nothing
    /// (`RCC_RSR.PORRSTF`). A true cold start.
    pub power_on: bool,
    /// External reset pin asserted (`RCC_RSR.PINRSTF`).
    pub pin: bool,
    /// Brown-out reset — the supply dipped through the BOR threshold
    /// (`RCC_RSR.BORRSTF`).
    pub brown_out: bool,
    /// Software reset — a firmware-requested `SYSRESETREQ` (`RCC_RSR.SFTRSTF`).
    pub software: bool,
    /// Independent/window watchdog timeout (`RCC_RSR.IWDG1RSTF`/`WWDG1RSTF`) —
    /// a hang was recovered.
    pub watchdog: bool,
    /// Resumed from Standby (the `PWR` standby flag was set on wake). RAM was
    /// lost; this is the deep-sleep resume path.
    pub standby_wake: bool,
}

/// Why the MCU began executing, classified from [`ResetFlags`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetReason {
    /// A fresh power-on (`RCC_RSR.PORRSTF`) — battery inserted or a full cycle.
    PowerOn,
    /// The external reset pin.
    Pin,
    /// A brown-out — the supply dipped below the BOR threshold.
    BrownOut,
    /// A firmware-initiated `SYSRESETREQ` reboot (e.g. after a settings change).
    Software,
    /// A watchdog timeout recovered a hang — worth surfacing in diagnostics.
    Watchdog,
    /// Resumed from Standby (deepest sleep; RAM was lost).
    StandbyWake,
    /// No flag we recognise was set (should not happen on real silicon).
    Unknown,
}

impl ResetReason {
    /// Classify the reset from the raw flags.
    ///
    /// Precedence matters because STM32H7 latches several `RCC->RSR` bits at once
    /// (a power-on also sets the brown-out and pin bits):
    ///
    /// 1. **Standby wake** first — it is the "why are we awake" answer and a
    ///    Standby exit also asserts the pin bit, so it must win.
    /// 2. **Watchdog**, then **software** — specific, informative causes that
    ///    co-occur with the generic pin bit.
    /// 3. **Brown-out**, then **power-on**, then **pin** — the cold causes, most
    ///    specific first (brown-out and power-on both set the pin bit).
    #[must_use]
    pub fn classify(f: ResetFlags) -> Self {
        if f.standby_wake {
            Self::StandbyWake
        } else if f.watchdog {
            Self::Watchdog
        } else if f.software {
            Self::Software
        } else if f.brown_out {
            Self::BrownOut
        } else if f.power_on {
            Self::PowerOn
        } else if f.pin {
            Self::Pin
        } else {
            Self::Unknown
        }
    }

    /// Whether this reset is a recovered fault (watchdog) worth flagging to the
    /// boot doctor / diagnostics even though the device came up.
    #[must_use]
    pub fn is_fault_recovery(self) -> bool {
        matches!(self, Self::Watchdog)
    }
}

/// What kind of start this is, from the UI's point of view — the coarsening of
/// [`ResetReason`] the boot flow actually branches on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootKind {
    /// A fresh power-on / pin / brown-out start: full init, show the loading screen.
    Cold,
    /// A firmware reboot or watchdog recovery: re-init and show the loading screen
    /// (treated as cold for the UI, but logged distinctly for diagnostics).
    Warm,
    /// Resumed from Standby (RAM lost): re-init the panel, but skip the loading
    /// screen — the user expects to come back where they were, not to "start up".
    Resume,
}

impl From<ResetReason> for BootKind {
    fn from(r: ResetReason) -> Self {
        match r {
            // Unknown is treated as Cold: the safe default is a full init + loading.
            ResetReason::PowerOn
            | ResetReason::Pin
            | ResetReason::BrownOut
            | ResetReason::Unknown => Self::Cold,
            ResetReason::Software | ResetReason::Watchdog => Self::Warm,
            ResetReason::StandbyWake => Self::Resume,
        }
    }
}

/// The boot flow's decision for a given [`BootKind`]: what the UI does at start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BootAction {
    /// Show the full loading screen (the Soul mark). `false` on a resume, where
    /// the user expects to return to where they were rather than see a splash.
    pub show_loading: bool,
    /// Do a full e-ink refresh (clears ghosting) rather than trusting the held
    /// image. Always true across a reset: the framebuffer is gone, so the panel
    /// must be fully repainted regardless of what it still physically shows.
    pub full_refresh: bool,
}

impl BootKind {
    /// The UI action for this boot.
    #[must_use]
    pub fn action(self) -> BootAction {
        match self {
            Self::Cold | Self::Warm => BootAction {
                show_loading: true,
                full_refresh: true,
            },
            Self::Resume => BootAction {
                show_loading: false,
                full_refresh: true,
            },
        }
    }
}

/// Convenience: classify the flags and return the UI [`BootAction`] in one step.
#[must_use]
pub fn boot_action(flags: ResetFlags) -> BootAction {
    BootKind::from(ResetReason::classify(flags)).action()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standby_wake_wins_even_with_the_pin_bit() {
        // Exiting Standby also asserts the pin reset — the standby flag must win.
        let f = ResetFlags {
            standby_wake: true,
            pin: true,
            ..ResetFlags::default()
        };
        assert_eq!(ResetReason::classify(f), ResetReason::StandbyWake);
        assert_eq!(BootKind::from(ResetReason::StandbyWake), BootKind::Resume);
        assert!(
            !boot_action(f).show_loading,
            "resume skips the loading screen"
        );
    }

    #[test]
    fn power_on_latches_pin_and_bor_but_classifies_power_on() {
        let f = ResetFlags {
            power_on: true,
            pin: true,
            brown_out: true,
            ..ResetFlags::default()
        };
        // Brown-out is more specific than power-on and is checked first.
        assert_eq!(ResetReason::classify(f), ResetReason::BrownOut);
        assert_eq!(BootKind::from(ResetReason::BrownOut), BootKind::Cold);
    }

    #[test]
    fn a_clean_power_on_without_bor_is_power_on() {
        let f = ResetFlags {
            power_on: true,
            pin: true,
            ..ResetFlags::default()
        };
        assert_eq!(ResetReason::classify(f), ResetReason::PowerOn);
        assert!(boot_action(f).show_loading);
    }

    #[test]
    fn pin_only_is_a_pin_reset() {
        let f = ResetFlags {
            pin: true,
            ..ResetFlags::default()
        };
        assert_eq!(ResetReason::classify(f), ResetReason::Pin);
        assert_eq!(BootKind::from(ResetReason::Pin), BootKind::Cold);
    }

    #[test]
    fn watchdog_outranks_the_pin_bit_and_is_a_fault() {
        let f = ResetFlags {
            watchdog: true,
            pin: true,
            ..ResetFlags::default()
        };
        assert_eq!(ResetReason::classify(f), ResetReason::Watchdog);
        assert!(ResetReason::Watchdog.is_fault_recovery());
        assert_eq!(BootKind::from(ResetReason::Watchdog), BootKind::Warm);
        // A warm reboot still shows the loading screen.
        assert!(boot_action(f).show_loading);
    }

    #[test]
    fn software_reset_is_warm() {
        let f = ResetFlags {
            software: true,
            pin: true,
            ..ResetFlags::default()
        };
        assert_eq!(ResetReason::classify(f), ResetReason::Software);
        assert!(!ResetReason::Software.is_fault_recovery());
    }

    #[test]
    fn no_flags_is_unknown_and_defaults_to_cold() {
        let f = ResetFlags::default();
        assert_eq!(ResetReason::classify(f), ResetReason::Unknown);
        assert_eq!(BootKind::from(ResetReason::Unknown), BootKind::Cold);
        // A reset always repaints: the framebuffer did not survive.
        assert!(boot_action(f).full_refresh);
    }
}
