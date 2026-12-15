//! `obs` — the firmware's one observability surface: the `Health` contract
//! every adapter reports, and the `obs::{info,warn,error}!` structured-logging
//! facade. This is the ONLY place `defmt` is named in firmware crates (ADR 0017);
//! `defmt` is optional and off for host builds, where the macros compile to no-ops.
//!
//! defmt forbids `concat!` in a format string, so the facade is a thin, gated
//! pass-through: callers write a defmt format literal and prefix the component by
//! convention, e.g. `obs::info!("[storage] card ok, {=u32} files", n)`.

/// One component's health. `no_std`, no alloc: detail is a `&'static str`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    /// Fully functional.
    Ok,
    /// Works, but not fully (e.g. a stale display LUT). The `&'static str` names why.
    Degraded(&'static str),
    /// Broken (e.g. card not found). The `&'static str` names why.
    Failed(&'static str),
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
        assert_eq!(Health::Ok.worse(Health::Ok), Health::Ok);
        assert_eq!(
            Health::Ok.worse(Health::Degraded("x")),
            Health::Degraded("x")
        );
        assert_eq!(
            Health::Degraded("x").worse(Health::Failed("y")),
            Health::Failed("y")
        );
        assert_eq!(
            Health::Failed("y").worse(Health::Degraded("x")),
            Health::Failed("y")
        );
        assert!(Health::Ok.is_ok());
        assert!(!Health::Failed("y").is_ok());
    }

    #[test]
    fn obs_macros_are_noops_on_host() {
        let n: u32 = 42;
        crate::obs::info!("[storage] card detected, {=u32} bytes", n);
        crate::obs::warn!("[display] lut stale");
        crate::obs::error!("[power] gauge nak, addr={=u8}", 0x36u8);
    }
}
