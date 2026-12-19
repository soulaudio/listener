//! `diagnostics` — the DAP's enumerated fault-code registry.
//!
//! Every distinct fault the boot doctor can report has a stable, enumerated
//! [`Code`] here — not a string matched at the point of display. [`Code::info`]
//! is the **single source of truth** (a compiler-exhaustive `match`, so a new
//! variant that forgets its registry row fails to compile), mapping each code to
//! its `E-<DOMAIN>-<NN>` string, [`Domain`], [`Severity`], and a human title.
//!
//! The scheme follows the shapes proven by industry diagnostic-code systems:
//! a fault-specific code in a readable `prefix-number` form (automotive **OBD-II
//! DTCs** like `P0301`; **PostgreSQL SQLSTATE**'s class+condition), carrying its
//! own severity + message metadata (**Stripe**'s error objects), from an
//! **append-only** catalog so a code never changes meaning once shipped (the
//! property **HTTP status codes** and OBD-II both rely on). The companion app and
//! support docs key on the string, so:
//!
//! > **Append-only.** Add new faults as new variants with new numbers; never
//! > renumber or repurpose an existing code. `diagnostics_codes_are_stable` in
//! > `dap-arch-tests` pins the current mapping so a change is a deliberate edit.
//!
//! `no_std`, no alloc, dependency-free.

/// The subsystem a [`Code`] belongs to — the `<DOMAIN>` segment of its string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    /// SD card / filesystem.
    Storage,
    /// Opening/decoding a track (the storage→decode handoff).
    Decode,
    /// The e-ink panel.
    Display,
    /// Audio output (DAC/I2S).
    Audio,
    /// Battery / charger / power.
    Power,
    /// Wheel / buttons.
    Controls,
    /// Anything cross-cutting / not otherwise classified.
    System,
}

impl Domain {
    /// The short uppercase tag used in a code string (`E-<tag>-NN`).
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Domain::Storage => "STO",
            Domain::Decode => "DEC",
            Domain::Display => "DSP",
            Domain::Audio => "AUD",
            Domain::Power => "PWR",
            Domain::Controls => "CTL",
            Domain::System => "SYS",
        }
    }
}

/// How bad a fault is. Maps 1:1 onto the non-`Ok` [`crate::obs::Health`] variants,
/// so a code's severity *is* the health rank it produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Works, but not fully — the device still runs.
    Degraded,
    /// Broken — the function is unavailable.
    Failed,
}

impl Severity {
    /// Severity rank: `Degraded` = 1, `Failed` = 2 (matches `Health::rank`).
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Severity::Degraded => 1,
            Severity::Failed => 2,
        }
    }
}

/// A specific, enumerated fault condition. **Append-only** (see the module docs):
/// each variant owns a stable code string the companion app and support docs
/// depend on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// The SD card's root directory could not be read.
    StorageRootReadFailed,
    /// The first track could not be opened (the storage→decode probe).
    DecodeOpenFailed,
    /// The first track opened but could not be read.
    DecodeReadFailed,
    /// The first track opened and read as empty.
    DecodeEmptyRead,
}

/// Every [`Code`] variant, for the registry fitness tests. Keep in sync with
/// [`Code`] — the `diagnostics_registry_is_complete` arch-test catches drift.
pub const ALL_CODES: &[Code] = &[
    Code::StorageRootReadFailed,
    Code::DecodeOpenFailed,
    Code::DecodeReadFailed,
    Code::DecodeEmptyRead,
];

/// The static registry row for a [`Code`]: its canonical string, domain,
/// severity, and a short human title (English, technical — for the SD report and
/// the companion app; the on-screen headline is localized separately).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeInfo {
    /// The stable `E-<DOMAIN>-<NN>` string (e.g. `E-STO-01`).
    pub code: &'static str,
    /// The subsystem this fault belongs to.
    pub domain: Domain,
    /// How severe the fault is.
    pub severity: Severity,
    /// A short human description of the fault.
    pub title: &'static str,
}

impl Code {
    /// This code's registry row — **the single source of truth**. The `match` is
    /// exhaustive, so a new [`Code`] variant must add its row here to compile.
    #[must_use]
    pub const fn info(self) -> CodeInfo {
        match self {
            Code::StorageRootReadFailed => CodeInfo {
                code: "E-STO-01",
                domain: Domain::Storage,
                severity: Severity::Failed,
                title: "SD root directory unreadable",
            },
            Code::DecodeOpenFailed => CodeInfo {
                code: "E-DEC-01",
                domain: Domain::Decode,
                severity: Severity::Failed,
                title: "Cannot open the first track",
            },
            Code::DecodeReadFailed => CodeInfo {
                code: "E-DEC-02",
                domain: Domain::Decode,
                severity: Severity::Failed,
                title: "First track could not be read",
            },
            Code::DecodeEmptyRead => CodeInfo {
                code: "E-DEC-03",
                domain: Domain::Decode,
                severity: Severity::Degraded,
                title: "First track is empty",
            },
        }
    }

    /// The stable code string, e.g. `E-STO-01`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.info().code
    }

    /// This fault's severity.
    #[must_use]
    pub const fn severity(self) -> Severity {
        self.info().severity
    }

    /// A short human description.
    #[must_use]
    pub const fn title(self) -> &'static str {
        self.info().title
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_str_matches_info() {
        assert_eq!(Code::StorageRootReadFailed.as_str(), "E-STO-01");
        assert_eq!(Code::DecodeEmptyRead.severity(), Severity::Degraded);
        assert_eq!(
            Code::DecodeOpenFailed.title(),
            "Cannot open the first track"
        );
    }

    #[test]
    fn domain_tags_are_three_upper() {
        for d in [
            Domain::Storage,
            Domain::Decode,
            Domain::Display,
            Domain::Audio,
            Domain::Power,
            Domain::Controls,
            Domain::System,
        ] {
            let tag = d.tag();
            assert_eq!(tag.len(), 3, "{d:?} tag must be 3 chars");
            assert!(
                tag.chars().all(|c| c.is_ascii_uppercase()),
                "{d:?} tag must be uppercase"
            );
        }
    }
}
