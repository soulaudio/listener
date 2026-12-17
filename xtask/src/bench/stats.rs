//! Compute per-mode statistics + targets from raw samples (host, std).

use serde::Serialize;

/// Stock vendor baseline + our target (ms) per mode, plus a physics-floor note where
/// ≥4× is impossible. `target = None` ⇒ no latency target (physics-bound).
/// Returns `(stock_ms, target_ms, floor_reason)`.
fn baseline(mode: &str) -> (Option<f64>, Option<f64>, Option<&'static str>) {
    match mode {
        "partial_full" | "fast" | "a2_tiny" => (Some(300.0), Some(75.0), None),
        "full" => (
            Some(3000.0),
            None,
            Some("4-gray/GC charge-balance + particle transit; 4x impossible"),
        ),
        _ => (None, None, None),
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Measurement {
    pub mode: String,
    pub unit: &'static str,
    pub n: usize,
    pub median: f64,
    pub p95: f64,
    pub min: u64,
    pub max: u64,
    pub stdev: f64,
    pub stock: Option<f64>,
    pub target: Option<f64>,
    pub speedup: Option<f64>,
    pub pass: bool,
    pub busy_asserted: bool,
    pub floor_reason: Option<&'static str>,
}

#[allow(clippy::cast_precision_loss)]
fn percentile(sorted: &[u64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (p / 100.0) * (sorted.len() - 1) as f64;
    let lo = rank.floor() as usize;
    let hi = rank.ceil() as usize;
    let frac = rank - lo as f64;
    sorted[lo] as f64 * (1.0 - frac) + sorted[hi] as f64 * frac
}

#[allow(clippy::cast_precision_loss)]
pub fn summarize(mode: &str, samples: &[u64], busy: bool) -> Measurement {
    let mut s = samples.to_vec();
    s.sort_unstable();
    let n = s.len();
    let median = percentile(&s, 50.0);
    let p95 = percentile(&s, 95.0);
    let mean = s.iter().sum::<u64>() as f64 / (n.max(1) as f64);
    let var = s.iter().map(|&x| (x as f64 - mean).powi(2)).sum::<f64>() / (n.max(1) as f64);
    let (stock, target, floor_reason) = baseline(mode);
    let speedup = stock.map(|st| st / median.max(1.0));
    // Pass = meets the latency target (if any). Physics-bound modes (no target) pass
    // iff they land in a sane band and BUSY asserted — the floor_reason documents why.
    // The full band spans a measured B/W GC (~1 s on WS37_1GRAY) up to a 4-gray GC
    // (~2.2 s), catching a cut-short (<600 ms) or a runaway (>2.5 s).
    let pass = match target {
        Some(t) => busy && median <= t,
        None => busy && (600.0..=2500.0).contains(&median),
    };
    Measurement {
        mode: mode.to_string(),
        unit: "ms",
        n,
        median,
        p95,
        min: *s.first().unwrap_or(&0),
        max: *s.last().unwrap_or(&0),
        stdev: var.sqrt(),
        stock,
        target,
        speedup,
        pass,
        busy_asserted: busy,
        floor_reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarize_partial_hits_target() {
        let m = summarize("partial_full", &[70, 72, 74, 71, 73], true);
        assert_eq!(m.n, 5);
        assert_eq!(m.median, 72.0);
        assert_eq!(m.stock, Some(300.0));
        assert!(m.speedup.unwrap() > 4.0, "speedup {:?}", m.speedup);
        assert!(m.pass);
    }

    #[test]
    fn full_is_physics_bound_not_failed() {
        let m = summarize("full", &[1900, 2000, 2100], true);
        assert!(m.target.is_none());
        assert!(m.floor_reason.is_some());
        assert!(m.pass, "full in-band must pass as physics-bound");
    }

    #[test]
    fn busy_floating_fails() {
        let m = summarize("partial_full", &[60, 61, 62], false);
        assert!(!m.pass, "BUSY never asserted must fail");
    }
}
