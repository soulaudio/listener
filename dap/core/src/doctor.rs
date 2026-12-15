//! `doctor` — the boot sweep + live rollup. `SystemHealth` collects one entry per
//! unit check and per integration check; `App::run_doctor`/`system_health` (in
//! `app.rs`) fill it. no_std, no alloc: a fixed-capacity `heapless::Vec`.

use heapless::Vec;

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
    /// Record one result. Silently drops past `CAP` (never panics on-target).
    pub fn push(&mut self, name: &'static str, h: Health) {
        let _ = self.entries.push((name, h));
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
}
