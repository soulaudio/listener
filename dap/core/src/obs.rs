//! `obs` — the firmware's one observability surface: the `Health` contract
//! every adapter reports, and the `obs::{info,warn,error}!` structured-logging
//! facade. This is the ONLY place `defmt` is named in firmware crates (ADR 0017);
//! `defmt` is optional and off for host builds, where the macros compile to no-ops.
//!
//! defmt forbids `concat!` in a format string, so the facade is a thin, gated
//! pass-through: callers write a defmt format literal and prefix the component by
//! convention, e.g. `obs::info!("[storage] card ok, {=u32} files", n)`.

use crate::diagnostics::{Code, Severity};

/// One component's health. `no_std`, no alloc: a non-`Ok` variant carries the
/// [`Code`] identifying the fault (see [`crate::diagnostics`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    /// Fully functional.
    Ok,
    /// Works, but not fully — the [`Code`] identifies the fault.
    Degraded(Code),
    /// Broken — the [`Code`] identifies the fault.
    Failed(Code),
}

impl Health {
    /// `true` only for [`Health::Ok`].
    pub fn is_ok(&self) -> bool {
        matches!(self, Health::Ok)
    }
    /// Severity: `Ok` = 0, `Degraded` = 1, `Failed` = 2.
    pub fn rank(&self) -> u8 {
        match self {
            Health::Ok => 0,
            Health::Degraded(_) => 1,
            Health::Failed(_) => 2,
        }
    }
    /// The worse (higher-rank) of `self` and `other`.
    pub fn worse(self, other: Health) -> Health {
        if other.rank() > self.rank() {
            other
        } else {
            self
        }
    }

    /// Build the non-`Ok` health for `code`, picking `Degraded`/`Failed` from the
    /// code's own [`Severity`]. This is how fault sites should report, so a code's
    /// declared severity is the single source of truth and a fault can't be filed
    /// under the wrong rank.
    #[must_use]
    pub fn fault(code: Code) -> Self {
        match code.severity() {
            Severity::Degraded => Health::Degraded(code),
            Severity::Failed => Health::Failed(code),
        }
    }

    /// The diagnostic [`Code`] for a non-`Ok` health, or `None` when `Ok`.
    #[must_use]
    pub fn code(self) -> Option<Code> {
        match self {
            Health::Ok => None,
            Health::Degraded(c) | Health::Failed(c) => Some(c),
        }
    }
}

/// A unit self-test for one slice's adapter. The adapter owns the hardware, so it
/// owns the probe: `check()` runs it (and may log structured detail via `obs`) and
/// caches the result; `last()` returns the cached value for cheap live reads.
pub trait HealthCheck {
    /// Slice name used in logs and the doctor rollup: `"storage"`, `"audio"`, …
    const COMPONENT: &'static str;
    /// Run the probe now (may touch hardware); update the cached value; return it.
    fn check(&mut self) -> Health;
    /// Last cached result — no hardware I/O.
    fn last(&self) -> Health;
}

// --- Logging facade. defmt on: pass through. defmt off: discard args, no parse. ---
#[cfg(feature = "defmt")]
#[macro_export]
macro_rules! obs_info { ($fmt:literal $(, $arg:expr)* $(,)?) => { ::defmt::info!($fmt $(, $arg)*) }; }
#[cfg(feature = "defmt")]
#[macro_export]
macro_rules! obs_warn { ($fmt:literal $(, $arg:expr)* $(,)?) => { ::defmt::warn!($fmt $(, $arg)*) }; }
#[cfg(feature = "defmt")]
#[macro_export]
macro_rules! obs_error { ($fmt:literal $(, $arg:expr)* $(,)?) => { ::defmt::error!($fmt $(, $arg)*) }; }

#[cfg(not(feature = "defmt"))]
#[macro_export]
macro_rules! obs_info { ($fmt:literal $(, $arg:expr)* $(,)?) => { { $( let _ = &$arg; )* } }; }
#[cfg(not(feature = "defmt"))]
#[macro_export]
macro_rules! obs_warn { ($fmt:literal $(, $arg:expr)* $(,)?) => { { $( let _ = &$arg; )* } }; }
#[cfg(not(feature = "defmt"))]
#[macro_export]
macro_rules! obs_error { ($fmt:literal $(, $arg:expr)* $(,)?) => { { $( let _ = &$arg; )* } }; }

// Expose the macros under the `obs::` path (they are `#[macro_export]` at crate root).
pub use crate::{obs_error as error, obs_info as info, obs_warn as warn};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worse_picks_the_higher_rank() {
        let deg = Health::Degraded(Code::DecodeEmptyRead);
        let fail = Health::Failed(Code::DecodeOpenFailed);
        assert_eq!(Health::Ok.worse(Health::Ok), Health::Ok);
        assert_eq!(Health::Ok.worse(deg), deg);
        assert_eq!(deg.worse(fail), fail);
        assert_eq!(fail.worse(deg), fail);
        assert!(Health::Ok.is_ok());
        assert!(!fail.is_ok());
    }

    #[test]
    fn fault_derives_the_variant_from_the_codes_severity() {
        assert_eq!(
            Health::fault(Code::DecodeOpenFailed),
            Health::Failed(Code::DecodeOpenFailed),
        );
        assert_eq!(
            Health::fault(Code::DecodeEmptyRead),
            Health::Degraded(Code::DecodeEmptyRead),
        );
        assert_eq!(Health::Ok.code(), None);
        assert_eq!(
            Health::fault(Code::DecodeOpenFailed).code(),
            Some(Code::DecodeOpenFailed),
        );
    }

    #[test]
    fn obs_macros_are_noops_on_host() {
        let n: u32 = 42;
        crate::obs::info!("[storage] card detected, {=u32} bytes", n);
        crate::obs::warn!("[display] lut stale");
        crate::obs::error!("[power] gauge nak, addr={=u8}", 0x36u8);
    }
}
