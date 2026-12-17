//! `doctor` — the boot sweep + live rollup. `SystemHealth` collects one entry per
//! unit check and per integration check; `App::run_doctor`/`system_health` (in
//! `app.rs`) fill it. no_std, no alloc: a fixed-capacity `heapless::Vec`.

use core::fmt::Write as _;

use heapless::{String, Vec};

use crate::obs::Health;

/// Max entries: 5 units + a few integration checks. Bump if slices grow past this.
const CAP: usize = 12;

/// Rolled-up system health: `(component, Health)` per unit + per integration check.
#[derive(Debug, Default, Clone)]
pub struct SystemHealth {
    entries: Vec<(&'static str, Health), CAP>,
}

impl SystemHealth {
    /// Empty rollup.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
    /// Record one result. Silently drops past `CAP` on-target (never panics), but
    /// `debug_assert`s on overflow: a dropped entry could hide a `Failed` and make
    /// `worst()` report a false green, so a slice that grows past `CAP` must raise it.
    pub fn push(&mut self, name: &'static str, h: Health) {
        if self.entries.push((name, h)).is_err() {
            debug_assert!(
                false,
                "SystemHealth exceeded CAP — raise it; a dropped entry can hide a Failed"
            );
        }
    }
    /// The worst `Health` across all entries (`Ok` if empty).
    pub fn worst(&self) -> Health {
        self.entries
            .iter()
            .fold(Health::Ok, |acc, (_, h)| acc.worse(*h))
    }
    /// Iterate `(component, Health)` in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, Health)> + '_ {
        self.entries.iter().copied()
    }

    /// The worst `(component, Health)` entry — the highest-rank non-`Ok` entry, and
    /// among ties the **first** (insertion order), so the result is deterministic.
    /// `None` when empty or everything is `Ok`. This is the entry the diagnostic
    /// code and the error screen name.
    pub fn worst_entry(&self) -> Option<(&'static str, Health)> {
        self.entries
            .iter()
            .copied()
            .filter(|(_, h)| !h.is_ok())
            .reduce(|best, cur| {
                if cur.1.rank() > best.1.rank() {
                    cur
                } else {
                    best
                }
            })
    }

    /// A stable, human-reportable diagnostic code for the worst failing check —
    /// e.g. `E-STORAGE-02` — or `None` when everything is `Ok`.
    ///
    /// Format `E-<TAG>-<RR>`: `TAG` names the failing component (see
    /// [`component_tag`]), `RR` is the severity (`01` degraded, `02` failed). This
    /// is the code a user reads off the screen and quotes to support; the full
    /// detail lives in [`diagnostic_report`].
    #[must_use]
    pub fn diagnostic_code(&self) -> Option<DiagnosticCode> {
        let (component, health) = self.worst_entry()?;
        let mut s = DiagnosticCode::new();
        // Infallible: "E-" + a <=8-char tag + "-NN" is well under 16 bytes.
        let _ = write!(s, "E-{}-{:02}", component_tag(component), health.rank());
        Some(s)
    }
}

/// A boot diagnostic code such as `E-STORAGE-02` (see
/// [`SystemHealth::diagnostic_code`]). A short fixed-capacity string — no alloc.
pub type DiagnosticCode = String<16>;

/// Capacity for the SD [`diagnostic_report`]: `CAP` (12) entries at a ~64-char
/// line each, plus a short header, fits comfortably with margin.
const REPORT_CAP: usize = 1024;

/// The structured boot health report written to the SD card for the Soul Audio
/// Player companion app: the diagnostic code, firmware version, worst severity,
/// and every component with its reason, one `key: value` line each.
///
/// Best-effort — if the fixed buffer ever filled (it won't for `CAP` short
/// entries) the tail is truncated rather than allocating. The board writes the
/// returned bytes to a file; building the text here keeps it host-testable.
#[must_use]
pub fn diagnostic_report(sys: &SystemHealth, firmware: &str) -> String<REPORT_CAP> {
    let mut s = String::new();
    let _ = writeln!(s, "soul-audio-diagnostic v1");
    if let Some(code) = sys.diagnostic_code() {
        let _ = writeln!(s, "code: {code}");
    }
    let _ = writeln!(s, "firmware: {firmware}");
    let _ = writeln!(s, "worst: {}", severity_word(sys.worst()));
    let _ = writeln!(s, "--");
    for (name, health) in sys.iter() {
        let _ = match health {
            Health::Ok => writeln!(s, "{name}: ok"),
            Health::Degraded(why) => writeln!(s, "{name}: degraded ({why})"),
            Health::Failed(why) => writeln!(s, "{name}: failed ({why})"),
        };
    }
    s
}

/// Map a doctor component name to its short diagnostic tag. An unknown name falls
/// back to `SYSTEM`, so a newly added slice still yields a well-formed code.
fn component_tag(component: &str) -> &'static str {
    match component {
        "audio" => "AUDIO",
        "storage" => "STORAGE",
        "controls" => "CONTROLS",
        "power" => "POWER",
        "display" => "DISPLAY",
        "storage->decode" => "DECODE",
        _ => "SYSTEM",
    }
}

/// The lowercase severity word for a `Health`, for the report header.
fn severity_word(h: Health) -> &'static str {
    match h {
        Health::Ok => "ok",
        Health::Degraded(_) => "degraded",
        Health::Failed(_) => "failed",
    }
}

/// A sink that persists the boot diagnostic report so the Soul Audio Player
/// companion app can read it — on the device, a file on the SD card.
///
/// This is the one hardware-specific half of the healthcheck UX: the report
/// *content* is built host-side by [`diagnostic_report`], and *whether* to write
/// it is decided host-side by [`persist_diagnostic`]; the implementor only has to
/// commit the bytes (the board writes `SOULDIAG.TXT` via its filesystem; a host
/// test records them in memory). Kept off [`crate::app::App`]'s port set on
/// purpose — it is a boot-time concern, not a per-tick one, so the caller passes
/// a sink to [`persist_diagnostic`] directly.
pub trait DiagnosticSink {
    /// What can go wrong committing the report (an I/O error on the device).
    type Error;

    /// Persist `report`, replacing any previous one.
    ///
    /// # Errors
    /// Implementation-defined — typically a filesystem/I-O failure.
    fn write_report(&mut self, report: &str) -> Result<(), Self::Error>;
}

/// Write the boot diagnostic report through `sink` **iff** the system is not
/// fully healthy; a healthy boot writes nothing and returns `Ok(false)`.
///
/// Returns `Ok(true)` when a report was written. The board calls this once, right
/// after [`crate::app::App::run_doctor`], so a degraded/failed boot always leaves
/// a report for the companion app alongside the on-screen diagnostic code.
///
/// # Errors
/// Propagates `sink`'s error if the write fails.
pub fn persist_diagnostic<S: DiagnosticSink>(
    health: &SystemHealth,
    firmware: &str,
    sink: &mut S,
) -> Result<bool, S::Error> {
    if health.worst().is_ok() {
        return Ok(false);
    }
    let report = diagnostic_report(health, firmware);
    sink.write_report(&report)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_code_names_the_worst_failing_component() {
        let mut sys = SystemHealth::new();
        sys.push("audio", Health::Ok);
        sys.push("storage", Health::Failed("card not found"));
        sys.push("display", Health::Degraded("stale LUT"));
        // Failed (rank 2) outranks the degraded display.
        assert_eq!(sys.diagnostic_code().unwrap(), "E-STORAGE-02");
    }

    #[test]
    fn diagnostic_code_uses_01_for_degraded() {
        let mut sys = SystemHealth::new();
        sys.push("display", Health::Degraded("stale LUT"));
        assert_eq!(sys.diagnostic_code().unwrap(), "E-DISPLAY-01");
    }

    #[test]
    fn healthy_system_has_no_code() {
        let mut sys = SystemHealth::new();
        sys.push("audio", Health::Ok);
        sys.push("storage", Health::Ok);
        assert_eq!(sys.diagnostic_code(), None);
        assert_eq!(sys.worst_entry(), None);
    }

    #[test]
    fn worst_entry_breaks_ties_by_insertion_order() {
        let mut sys = SystemHealth::new();
        sys.push("storage", Health::Failed("a"));
        sys.push("audio", Health::Failed("b"));
        // Both Failed — the first one wins.
        assert_eq!(sys.worst_entry(), Some(("storage", Health::Failed("a"))));
    }

    #[test]
    fn unknown_component_falls_back_to_system_tag() {
        let mut sys = SystemHealth::new();
        sys.push("storage->decode", Health::Failed("open(0) failed"));
        assert_eq!(sys.diagnostic_code().unwrap(), "E-DECODE-02");

        let mut other = SystemHealth::new();
        other.push("mystery-slice", Health::Failed("?"));
        assert_eq!(other.diagnostic_code().unwrap(), "E-SYSTEM-02");
    }

    #[test]
    fn report_lists_the_code_firmware_and_every_component() {
        let mut sys = SystemHealth::new();
        sys.push("audio", Health::Ok);
        sys.push("storage", Health::Failed("card not found"));
        let report = diagnostic_report(&sys, "0.1.0");

        assert!(report.contains("code: E-STORAGE-02"), "report = {report}");
        assert!(report.contains("firmware: 0.1.0"));
        assert!(report.contains("worst: failed"));
        assert!(report.contains("audio: ok"));
        assert!(report.contains("storage: failed (card not found)"));
    }

    struct MockSink {
        written: Option<String<REPORT_CAP>>,
        fail: bool,
    }
    impl MockSink {
        fn new() -> Self {
            Self {
                written: None,
                fail: false,
            }
        }
    }
    impl DiagnosticSink for MockSink {
        type Error = ();
        fn write_report(&mut self, report: &str) -> Result<(), ()> {
            if self.fail {
                return Err(());
            }
            let mut s = String::new();
            let _ = s.push_str(report);
            self.written = Some(s);
            Ok(())
        }
    }

    #[test]
    fn persist_writes_the_report_on_a_failed_boot() {
        let mut sys = SystemHealth::new();
        sys.push("storage", Health::Failed("card not found"));
        let mut sink = MockSink::new();
        assert_eq!(persist_diagnostic(&sys, "0.1.0", &mut sink), Ok(true));
        let written = sink.written.expect("a report was written");
        assert!(written.contains("code: E-STORAGE-02"), "report = {written}");
    }

    #[test]
    fn persist_is_a_no_op_on_a_healthy_boot() {
        let mut sys = SystemHealth::new();
        sys.push("storage", Health::Ok);
        let mut sink = MockSink::new();
        assert_eq!(persist_diagnostic(&sys, "0.1.0", &mut sink), Ok(false));
        assert!(sink.written.is_none(), "a healthy boot writes nothing");
    }

    #[test]
    fn persist_propagates_a_sink_error() {
        let mut sys = SystemHealth::new();
        sys.push("storage", Health::Failed("x"));
        let mut sink = MockSink {
            written: None,
            fail: true,
        };
        assert_eq!(persist_diagnostic(&sys, "0.1.0", &mut sink), Err(()));
    }
}
