# Firmware Observability & Health-Check Architecture — Design

- Status: Draft (awaiting review)
- Date: 2026-12-15
- Scope: `dap/` firmware (STM32H7A3ZITxQ on NUCLEO-H7A3ZI-Q dev board)
- Supersedes nothing; extends the ADR system (adds ADR 0017–0019)

## 1. Why

The storage bring-up we just ran proved how valuable "the board tells you what is
wrong over RTT" is: a single probe logged `card detected → listed files → read bytes
→ OK end-to-end`, and a mis-wire would have stopped at an exact, named step. That
diagnostic power exists for **one** slice, as an ad-hoc probe in `board-h7a3/main.rs`,
and nowhere else. Every other port is a `dap_core::stub` placeholder, and every
future hardware bring-up (audio SAI/I²S, e-ink SSD1677, wheel/button GPIO, fuel-gauge
I²C — the roadmap's "Phase E") would otherwise re-invent that diagnosis by hand.

This design generalizes the probe into a **health-check + observability layer** every
slice plugs into, so the board self-diagnoses the same way for all of them, and makes
the slices and their contracts readable at a glance — all enforced by ADR→arch-tests
in the existing pattern (one constants module `dap_arch_tests::adr`, one test per rule).

### Current state (precise)
- Board healthy: SMPS deadlock fixed (`DirectSMPS`, ADR 0016), boots clean, reflashes.
- Storage **hardware path** proven by a bring-up probe that runs *before* `App::new`.
- The real `App` is still `App<StubSink, StubStorage, StubPower, StubControls,
  StubDisplay>` — **every port is a stub**, including storage.

## 2. Goals / Non-goals

**Goals**
1. A `HealthCheck` contract every adapter (stub and real) implements — a **unit**
   self-test returning a structured `Health`, plus a cached **live** last-known value.
2. A **Doctor** that runs a **boot sweep** (all unit checks + registered **integration**
   checks) and holds the **live** aggregate `SystemHealth`, readable any time.
3. A single structured-logging **facade** (`obs`) over defmt — `component · event ·
   fields` — that is the *only* sanctioned logging in firmware crates.
4. Enforcement via three new ADRs, each with an arch-test (same shape as 0016):
   structured-logging-only, every-slice-has-a-health-check + integration checks, and a
   strict vertical-slice folder layout.
5. Promote storage from probe to the App's first **real** port (`StubStorage` →
   `SdStorage`), with the probe logic re-homed as storage's health check.

**Non-goals**
- No real audio/display/controls/power drivers here — they stay stubbed; this builds
  the harness they will each land into. Their `HealthCheck` impls on the *stubs* are
  trivial (always `Ok`) and get real bodies when the real driver arrives.
- No remote/host telemetry, no on-device command shell. Boot sweep + live state only.
- No allocation, no `unsafe` (inherited crate invariants: `no_std`, `forbid(unsafe_code)`).

## 3. Architecture

### 3.1 `dap_core::obs` — the contract + logging facade

```rust
/// One component's health. `no_std`, no alloc: detail is a &'static str.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Ok,
    Degraded(&'static str), // works, not fully (e.g. display LUT stale)
    Failed(&'static str),   // broken (e.g. card not found)
}

/// A unit self-test for one slice's adapter. The adapter owns the hardware,
/// so it owns the probe. `check()` runs the probe (and emits structured detail
/// via `obs`); `last()` returns the cached result for live reads.
pub trait HealthCheck {
    const COMPONENT: &'static str; // slice name: "storage", "audio", …
    fn check(&mut self) -> Health;
    fn last(&self) -> Health;
}
```

Logging facade (level-specific macros over defmt, enforcing a fixed shape):

```rust
obs::info!("storage", "card_detected", bytes = n, fs = "fat32");
obs::warn!("display", "lut_stale", age_ms = a);
obs::error!("power", "gauge_nak", addr = 0x36);
// expands to a defmt record: [storage] card_detected bytes=… fs=…
```

`obs::{info,warn,error}!(component, event [, k = v]*)`. The component is a
`&'static str` (in practice `T::COMPONENT`). This is the single allowed logging call
in firmware crates; it lives in `obs` and is the *only* place `defmt::*!` is permitted.

### 3.2 `dap_core::doctor` — boot sweep, integration checks, live aggregate

```rust
/// Rolled-up system health: one entry per unit + one per integration check.
pub struct SystemHealth { /* fixed-capacity, no alloc */ }
impl SystemHealth {
    pub fn worst(&self) -> Health;          // Ok / Degraded / Failed rollup
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, Health)>;
}
```

The Doctor is reached through the App (the App owns every adapter). We add an
**additive** impl block to `App` gated on the ports implementing `HealthCheck`:

```rust
impl<Sk, St, Scr, Pw, Ct, Dp, const P: usize> App<Sk, St, Scr, Pw, Ct, Dp, P>
where Sk: Sink + HealthCheck, St: Storage + HealthCheck, Pw: Power + HealthCheck,
      Ct: Controls + HealthCheck, Dp: /*Display*/ + HealthCheck
{
    /// Boot sweep: every unit `check()` + the integration checks; logs a
    /// one-glance summary via `obs`; returns the aggregate.
    pub fn run_doctor(&mut self) -> SystemHealth;
    /// Live aggregate from cached `last()` values — cheap, no hardware I/O.
    pub fn system_health(&self) -> SystemHealth;
}
```

This does **not** change `App`'s base signature or any existing call site — it is a
new impl with extra bounds. Boards whose adapters implement `HealthCheck` (all of
them, see §4) get `run_doctor()`/`system_health()`; nothing else is affected.

**Boot:** `board-h7a3/main.rs` calls `app.run_doctor()` once after construction and
before the run loop, replacing today's ad-hoc probe. **Live:** the run loop can read
`app.system_health()` any time (e.g. on a heartbeat or a fault).

### 3.3 Integration checks

Unit checks test a slice in isolation (did my hardware init/respond?). Integration
checks test slices *together* and live in `doctor` as functions the Doctor runs with
the App's real ports — e.g. `storage→decode`: open track 0 and probe its container
header (the exact cross-slice path the probe exercised). Phase 1 ships the
`storage→decode` integration check; each later slice adds its own as it goes real
(e.g. `decode→sink`, `power→clock-profile`).

## 4. Per-slice health checks (what each probes)

| Slice | Unit check (`check()`) | Integration check |
|-------|------------------------|-------------------|
| storage | card present + FAT mounts + root readable | `storage→decode`: open track, probe header |
| audio | sink reports a valid `StreamInfo` (SAI/I²S lock, when real) | `decode→sink`: one frame writes (later) |
| display | controller ID / panel responds (when real) | `app→display`: a full refresh completes (later) |
| controls | GPIO/encoder reads a sane idle (when real) | — |
| power | gauge/charger I²C ACKs, SoC in range | `power→clock`: profile change applies (later) |

Phase 1: every **stub** adapter gets a trivial `HealthCheck` (`Ok`, `COMPONENT` set)
so the full App has a complete, aggregatable `SystemHealth` today. The **storage** unit
check is real immediately (§6). Real bodies replace the trivial stubs per Phase E slice.

## 5. Enforcement — three ADRs, three arch-tests

Each ADR links through `dap_arch_tests::adr` and names its test in the failure message,
exactly like ADR 0016. `every_adr_is_registered` keeps the set, the module, the index,
and `tools/adr-paths.sh` in sync.

- **ADR 0017 — structured logging only.** The `obs` facade is the sole logging API.
  Test `the_firmware_logs_only_through_obs` greps firmware-crate sources (`dap-core`
  except `obs.rs`, `board-h7a3`, `storage-fat32`, `eink-ssd1677`) and fails on
  `use defmt::{… info/warn/error/debug/trace …}`, bare `info!/warn!/error!/debug!/
  trace!(`, `defmt::{info,…}!`, `log::`, and `print!/println!/eprintln!`. Tests,
  benches, examples, and `obs.rs` are exempt.

- **ADR 0018 — every slice has a health check; the Doctor runs integrations.** Test
  `every_slice_reports_health` asserts each port adapter (stub + real) implements
  `HealthCheck` with a non-empty `COMPONENT`, and that `doctor` registers ≥1
  integration check. (Source-level assertions, in the existing text-plus-compile style.)

- **ADR 0019 — strict vertical-slice layout.** (Phase 2.) Test
  `slices_are_vertically_sliced` asserts every `dap/core/src/slices/<name>/` directory
  contains `port.rs` + `health.rs`, and that no slice imports another (0002 already
  guards cross-slice isolation; this guards the *shape*).

## 6. Storage promotion (thread #1), landed with Phase 1

The probe in `main.rs` already proves `SdStorage`/`SdSource` over SPI3/CN8. Phase 1
re-homes it as the storage slice's real `HealthCheck` and wires the real adapter into
the App:

1. `impl HealthCheck for SdStorage` (in `storage-fat32`): `check()` = detect card →
   mount FAT → read root → cache `Health`; `COMPONENT = "storage"`.
2. `board-h7a3/main.rs` constructs `App::new(StubSink, `**`SdStorage`**`, StubPower,
   StubControls, StubDisplay)` — storage is the App's first real port.
3. The ad-hoc probe block is deleted; `app.run_doctor()` now exercises the same path
   through the storage unit check + the `storage→decode` integration check.

Open sub-point for the plan: the App drives storage via the `.soulidx` catalog, while
the probe opened a raw directory index. Phase 1 keeps the integration check opening
track 0 by the same catalog path the App uses, so the check exercises the real flow.

## 7. Phasing

**Phase 1 — Observability on the current layout (ships working, diagnosable firmware):**
`obs` module (Health, HealthCheck, facade) · `doctor` module (SystemHealth, boot sweep,
`storage→decode` integration check) · `HealthCheck` on all five adapters (storage real,
rest trivial) · additive `App::run_doctor`/`system_health` · storage promoted into the
App (§6) · ADR 0017 + 0018 and their tests · `main.rs` boot sweep replaces the probe.

**Phase 2 — Vertical-slice restructure (readability + ADR 0019):** reorganize
`dap/core/src` into `slices/{audio,power,display,controls,storage}/{port.rs, service.rs,
health.rs}`, keep `app.rs/firmware.rs/doctor.rs/obs.rs/lib.rs` at the top, update imports
and arch-tests, add ADR 0019. Adapters stay as their own crates (`storage-fat32`,
`eink-ssd1677`); a slice spans core-contract + adapter.

## 8. File structure

**Phase 1 (new/changed):**
```
dap/core/src/obs.rs                 (Health, HealthCheck, obs::{info,warn,error}!)
dap/core/src/doctor.rs              (SystemHealth, Doctor, integration checks)
dap/core/src/app.rs                 (+ additive HealthCheck-bounded impl block)
dap/core/src/stub.rs                (+ trivial HealthCheck for all 5 stubs)
dap/storage-fat32/src/…             (+ HealthCheck for SdStorage)
dap/board-h7a3/src/main.rs          (SdStorage into App; run_doctor; probe removed)
dap/arch-tests/src/adr.rs           (+ LOG_ONLY, SLICE_HEALTH consts)
dap/arch-tests/tests/obs_logging.rs            (ADR 0017)
dap/arch-tests/tests/slice_health.rs           (ADR 0018)
docs/adr/0017-structured-logging-only.md
docs/adr/0018-every-slice-has-a-health-check.md
docs/adr/README.md, tools/adr-paths.sh         (register 0017/0018)
```

**Phase 2 (adds):** `dap/core/src/slices/**`, `docs/adr/0019-vertical-slice-layout.md`,
`dap/arch-tests/tests/slice_layout.rs`, adr registrations.

## 9. Testing

- **Host (dap-sim):** `Sim*` adapters implement `HealthCheck`; a headless test asserts
  `run_doctor()` returns `Ok` with the expected per-component entries, and that a
  forced failure (a `Sim` adapter returning `Failed`) rolls up to `worst() == Failed`.
- **On-hardware:** `app.run_doctor()` over RTT shows the storage unit + `storage→decode`
  integration passing on the real card (re-running what we just saw, now structured).
- **Arch-tests:** ADR 0017/0018 (Phase 1), 0019 (Phase 2) fail the build on violation.

## 10. Risks / open points

- **App generic bounds.** The `HealthCheck`-bounded impl is additive, but every port
  type (stubs, `Sim*`, real adapters) must implement `HealthCheck` or the board/sim
  won't get `run_doctor()`. Mitigated by adding the trivial impls in the same phase.
- **Doctor ↔ App ownership.** Integration checks need multiple ports at once; the App
  owns them, so integrations are App-method-dispatched `doctor` functions, not a
  free-standing Doctor holding borrows. Chosen to avoid borrow-splitting the App.
- **ADR 0017 false positives.** The grep must exempt `obs.rs`, doc comments, and
  test/bench/example trees; the test enumerates firmware src files explicitly.
```

Decided: logging facade = a real `obs::{info,warn,error}!` macro layer (cleanest to enforce).
