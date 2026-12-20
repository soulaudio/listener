//! Hand-authored pin profile for the **NUCLEO-H7A3ZI-Q bring-up board**.
//!
//! The production board's pins are a schematic fact, generated from the `.ato`
//! design into [`crate::pinmap`]. The NUCLEO dev board has no `.ato` — it is
//! hand-wired with jumpers — so its pin assignments live here, hand-authored and
//! **gated** (ADR 0007): `board-h7a3` reads its dev-board pins only from this
//! profile, and `the_devboard_pins_the_board_uses_are_declared_in_the_profile`
//! (in `dap-arch-tests`) fails the build if the board names a pin this profile
//! does not. Re-wiring is a one-line edit here, in a reviewable diff.
//!
//! Pin designators are `&str` (matching [`crate::pinmap`]); this crate carries no
//! deps and stays `no_std`.

/// One dev-board signal → MCU pin, with the physical header hole it is wired to.
#[derive(Debug, Clone, Copy)]
pub struct DevPin {
    /// Signal name, e.g. `"SCK"`.
    pub signal: &'static str,
    /// STM32 pin designator, e.g. `"PC10"`.
    pub pin: &'static str,
    /// Physical dev-board header location, e.g. `"CN8-6"`.
    pub header: &'static str,
}

impl DevPin {
    /// The pin a signal is on, or `None` if this profile does not declare it.
    #[must_use]
    pub fn lookup(profile: &[DevPin], signal: &str) -> Option<&'static str> {
        let mut i = 0;
        while i < profile.len() {
            if str_eq(profile[i].signal, signal) {
                return Some(profile[i].pin);
            }
            i += 1;
        }
        None
    }
}

/// Byte compare so the lookup stays `const`-friendly and dep-free, mirroring
/// [`crate::pinmap`]'s own `str_eq`.
fn str_eq(a: &str, b: &str) -> bool {
    a.as_bytes() == b.as_bytes()
}

/// microSD card over **SPI3**, wired on the black **CN8** Zio header (the SDMMC
/// row). SCK/MISO/MOSI are SPI3's PC10/PC11/PC12 alternate-function pins
/// (SDMMC_D2/D3/CK, broken out directly on CN8 with no solder bridge — UM2408
/// Rev 6 §CN8); CS is a plain GPIO on PC9. See
/// `docs/hardware/BOARD-H7A3-REFERENCE.md`.
pub const SD_SPI3: &[DevPin] = &[
    DevPin {
        signal: "CS",
        pin: "PC9",
        header: "CN8-4",
    },
    DevPin {
        signal: "SCK",
        pin: "PC10",
        header: "CN8-6",
    },
    DevPin {
        signal: "MISO",
        pin: "PC11",
        header: "CN8-8",
    },
    DevPin {
        signal: "MOSI",
        pin: "PC12",
        header: "CN8-10",
    },
];

/// USB device pins (#100): the OTG-FS DM/DP routed to the user-USB connector
/// **CN13** (a Micro-AB receptacle) via the default-ON solder bridges SB27
/// (PA11 = DM) / SB26 (PA12 = DP) — see `docs/hardware/BOARD-H7A3-REFERENCE.md`.
/// Unlike [`SD_SPI3`] these are board-internal routes, not Zio-header jumpers,
/// but they are declared here so ADR 0007's pin-drift gate covers every pin the
/// firmware names. embassy owns the AF config at runtime (`Driver::new_fs`); the
/// board logs this at boot as the single-source record. Production swaps CN13
/// (Micro-AB) for USB-C — a connector change only (`dap_hw_spec::usb`), not a
/// pin-logic change.
pub const USB_CN13: &[DevPin] = &[
    DevPin {
        signal: "DM",
        pin: "PA11",
        header: "CN13 (SB27)",
    },
    DevPin {
        signal: "DP",
        pin: "PA12",
        header: "CN13 (SB26)",
    },
];

/// microSD SPI clock, Hz. **Init** must stay in the SD spec's 100–400 kHz window — the
/// card identification sequence (CMD0/CMD8/ACMD41…) requires it. **Run** is raised after
/// init for throughput; 8 MHz is conservative for the hand-wired dupont/jumper bus
/// (breadboard SPI is unreliable much above ~8–10 MHz — ringing/crosstalk on unshielded
/// leads with no ground plane). Raise only after re-validating on a soldered connection.
/// The board verifies the run clock at boot with a raw read and falls back to the init
/// clock if it fails. See `docs/hardware/BOARD-H7A3-REFERENCE.md`.
pub const SD_SPI_INIT_HZ: u32 = 400_000;
/// See [`SD_SPI_INIT_HZ`].
pub const SD_SPI_RUN_HZ: u32 = 8_000_000;

/// E-paper display (Waveshare 3.7", SSD1677) over **SPI1**, wired on the **CN7** Zio
/// header (ADR 0007: hand-wired, declared here). Write-only 4-wire: SCK/MOSI are
/// SPI1's PA5/PA7 (AF5); CS/DC/RST are plain GPIO (PD14/PD15/PA6 — PA6 is the ex-MISO
/// pin, unused on a read-less panel); BUSY is a GPIO input (PB9, active-HIGH). No
/// solder-bridge change (factory default keeps LD1 on PB0, leaving PA5 a clean SCK).
/// See `docs/hardware/DEV-BOARD-WIRING-PLAN.md` §3.
pub const DISPLAY_SPI1: &[DevPin] = &[
    DevPin {
        signal: "SCK",
        pin: "PA5",
        header: "CN7-10",
    },
    DevPin {
        signal: "MOSI",
        pin: "PA7",
        header: "CN7-14",
    },
    DevPin {
        signal: "CS",
        pin: "PD14",
        header: "CN7-16",
    },
    DevPin {
        signal: "DC",
        pin: "PD15",
        header: "CN7-18",
    },
    DevPin {
        signal: "RST",
        pin: "PA6",
        header: "CN7-12",
    },
    DevPin {
        signal: "BUSY",
        pin: "PB9",
        header: "CN7-4",
    },
];

/// Display SPI clock, Hz. The SSD1677 tolerates ≤20 MHz write; 8 MHz is a measured,
/// verified step up from the original 2 MHz that keeps margin on the hand-wired jumper
/// bus (write-only, no MISO to misread) while cutting the full-frame upload from ~67 ms
/// to ~17 ms. Refresh waveform (BUSY) still dominates; raise further only on a soldered
/// link after re-verifying the panel paints cleanly (`cargo xtask bench` + camera).
pub const DISPLAY_SPI_HZ: u32 = 8_000_000;

/// Controls — user input, wired on the **CN10** Zio header (ADR 0007 drift gate).
/// The HW-040 rotary encoder's A/B go to **PC6/PC7 = TIM3_CH1/CH2** (hardware
/// quadrature mode) with its push-switch on **PB15** (active-low, pull-up); plus the
/// **on-board B1 USER button on PC13**, which — unlike every other control line — is
/// **active-HIGH** (input, pull-down, rising edge; UM2408 / NUCLEO-144 default,
/// SB82 ON / SB81 OFF), read un-inverted. Internal pull-ups are used on the encoder
/// A/B as well, robust whether or not the HW-040 board carries its own 10 kΩ pulls.
/// The spare wired buttons (PB12/PE7, active-low) join here if added. See
/// `docs/hardware/DEV-BOARD-WIRING-PLAN.md` §5.
pub const CONTROLS: &[DevPin] = &[
    DevPin {
        signal: "ENC_A",
        pin: "PC6",
        header: "CN10-1",
    },
    DevPin {
        signal: "ENC_B",
        pin: "PC7",
        header: "CN10-11",
    },
    DevPin {
        signal: "ENC_SW",
        pin: "PB15",
        header: "CN10-3",
    },
    DevPin {
        signal: "B1",
        pin: "PC13",
        header: "on-board",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_spi1_declares_the_six_signals_on_their_cn7_pins() {
        assert_eq!(DevPin::lookup(DISPLAY_SPI1, "SCK"), Some("PA5"));
        assert_eq!(DevPin::lookup(DISPLAY_SPI1, "MOSI"), Some("PA7"));
        assert_eq!(DevPin::lookup(DISPLAY_SPI1, "CS"), Some("PD14"));
        assert_eq!(DevPin::lookup(DISPLAY_SPI1, "DC"), Some("PD15"));
        assert_eq!(DevPin::lookup(DISPLAY_SPI1, "RST"), Some("PA6"));
        assert_eq!(DevPin::lookup(DISPLAY_SPI1, "BUSY"), Some("PB9"));
        assert_eq!(DISPLAY_SPI1.len(), 6);
        assert_eq!(DISPLAY_SPI_HZ, 8_000_000);
    }
}
