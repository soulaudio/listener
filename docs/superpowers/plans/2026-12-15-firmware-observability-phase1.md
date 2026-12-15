# Firmware Observability — Phase 1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the `dap/` firmware a health-check + structured-logging harness — an `obs` facade, a `HealthCheck` contract on every port adapter, and a `Doctor` boot sweep (plus live state) — and promote storage from a throwaway probe to the App's first real port, all enforced by two new ADR→arch-tests.

**Architecture:** A new `dap_core::obs` module defines `Health` + the `HealthCheck` trait + an `obs::{info,warn,error}!` logging facade over an *optional* `defmt` dependency (no-op on host). A new `dap_core::doctor` module defines `SystemHealth`; an additive `App::run_doctor()/system_health()` impl (gated on all ports implementing `HealthCheck`) runs the boot sweep + a `storage→decode` integration check. The board wires the real `SdStorage` into the App, replaces the ad-hoc probe with `run_doctor()`, and routes all logging through `obs`. Two arch-tests (ADR 0017/0018) lock the rules in.

**Tech Stack:** Rust (2021, `no_std`), defmt 1.x (optional), heapless 0.9, embedded-sdmmc 0.10, probe-rs 0.32 (flash + RTT), existing `dap-arch-tests` harness.

## Global Constraints

- Every firmware crate stays `#![forbid(unsafe_code)]` and `no_std` (`dap-core`, `storage-fat32`, `board-h7a3`). Copy verbatim from the spec: **no allocation, no `unsafe`**.
- `defmt` is an **optional** dep, **off by default**; `dap-core` and `storage-fat32` must still build for the host with it off (`obs` macros become no-ops). The board's existing `hardware` feature turns it on.
- `defmt` format strings are **string literals only** — `concat!` is NOT expanded by defmt's macro, so the facade must never build a format string with `concat!`.
- The ADR registry stays in 1:1 sync: any new ADR const in `dap/arch-tests/src/adr.rs::ALL` **must** ship with `docs/adr/NNNN-slug.md`, a `docs/adr/README.md` index row, and a `tools/adr-paths.sh` var, or `every_adr_is_registered` fails.
- Phase-1 logging firmware crates = `dap-core`, `storage-fat32`, `board-h7a3`. `eink-ssd1677` is untouched (display stays `StubDisplay`).
- Target triple: `thumbv7em-none-eabihf`. Host tests run on the native target.
- Workspace commands run from `D:/dev/soulaudio/listener/dap` unless noted. Arch-tests run from `dap/arch-tests`.

---

### Task 1: `obs` module — `Health`, `HealthCheck`, logging facade

**Files:**
- Modify: `dap/core/Cargo.toml` (add optional `defmt` + `defmt` feature)
- Create: `dap/core/src/obs.rs`
- Modify: `dap/core/src/lib.rs` (add `pub mod obs;`)
- Test: `dap/core/src/obs.rs` (inline `#[cfg(test)] mod tests`)

**Interfaces:**
- Produces: `dap_core::obs::Health` (`enum { Ok, Degraded(&'static str), Failed(&'static str) }`) with `fn is_ok(&self) -> bool`, `fn rank(&self) -> u8`, `fn worse(self, other: Health) -> Health`; `dap_core::obs::HealthCheck` trait (`const COMPONENT: &'static str; fn check(&mut self) -> Health; fn last(&self) -> Health;`); macros `dap_core::obs::{info,warn,error}!(fmt_literal $(, arg)*)`.

- [ ] **Step 1: Write the failing test**

Append to `dap/core/src/obs.rs` (create the file with this test block first; the items it references come in Step 3):

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worse_picks_the_higher_rank() {
        assert_eq!(Health::Ok.worse(Health::Ok), Health::Ok);
        assert_eq!(Health::Ok.worse(Health::Degraded("x")), Health::Degraded("x"));
        assert_eq!(Health::Degraded("x").worse(Health::Failed("y")), Health::Failed("y"));
        assert_eq!(Health::Failed("y").worse(Health::Degraded("x")), Health::Failed("y"));
        assert!(Health::Ok.is_ok());
        assert!(!Health::Failed("y").is_ok());
    }

    // The facade must compile (as a no-op) on the host with defmt off, for any
    // defmt-style format literal and arg list.
    #[test]
    fn obs_macros_are_noops_on_host() {
        let n: u32 = 42;
        crate::obs::info!("[storage] card detected, {=u32} bytes", n);
        crate::obs::warn!("[display] lut stale");
        crate::obs::error!("[power] gauge nak, addr={=u8}", 0x36u8);
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p dap-core --lib obs::`
Expected: FAIL — `cannot find type Health` / `cannot find macro info` (items not defined yet).

- [ ] **Step 3: Implement `obs.rs`**

Put this ABOVE the `#[cfg(test)]` block in `dap/core/src/obs.rs`:

```rust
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
```

Add to `dap/core/Cargo.toml` under `[features]`:

```toml
# `defmt`: route the `obs` facade to defmt-RTT. Off for host builds (the macros
# become no-ops). board-h7a3's `hardware` feature turns it on; defmt-rtt there
# provides the global logger.
defmt = ["dep:defmt"]
```

Add to `dap/core/Cargo.toml` under `[dependencies]`:

```toml
defmt = { version = "1", optional = true }
```

Add to `dap/core/src/lib.rs` (after `pub mod firmware;`, keep alphabetical-ish with the others):

```rust
pub mod obs;
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p dap-core --lib obs::`
Expected: PASS (2 tests).

- [ ] **Step 5: Verify both feature states compile**

Run: `cargo build -p dap-core` (host, defmt off)
Run: `cargo build -p dap-core --features defmt --target thumbv7em-none-eabihf` (target, defmt on)
Expected: both `Finished` with no errors. (The target lib build does not need a global logger.)

- [ ] **Step 6: Commit**

```bash
git add dap/core/Cargo.toml dap/core/src/obs.rs dap/core/src/lib.rs
git commit -m "feat(dap-core): add obs module — Health, HealthCheck, logging facade"
```

---

### Task 2: trivial `HealthCheck` for the five stub adapters

**Files:**
- Modify: `dap/core/src/stub.rs` (add `HealthCheck` impls + a test)

**Interfaces:**
- Consumes: `dap_core::obs::{Health, HealthCheck}` (Task 1).
- Produces: `impl HealthCheck for Stub{Sink,Storage,Controls,Power,Display}`, each `COMPONENT` = `"audio"`/`"storage"`/`"controls"`/`"power"`/`"display"`, `check()`/`last()` = `Health::Ok`.

- [ ] **Step 1: Write the failing test**

Append to `dap/core/src/stub.rs`:

```rust
#[cfg(test)]
mod health_tests {
    use super::*;
    use crate::obs::{Health, HealthCheck};

    #[test]
    fn every_stub_reports_ok_with_a_component() {
        assert_eq!(StubSink.check(), Health::Ok);
        assert_eq!(StubSink::COMPONENT, "audio");
        assert_eq!(StubStorage.check(), Health::Ok);
        assert_eq!(StubStorage::COMPONENT, "storage");
        assert_eq!(StubControls.check(), Health::Ok);
        assert_eq!(StubControls::COMPONENT, "controls");
        assert_eq!(StubPower.check(), Health::Ok);
        assert_eq!(StubPower::COMPONENT, "power");
        assert_eq!(StubDisplay.check(), Health::Ok);
        assert_eq!(StubDisplay::COMPONENT, "display");
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p dap-core --features stub --lib health_tests`
Expected: FAIL — `HealthCheck is not implemented for StubSink`.

- [ ] **Step 3: Implement the impls**

Add to `dap/core/src/stub.rs` (after the existing `use` lines add the import, then the impls near each stub type or grouped at the end):

```rust
use crate::obs::{Health, HealthCheck};

impl HealthCheck for StubSink {
    const COMPONENT: &'static str = "audio";
    fn check(&mut self) -> Health { Health::Ok }
    fn last(&self) -> Health { Health::Ok }
}
impl HealthCheck for StubStorage {
    const COMPONENT: &'static str = "storage";
    fn check(&mut self) -> Health { Health::Ok }
    fn last(&self) -> Health { Health::Ok }
}
impl HealthCheck for StubControls {
    const COMPONENT: &'static str = "controls";
    fn check(&mut self) -> Health { Health::Ok }
    fn last(&self) -> Health { Health::Ok }
}
impl HealthCheck for StubPower {
    const COMPONENT: &'static str = "power";
    fn check(&mut self) -> Health { Health::Ok }
    fn last(&self) -> Health { Health::Ok }
}
impl HealthCheck for StubDisplay {
    const COMPONENT: &'static str = "display";
    fn check(&mut self) -> Health { Health::Ok }
    fn last(&self) -> Health { Health::Ok }
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p dap-core --features stub --lib health_tests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add dap/core/src/stub.rs
git commit -m "feat(dap-core): HealthCheck for the five stub adapters"
```

---

### Task 3: `SystemHealth` + `AudioPlayer` storage accessors + `App::run_doctor`/`system_health`

**Files:**
- Create: `dap/core/src/doctor.rs`
- Modify: `dap/core/src/lib.rs` (`pub mod doctor;`)
- Modify: `dap/core/src/audio.rs` (add `storage()`/`storage_mut()` near the existing `sink()`/`sink_mut()` at ~line 252)
- Modify: `dap/core/src/app.rs` (additive `HealthCheck`-bounded impl block)

**Interfaces:**
- Consumes: `obs::{Health, HealthCheck}` (Task 1); the `Stub*` `HealthCheck` impls (Task 2); `AudioPlayer::{sink_mut, storage_mut}`; `Storage::open`; `soul_audio_core::BufSource::fill_buf`.
- Produces: `dap_core::doctor::SystemHealth` with `fn worst(&self) -> Health`, `fn iter(&self) -> impl Iterator<Item = (&'static str, Health)>`, `fn push(&mut self, name: &'static str, h: Health)`; `AudioPlayer::storage(&self) -> &St` + `storage_mut(&mut self) -> &mut St`; `App::run_doctor(&mut self) -> SystemHealth` + `App::system_health(&self) -> SystemHealth`.

- [ ] **Step 1: Write the failing test**

Append to `dap/core/src/app.rs` (the App's own test module already compiles with `stub`; add this test there or in a new `#[cfg(test)] mod doctor_tests`):

```rust
#[cfg(all(test, feature = "stub"))]
mod doctor_tests {
    use super::*;
    use crate::obs::Health;
    use crate::stub::{StubControls, StubDisplay, StubPower, StubSink, StubStorage};

    fn stub_app() -> App<StubSink, StubStorage, [i32; 16], StubPower, StubControls, StubDisplay, 0> {
        App::new(
            StubSink,
            StubStorage,
            [0i32; 16],
            StubPower,
            StubControls,
            StubDisplay,
            AppConfig::default(),
        )
    }

    #[test]
    fn run_doctor_passes_units_but_fails_storage_integration_on_stub_media() {
        let mut app = stub_app();
        let h = app.run_doctor();
        // All five unit checks are Ok (stubs), so the only failure is the
        // storage->decode integration: StubStorage::open always returns NoMedia.
        let integ = h
            .iter()
            .find(|(name, _)| *name == "storage->decode")
            .map(|(_, hh)| hh);
        assert_eq!(integ, Some(Health::Failed("open(0) failed")));
        assert_eq!(h.worst(), Health::Failed("open(0) failed"));
        // system_health() (cached, no I/O) reports the five units Ok.
        let live = app.system_health();
        assert!(live.iter().filter(|(n, _)| *n != "storage->decode").all(|(_, hh)| hh.is_ok()));
    }
}
```

> Note: confirm `App::new`'s exact parameter order against `dap/core/src/app.rs:176` before running; the call above uses `(sink, storage, pcm, power, controls, display, config)`. If the signature differs, match it — do not change `App::new`.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p dap-core --features stub --lib doctor_tests`
Expected: FAIL — `no method named run_doctor` / `cannot find SystemHealth`.

- [ ] **Step 3a: Implement `doctor.rs`**

Create `dap/core/src/doctor.rs`:

```rust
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
        Self { entries: Vec::new() }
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
```

Add to `dap/core/src/lib.rs`:

```rust
pub mod doctor;
```

- [ ] **Step 3b: Add `AudioPlayer` storage accessors**

In `dap/core/src/audio.rs`, directly after the existing `sink_mut` method (~line 258), add:

```rust
    /// Shared ref to the storage adapter (for health checks / diagnostics).
    pub fn storage(&self) -> &St {
        &self.storage
    }

    /// Mutable ref to the storage adapter (for health checks / diagnostics).
    pub fn storage_mut(&mut self) -> &mut St {
        &mut self.storage
    }
```

> Confirm the field is named `storage` on `AudioPlayer` (mirror the existing `sink`/`sink_mut` which borrow `self.sink`). If the field name differs, match it.

- [ ] **Step 3c: Add the additive `App` impl block**

Append to `dap/core/src/app.rs` (new impl block; do NOT modify the existing `App` struct or `impl`):

```rust
use crate::doctor::SystemHealth;
use crate::obs::{Health, HealthCheck};
use soul_audio_core::BufSource;

impl<S, St, Pcm, Pw, C, D, const PRELOAD: usize> App<S, St, Pcm, Pw, C, D, PRELOAD>
where
    S: Sink + HealthCheck,
    St: Storage + HealthCheck,
    Pcm: AsRef<[i32]> + AsMut<[i32]>,
    Pw: Power + HealthCheck,
    C: Controls + HealthCheck,
    D: Display + HealthCheck,
{
    /// Boot sweep: run every unit `check()` and the integration checks, log a
    /// one-glance summary via `obs`, and return the rollup. Touches hardware.
    pub fn run_doctor(&mut self) -> SystemHealth {
        let mut sys = SystemHealth::new();

        // --- unit checks ---
        let units = [
            (S::COMPONENT, self.player.sink_mut().check()),
            (St::COMPONENT, self.player.storage_mut().check()),
            (Pw::COMPONENT, self.power.check()),
            (C::COMPONENT, self.controls.check()),
            (D::COMPONENT, self.display.check()),
        ];
        for (name, h) in units {
            crate::obs::info!("[doctor] unit {=str}: {=u8}", name, h.rank());
            sys.push(name, h);
        }

        // --- integration: storage -> decode (open track 0, read one buffer) ---
        let integ = match self.player.storage_mut().open(0) {
            Ok(mut src) => match src.fill_buf() {
                Ok(buf) if !buf.is_empty() => Health::Ok,
                Ok(_) => Health::Degraded("empty read"),
                Err(_) => Health::Failed("read failed"),
            },
            Err(_) => Health::Failed("open(0) failed"),
        };
        crate::obs::info!("[doctor] integ storage->decode: {=u8}", integ.rank());
        sys.push("storage->decode", integ);

        crate::obs::info!("[doctor] worst: {=u8}", sys.worst().rank());
        sys
    }

    /// Live rollup from cached `last()` values — cheap, no hardware I/O.
    pub fn system_health(&self) -> SystemHealth {
        let mut sys = SystemHealth::new();
        sys.push(S::COMPONENT, self.player.sink().last());
        sys.push(St::COMPONENT, self.player.storage().last());
        sys.push(Pw::COMPONENT, self.power.last());
        sys.push(C::COMPONENT, self.controls.last());
        sys.push(D::COMPONENT, self.display.last());
        sys
    }
}
```

> `fill_buf` comes from `soul_audio_core::BufSource`, which `Storage::Source` is bound on (see `ports.rs`). If `BufSource` is already in scope in `app.rs`, drop the duplicate `use`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p dap-core --features stub --lib doctor_tests`
Expected: PASS.
Run: `cargo build -p dap-core --features stub,defmt --target thumbv7em-none-eabihf`
Expected: `Finished` (the `obs::info!` calls compile against defmt on-target).

- [ ] **Step 5: Commit**

```bash
git add dap/core/src/doctor.rs dap/core/src/lib.rs dap/core/src/audio.rs dap/core/src/app.rs
git commit -m "feat(dap-core): doctor boot sweep + live rollup via additive App impl"
```

---

### Task 4: real `HealthCheck` for `SdStorage` (storage-fat32)

**Files:**
- Modify: `dap/storage-fat32/Cargo.toml` (optional `defmt` + `defmt` feature)
- Modify: `dap/storage-fat32/src/lib.rs` (`last` field on `SdStorage`, `HealthCheck` impl)
- Test: `dap/storage-fat32/tests/` (new `health.rs`, using the crate's existing RAM-block-device + FAT image fixture)

**Interfaces:**
- Consumes: `dap_core::obs::{Health, HealthCheck}`; `embedded_sdmmc::VolumeManager::iterate_dir`.
- Produces: `impl<D,T> HealthCheck for SdStorage<D,T>` — `COMPONENT = "storage"`; `check()` counts root-dir entries and caches `Health`; `last()` returns the cache.

- [ ] **Step 1: Write the failing test**

Create `dap/storage-fat32/tests/health.rs`. First open `dap/storage-fat32/tests/` (e.g. the existing `filesystem_swappability.rs` referenced by `dap/arch-tests`) and reuse its fixture builder (RAM `BlockDevice` + a small FAT32 image + a `TimeSource`) verbatim; then:

```rust
// Reuse the existing fixture helpers from this crate's test suite to build a
// &'static VolumeManager over a RAM FAT32 image with >=1 root file named "A.TXT".
// (Mirror the setup in the crate's existing storage tests.)
use dap_core::obs::{Health, HealthCheck};

#[test]
fn health_check_reports_ok_on_a_mounted_card() {
    let vm = fixture_volume_manager(); // &'static VolumeManager<Ram, FixedTime>
    let names: &'static [&'static str] = &["A.TXT"];
    let mut storage = storage_fat32::SdStorage::new(vm, embedded_sdmmc::VolumeIdx(0), names)
        .expect("mount");
    assert_eq!(storage.check(), Health::Ok);
    assert_eq!(storage.last(), Health::Ok);
    assert_eq!(<storage_fat32::SdStorage<_, _> as HealthCheck>::COMPONENT, "storage");
}
```

> The implementer fills `fixture_volume_manager()` / `Ram` / `FixedTime` from the crate's existing test fixtures — do not invent a new fixture if one exists.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p storage-fat32 --test health`
Expected: FAIL — `HealthCheck is not implemented for SdStorage`.

- [ ] **Step 3: Implement the impl + `last` field**

In `dap/storage-fat32/Cargo.toml`, add under `[dependencies]` and `[features]`:

```toml
# [dependencies]
defmt = { version = "1", optional = true }

# [features]
# Route this adapter's `obs` logging to defmt; also turns on dap-core's facade.
defmt = ["dep:defmt", "dap-core/defmt"]
```

In `dap/storage-fat32/src/lib.rs`:

Add the import near the top:

```rust
use dap_core::obs::{self, Health, HealthCheck};
```

Add a `last` field to `SdStorage` (struct at ~line 169) and init it in `new` (~line 188):

```rust
pub struct SdStorage<D: BlockDevice + 'static, T: TimeSource + 'static> {
    vm: &'static VolumeManager<D, T>,
    root: RawDirectory,
    names: &'static [&'static str],
    last: Health,
}
```

```rust
        Ok(Self { vm, root, names, last: Health::Ok })
```

Add the impl after the `Storage` impl (~line 211):

```rust
impl<D: BlockDevice + 'static, T: TimeSource + 'static> HealthCheck for SdStorage<D, T> {
    const COMPONENT: &'static str = "storage";

    fn check(&mut self) -> Health {
        let mut count: u32 = 0;
        let res = self.vm.iterate_dir(self.root, |_entry| {
            count += 1;
        });
        self.last = match res {
            Ok(()) => {
                obs::info!("[storage] root readable, {=u32} entries", count);
                Health::Ok
            }
            Err(_) => {
                obs::error!("[storage] root read failed");
                Health::Failed("root read failed")
            }
        };
        self.last
    }

    fn last(&self) -> Health {
        self.last
    }
}
```

> Confirm `iterate_dir`'s signature in embedded-sdmmc 0.10 (`iterate_dir(&self, dir: RawDirectory, func: impl FnMut(&DirEntry))`). It is the same call the deleted bring-up probe used.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p storage-fat32 --test health`
Expected: PASS.
Run: `cargo build -p storage-fat32 --features defmt --target thumbv7em-none-eabihf`
Expected: `Finished`.

- [ ] **Step 5: Commit**

```bash
git add dap/storage-fat32/Cargo.toml dap/storage-fat32/src/lib.rs dap/storage-fat32/tests/health.rs
git commit -m "feat(storage-fat32): real HealthCheck for SdStorage (root-dir probe)"
```

---

### Task 5: promote `SdStorage` into the App; replace the probe with `run_doctor`; route logging through `obs`

**Files:**
- Modify: `dap/board-h7a3/Cargo.toml` (enable `dap-core/defmt`, `storage-fat32/defmt` in `hardware`)
- Modify: `dap/board-h7a3/src/main.rs` (App type alias → real `SdStorage`; delete ad-hoc probe; `run_doctor()` at boot; convert `info!/error!` → `obs::*`)

**Interfaces:**
- Consumes: `App::run_doctor` (Task 3); `SdStorage: HealthCheck` (Task 4); existing `mount_sd`/`VOLUME_MGR`/`TRACK_NAMES`.
- Produces: a board that constructs `App<StubSink, SdStorage<..>, .., StubPower, StubControls, StubDisplay>` and logs a `run_doctor` sweep at boot.

- [ ] **Step 1: Enable defmt propagation**

In `dap/board-h7a3/Cargo.toml`, the `hardware` feature list: add `dap-core/defmt` and `storage-fat32/defmt` to the existing entries:

```toml
hardware = ["dep:embassy-executor", "dep:embassy-time", "dep:embassy-stm32",
            "dep:cortex-m-rt", "dep:cortex-m", "dep:defmt", "dep:defmt-rtt", "dep:panic-probe",
            "dep:soul-audio-core", "dep:static_cell", "dep:dap-core",
            "dep:embedded-sdmmc", "dep:embedded-hal-bus", "dep:storage-fat32", "dep:embedded-io",
            "dap-core/defmt", "storage-fat32/defmt"]
```

- [ ] **Step 2: Rework `main.rs` — real storage into the App + boot sweep**

In `dap/board-h7a3/src/main.rs`:

1. Change the `Dap` type alias (and the `AppStub` alias at ~line 230) so the storage param is the real `SdStorage` type (reuse the existing `DevSdCard`/`FixedTime`/`DevVolumeMgr` aliases):

```rust
type DapStorage = storage_fat32::SdStorage<DevSdCard, FixedTime>;
type Dap =
    App<StubSink, DapStorage, &'static mut [i32], StubPower, StubControls, StubDisplay, PRELOAD>;
```

2. In `main`, after `mount_sd(...)` and building the `&'static` names list, construct the real storage and pass it into `App::new` in place of `StubStorage`:

```rust
let storage = match TRACK_NAMES.get() {
    Some(names) => match DapStorage::new(vm, VolumeIdx(0), names) {
        Ok(s) => s,
        Err(e) => {
            obs::error!("[storage] SdStorage::new failed: {=?}", defmt::Debug2Format(&e));
            // fall back so the board still boots & the doctor reports the failure
            // (keep the existing error path; do not panic).
            // ... construct a StubStorage-backed app instead, or halt per existing policy.
            loop {}
        }
    },
    None => loop {},
};
let app = APP_CELL.init(App::new(
    StubSink, storage, board_scratch(), StubPower, StubControls, StubDisplay, AppConfig::default(),
));
```

> Match the exact existing `App::new` argument order and the existing `mount_sd`/names/`board_scratch` wiring. Keep the current failure policy (this repo does not `panic!` on the boot path); the snippet's `loop {}` is a placeholder for the existing halt/degrade path — reuse what `main.rs` already does.

3. Delete the ad-hoc probe block (`SdStorage::new` + `open(0)` + `Read::read` + the `sd: ...` logs that are NOT part of `mount_sd`), and replace it with one boot sweep after `App::new`:

```rust
let health = app.run_doctor();
obs::info!("[doctor] boot sweep complete, worst={=u8}", health.worst().rank());
```

4. Convert every remaining `info!(...)`/`error!(...)` in `main.rs` to `obs::info!(...)`/`obs::error!(...)`, and remove `use defmt::{info, error, ...}`. Add `use dap_core::obs;`. (Keep `use defmt_rtt as _;` and `use panic_probe as _;` — those are not logging-macro imports.)

- [ ] **Step 3: Build for target**

Run: `cargo build -p board-h7a3 --release --features hardware --target thumbv7em-none-eabihf`
Expected: `Finished`.

- [ ] **Step 4: Flash + verify on hardware**

Run: `probe-rs run --chip STM32H7A3ZITxQ target/thumbv7em-none-eabihf/release/board-h7a3` (Ctrl-C after ~10 s)
Expected RTT contains:
```
[doctor] unit storage: 0
[doctor] integ storage->decode: 0
[doctor] boot sweep complete, worst=0
```
(`0` = `Health::Ok::rank()`.) If `storage->decode` shows `2` (`Failed`), the card/wiring regressed — stop and diagnose before proceeding.

- [ ] **Step 5: Commit**

```bash
git add dap/board-h7a3/Cargo.toml dap/board-h7a3/src/main.rs
git commit -m "feat(board-h7a3): real SdStorage in the App; boot run_doctor replaces the probe"
```

---

### Task 6: ADR 0017 — structured logging only (+ arch-test)

**Files:**
- Create: `docs/adr/0017-structured-logging-only.md`
- Modify: `dap/arch-tests/src/adr.rs` (add `LOG_ONLY` const + `ALL` entry)
- Modify: `docs/adr/README.md` (index row), `tools/adr-paths.sh` (var)
- Create: `dap/arch-tests/tests/obs_logging.rs`

**Interfaces:**
- Consumes: `dap_arch_tests::adr`.
- Produces: `adr::LOG_ONLY`; test `the_firmware_logs_only_through_obs`.

- [ ] **Step 1: Write the failing test**

Create `dap/arch-tests/tests/obs_logging.rs`:

```rust
//! ADR 0017: the `obs` facade is the only logging in firmware crates. Raw defmt,
//! `log`, and `print*!` are banned outside `dap-core/src/obs.rs`. Text-only.

use dap_arch_tests::adr;
use std::path::PathBuf;

fn read(rel: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|_| panic!("read {rel}"))
}

/// Firmware source files that must log only through `obs` (obs.rs is the one
/// sanctioned place defmt is named).
const FIRMWARE_SRCS: &[&str] = &[
    "core/src/app.rs",
    "core/src/audio.rs",
    "core/src/doctor.rs",
    "core/src/power.rs",
    "core/src/stub.rs",
    "storage-fat32/src/lib.rs",
    "board-h7a3/src/main.rs",
];

const BANNED: &[&str] = &[
    "use defmt::",
    "defmt::info!",
    "defmt::warn!",
    "defmt::error!",
    "defmt::debug!",
    "defmt::trace!",
    "defmt::println!",
    "log::info!",
    "log::warn!",
    "log::error!",
    "println!",
    "print!",
    "eprintln!",
    "eprint!",
];

#[test]
fn the_firmware_logs_only_through_obs() {
    for rel in FIRMWARE_SRCS {
        let src = read(rel);
        for pat in BANNED {
            assert!(
                !src.contains(pat),
                "{rel} must log only through `dap_core::obs` — found `{pat}`. Route it through \
                 obs::info!/warn!/error!. {}",
                adr::LOG_ONLY.see()
            );
        }
    }
}
```

> `Debug2Format` in `main.rs` is `defmt::Debug2Format` — a *type*, not a logging macro, and the substring `defmt::` alone is not banned, only `defmt::<level>!`. If `main.rs` references `defmt::Debug2Format`, that is allowed. (Confirm no banned substring appears incidentally.)

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p dap-arch-tests --test obs_logging`
Expected: FAIL — `cannot find value LOG_ONLY in module adr`.

- [ ] **Step 3: Register ADR 0017**

Add to `dap/arch-tests/src/adr.rs` (const + `ALL` entry):

```rust
pub const LOG_ONLY: Adr = Adr {
    id: "0017",
    slug: "structured-logging-only",
    title: "The obs facade is the only logging in firmware crates",
};
```
```rust
    &LOG_ONLY,
```

Create `docs/adr/0017-structured-logging-only.md`:

```markdown
# ADR 0017: The obs facade is the only logging in firmware crates

- Status: Accepted
- Date: 2026-12-15
- Enforced by: `the_firmware_logs_only_through_obs` (`dap/arch-tests/tests/obs_logging.rs`)

## Context

Diagnosing the board over RTT only works if every log line is structured and
discoverable. Ad-hoc `defmt::info!`, `log`, or `println!` calls scattered across
crates defeat that: no consistent component tag, no single place to gate or
reshape output, and (for `println!`) nothing reaches RTT at all.

## Decision

All firmware logging goes through `dap_core::obs::{info,warn,error}!`. `defmt` is
named in exactly one place — `dap-core/src/obs.rs`, where the facade lives — and is
an optional dependency that compiles to a no-op on host builds. Raw `defmt::<level>!`,
`log::<level>!`, and `print!/println!/eprint!/eprintln!` are banned in firmware
sources (`dap-core` except `obs.rs`, `storage-fat32`, `board-h7a3`).

## Consequences

Every log line carries an `[component]` tag by convention and is gated by one
feature in one module. The arch-test greps the firmware sources for the banned
forms. Tests, benches, and examples are exempt (not shipping firmware).
```

Add to `docs/adr/README.md` index table (after the 0016 row):

```markdown
| [0017](0017-structured-logging-only.md) | The `obs` facade is the only logging in firmware crates | `the_firmware_logs_only_through_obs` |
```

Add to `tools/adr-paths.sh`:

```sh
ADR_LOG_ONLY="docs/adr/0017-structured-logging-only.md"
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p dap-arch-tests --test obs_logging`
Expected: PASS.
Run: `cargo test -p dap-arch-tests --test adr_registry`
Expected: PASS (`every_adr_is_registered` sees 0017 in all four places).

- [ ] **Step 5: Commit**

```bash
git add dap/arch-tests/src/adr.rs dap/arch-tests/tests/obs_logging.rs docs/adr/0017-structured-logging-only.md docs/adr/README.md tools/adr-paths.sh
git commit -m "test(arch): ADR 0017 — structured logging only (obs facade)"
```

---

### Task 7: ADR 0018 — every slice has a health check + an integration check (+ arch-test)

**Files:**
- Create: `docs/adr/0018-every-slice-has-a-health-check.md`
- Modify: `dap/arch-tests/src/adr.rs` (`SLICE_HEALTH` const + `ALL`)
- Modify: `docs/adr/README.md`, `tools/adr-paths.sh`
- Create: `dap/arch-tests/tests/slice_health.rs`

**Interfaces:**
- Consumes: `dap_arch_tests::adr`.
- Produces: `adr::SLICE_HEALTH`; test `every_slice_reports_health`.

- [ ] **Step 1: Write the failing test**

Create `dap/arch-tests/tests/slice_health.rs`:

```rust
//! ADR 0018: every port adapter implements `HealthCheck`, and the doctor runs at
//! least one integration check. Source-level (text) assertions, like ADR 0016.

use dap_arch_tests::adr;
use std::path::PathBuf;

fn read(rel: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|_| panic!("read {rel}"))
}

#[test]
fn every_slice_reports_health() {
    let stub = read("core/src/stub.rs");
    for ty in ["StubSink", "StubStorage", "StubControls", "StubPower", "StubDisplay"] {
        assert!(
            stub.contains(&format!("impl HealthCheck for {ty}")),
            "{ty} must implement HealthCheck (every slice adapter reports health). {}",
            adr::SLICE_HEALTH.see()
        );
    }

    let sd = read("storage-fat32/src/lib.rs");
    assert!(
        sd.contains("HealthCheck for SdStorage"),
        "SdStorage must implement HealthCheck. {}",
        adr::SLICE_HEALTH.see()
    );

    let app = read("core/src/app.rs");
    assert!(
        app.contains("\"storage->decode\""),
        "the doctor must register >=1 integration check (storage->decode). {}",
        adr::SLICE_HEALTH.see()
    );
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p dap-arch-tests --test slice_health`
Expected: FAIL — `cannot find value SLICE_HEALTH in module adr`.

- [ ] **Step 3: Register ADR 0018**

Add to `dap/arch-tests/src/adr.rs`:

```rust
pub const SLICE_HEALTH: Adr = Adr {
    id: "0018",
    slug: "every-slice-has-a-health-check",
    title: "Every slice adapter implements HealthCheck; the doctor runs integration checks",
};
```
```rust
    &SLICE_HEALTH,
```

Create `docs/adr/0018-every-slice-has-a-health-check.md`:

```markdown
# ADR 0018: Every slice adapter implements HealthCheck; the doctor runs integration checks

- Status: Accepted
- Date: 2026-12-15
- Enforced by: `every_slice_reports_health` (`dap/arch-tests/tests/slice_health.rs`)

## Context

The value of a boot "doctor" is only as complete as its coverage. If a new slice
can ship without a health check, the board can boot "green" while a whole
subsystem is untested. Unit checks alone also miss cross-slice breakage, so the
doctor must run integration checks too.

## Decision

Every port adapter (the stubs today, each real driver as Phase E lands it)
implements `dap_core::obs::HealthCheck` with a non-empty `COMPONENT`. The doctor
(`App::run_doctor`) runs every unit `check()` plus at least one integration check
(`storage->decode` in Phase 1); each real slice adds its own integration as it
goes live.

## Consequences

A new adapter that forgets its health check fails the build. The arch-test asserts
the `HealthCheck` impls exist and that the doctor registers the integration check.
```

Add to `docs/adr/README.md`:

```markdown
| [0018](0018-every-slice-has-a-health-check.md) | Every slice adapter implements `HealthCheck`; doctor runs integration checks | `every_slice_reports_health` |
```

Add to `tools/adr-paths.sh`:

```sh
ADR_SLICE_HEALTH="docs/adr/0018-every-slice-has-a-health-check.md"
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p dap-arch-tests --test slice_health`
Expected: PASS.
Run: `cargo test -p dap-arch-tests --test adr_registry`
Expected: PASS.

- [ ] **Step 5: Full arch-test + workspace sweep**

Run: `cargo test -p dap-arch-tests`
Run: `cargo build --workspace` (host) and `cargo build -p board-h7a3 --release --features hardware --target thumbv7em-none-eabihf`
Expected: all pass / `Finished`.

- [ ] **Step 6: Commit**

```bash
git add dap/arch-tests/src/adr.rs dap/arch-tests/tests/slice_health.rs docs/adr/0018-every-slice-has-a-health-check.md docs/adr/README.md tools/adr-paths.sh
git commit -m "test(arch): ADR 0018 — every slice has a health check + integration"
```

---

## Self-Review

**Spec coverage:**
- obs facade (spec §3.1) → Task 1. HealthCheck/Health → Task 1. Doctor + SystemHealth + boot sweep + live state (§3.2) → Task 3. Integration check `storage→decode` (§3.3) → Task 3. Per-slice unit checks (§4): stubs → Task 2, real storage → Task 4. Storage promotion (§6) → Task 5. ADR 0017 (§5) → Task 6. ADR 0018 (§5) → Task 7. ADR 0019 + slice restructure (§7 Phase 2) → **deferred to a later plan**, as the spec sequences it.
- Testing (§9): host stub unit test (Task 3), storage fixture test (Task 4), on-hardware boot sweep (Task 5), arch-tests (Tasks 6–7). The host green-path sim test is intentionally dropped from Phase 1 (sim adapters are test infra, out of ADR 0018 scope); run_doctor's aggregation is covered by the stub unit test + hardware.

**Placeholder scan:** The three "match the existing signature/fixture" notes (App::new order, AudioPlayer field name, storage-fat32 fixture, `iterate_dir` signature, the `main.rs` halt policy) are verification prompts against real existing code, not missing content — each step still shows the exact code to write. No "TBD/TODO/handle errors".

**Type consistency:** `Health`/`HealthCheck`/`SystemHealth` names, `COMPONENT`/`check`/`last`/`worst`/`push`/`iter`, `run_doctor`/`system_health`, `storage`/`storage_mut`, and the `"storage->decode"` integration key are used identically across Tasks 1→3→4→5→7. `obs::{info,warn,error}!` signature is `(fmt_literal, args…)` everywhere.
