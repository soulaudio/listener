# USB device identity + firmware versioning — foundation slice — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the firmware a host-tested logical USB identity + build-time version, surfaced on the SD card as a `device.json` written on boot — the host-testable foundation of epic #101 (#95/#96/#97/#98/#99); #100 enumeration is deferred to a hardware session.

**Architecture:** All identity *logic* lives in a new pure `dap-core::identity` module (no_std, no unsafe, no embassy) → host + target buildable, fully host-testable. `board-h7a3` consumes it to write `device.json` (compile-checked for target, not flashed this session). The USB *connector* (micro-B → USB-C) is a `dap-hw-spec` fact, not identity logic — guarded by an arch-test. The VID/PID decision is recorded as ADR 0019 and pinned by a drift test.

**Tech Stack:** Rust (no_std for `dap-core`/`board-h7a3`), `heapless` 0.9, `vergen-gix` 10 (build-dep), `embedded-sdmmc` 0.10, `embassy-stm32` 0.6 (`uid::uid()`), `dap-arch-tests` (host/std golden + drift gates).

## Global Constraints

- `dap-core`: `#![cfg_attr(not(test), no_std)]`, `#![forbid(unsafe_code)]`, no `alloc`, no embassy, no nightly. (verbatim from spec)
- No `serde`/`serde-json` on the device path — `device.json` is hand-rolled into a `heapless::String`. (verbatim)
- Identity is **logical only**: `dap-core::identity` references no USB connector, PHY, or board/embassy type. (verbatim)
- Logging only via the `obs` facade (ADR 0017); the identity module stays log-free (it is pure). (verbatim)
- `VID = 0x1209`, `PID = 0x0001` (pid.codes **Test PID — do not ship**), `PRODUCT = "Soul Audio Listener"`, `MANUFACTURER = "Soul Audio"`, `BCD_USB = 0x0210`. (verbatim)
- `DEVICE_JSON_PATH = "DEVICE.JSON"` (8.3-safe), `DEVICE_FILE_SCHEMA = 1`, `DEVICE_FILE_RESERVE_BYTES = 4096`. (verbatim)
- Pin/peripheral scan (`the_firmware_core_names_no_pin_or_peripheral`) reads **all** of `dap/core/src` including string literals in `#[cfg(test)]` code → inline test fixtures must NOT contain a `P[A-K][digit]` substring (e.g. `PA0`, `PE2`) or a peripheral name (`SAI1`, `SPI1`, `SDMMC1`, …). Keep heavy golden fixtures in `dap/arch-tests` (host/std, not scanned).
- All `cargo`/tooling commands run from `dap/` unless noted. Run `cargo fmt --all` (in `dap/`) before each commit; keep `tools/check-arch-boundaries.sh` and the arch gates green.

---

### Task 1: `dap-core::identity` module scaffold + build-time firmware version (#95)

**Files:**
- Modify: `dap/core/Cargo.toml` (add `[build-dependencies]`)
- Create: `dap/core/build.rs`
- Create: `dap/core/src/identity.rs`
- Modify: `dap/core/src/lib.rs` (add `pub mod identity;`)

**Interfaces:**
- Produces:
  - `pub struct FirmwareVersion { pub semver: &'static str, pub git_sha: Option<&'static str>, pub git_dirty: bool, pub git_describe: Option<&'static str>, pub build_timestamp: Option<&'static str> }`
  - `impl FirmwareVersion { pub fn current() -> Self }`
  - `pub fn write_full_version(v: &FirmwareVersion, out: &mut impl core::fmt::Write) -> core::fmt::Result` — writes `"{semver}"`, then `"+g{sha}"` if `git_sha`, then `".dirty"` if `git_dirty`.

- [ ] **Step 1: Add `pub mod identity;` to `dap/core/src/lib.rs`** (after `pub mod firmware;`)

```rust
pub mod firmware;
pub mod identity;
pub mod obs;
```

- [ ] **Step 2: Write the failing test (inline in `dap/core/src/identity.rs`)**

Create `dap/core/src/identity.rs` with just:

```rust
//! Logical device identity + build-time firmware version.
//!
//! Pure data + pure functions: `no_std`, no `unsafe`, no embassy, no board or
//! USB-connector knowledge. The board (`board-h7a3`) consumes these to build an
//! `embassy_usb::Config` and to write `device.json`; the host tests + golden
//! gates (`dap-arch-tests`) assert the values.

/// The firmware version: crate semver plus git provenance embedded at build time
/// (see `build.rs`). Git fields are `Option` so a non-git build still works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirmwareVersion {
    pub semver: &'static str,
    pub git_sha: Option<&'static str>,
    pub git_dirty: bool,
    pub git_describe: Option<&'static str>,
    pub build_timestamp: Option<&'static str>,
}

impl FirmwareVersion {
    /// This build's version, read from the env the `build.rs` emitted.
    pub fn current() -> Self {
        Self {
            semver: env!("CARGO_PKG_VERSION"),
            git_sha: option_env!("VERGEN_GIT_SHA"),
            git_dirty: matches!(option_env!("VERGEN_GIT_DIRTY"), Some("true")),
            git_describe: option_env!("VERGEN_GIT_DESCRIBE"),
            build_timestamp: option_env!("VERGEN_BUILD_TIMESTAMP"),
        }
    }
}

/// Write `"{semver}"`, then `"+g{sha}"` if a SHA is present, then `".dirty"` when
/// the tree was dirty — the `+build`-metadata semver form, composed host-side.
pub fn write_full_version(v: &FirmwareVersion, out: &mut impl core::fmt::Write) -> core::fmt::Result {
    out.write_str(v.semver)?;
    if let Some(sha) = v.git_sha {
        out.write_str("+g")?;
        out.write_str(sha)?;
    }
    if v.git_dirty {
        out.write_str(".dirty")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_version_is_the_crate_semver() {
        assert_eq!(FirmwareVersion::current().semver, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn full_version_composes_semver_sha_and_dirty() {
        let v = FirmwareVersion {
            semver: "0.1.0",
            git_sha: Some("9f3a2c1"),
            git_dirty: true,
            git_describe: Some("v0.1.0-0-g9f3a2c1"),
            build_timestamp: Some("2026-12-17T00:00:00.000000000Z"),
        };
        let mut s = heapless::String::<64>::new();
        write_full_version(&v, &mut s).unwrap();
        assert_eq!(s.as_str(), "0.1.0+g9f3a2c1.dirty");
    }

    #[test]
    fn full_version_without_git_is_just_semver() {
        let v = FirmwareVersion {
            semver: "0.1.0",
            git_sha: None,
            git_dirty: false,
            git_describe: None,
            build_timestamp: None,
        };
        let mut s = heapless::String::<64>::new();
        write_full_version(&v, &mut s).unwrap();
        assert_eq!(s.as_str(), "0.1.0");
    }
}
```

- [ ] **Step 3: Run the test to verify it compiles + passes (no git env yet → the `current` test still passes; git fields are `None`)**

Run: `cargo test -p dap-core identity::tests`
Expected: the three tests pass. (`current_version_is_the_crate_semver` and the two `full_version_*` fixtures don't need `build.rs` yet.)

- [ ] **Step 4: Add the `vergen-gix` build-dependency to `dap/core/Cargo.toml`**

Append at the end of the file:

```toml
[build-dependencies]
# Pure-Rust (gix backend) build-time git provenance → VERGEN_GIT_SHA / _DESCRIBE /
# _DIRTY + VERGEN_BUILD_TIMESTAMP, read via option_env! in `identity`. Emits
# cargo:rerun-if-changed on git HEAD automatically.
vergen-gix = { version = "10", features = ["build"] }
```

- [ ] **Step 5: Create `dap/core/build.rs`**

```rust
//! Emit build-time firmware provenance for `dap_core::identity`.
//!
//! `vergen-gix` (pure-Rust gix backend) sets VERGEN_GIT_SHA / VERGEN_GIT_DESCRIBE
//! / VERGEN_GIT_DIRTY and VERGEN_BUILD_TIMESTAMP as `rustc-env`, read with
//! `option_env!`. It also emits `cargo:rerun-if-changed=.git/HEAD` so the SHA
//! can't go stale. A build with no git (CI tarball, shallow clone) is tolerated:
//! the emit is best-effort and the `option_env!` sites fall back to `None`.
use vergen_gix::{Build, Emitter, Gix};

fn main() {
    let emit = || -> Result<(), Box<dyn std::error::Error>> {
        let build = Build::builder().build_timestamp(true).build()?;
        let gix = Gix::builder()
            .sha(true)
            .describe(true, true, None)
            .dirty(true)
            .build()?;
        Emitter::default()
            .add_instructions(&build)?
            .add_instructions(&gix)?
            .emit()?;
        Ok(())
    };
    if let Err(e) = emit() {
        // Non-fatal: keep the build working off-git. `option_env!` yields None.
        println!("cargo:warning=vergen-gix provenance unavailable: {e}");
    }
}
```

> **Note for the implementer — verify the exact `vergen-gix` 10.x builder method names** against `cargo doc -p vergen-gix --open` or docs.rs before relying on them: the method set is `Build::builder().build_timestamp(true)` and `Gix::builder().sha(<short:bool>).describe(<tags,dirty,matches>).dirty(<include_untracked:bool>)`. If a signature differs, adjust the call — the *outputs* (`VERGEN_GIT_SHA`, `VERGEN_GIT_DESCRIBE`, `VERGEN_GIT_DIRTY`, `VERGEN_BUILD_TIMESTAMP`) are what matter. If `.sha(true)` yields a full (not short) SHA, that is acceptable — `write_full_version` just emits whatever SHA string is present.

- [ ] **Step 6: Build + run identity tests with provenance present**

Run: `cargo test -p dap-core identity::tests`
Expected: PASS. Then sanity-check the env is wired:

Run: `cargo build -p dap-core -v 2>&1 | grep -i vergen` (optional) — confirms the build-dep compiled.

- [ ] **Step 7: Gate the new build-dep through supply-chain**

Run (from repo root): `cargo deny check 2>&1 | tail -40`
Expected: PASS. **If `cargo deny` or `cargo vet` blocks `gix`/its tree** (advisory, ban, or missing audit): add the minimal required `ignore`/audit entries to `deny.toml` / `supply-chain/audits.toml` **only if clearly benign**, OR fall back to the no-dep `build.rs` below and remove the `vergen-gix` build-dep. Report which path you took.

Fallback `build.rs` (no new dependency — uses the `git` CLI; `option_env!` sites already tolerate absence):

```rust
//! Fallback provenance via the `git` CLI (used only if vergen-gix cannot clear
//! supply-chain). Emits the same VERGEN_* env vars; best-effort + rerun-if-changed.
use std::process::Command;
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
fn main() {
    if let Some(sha) = git(&["rev-parse", "--short", "HEAD"]) {
        println!("cargo:rustc-env=VERGEN_GIT_SHA={sha}");
    }
    if let Some(desc) = git(&["describe", "--tags", "--always", "--dirty"]) {
        println!("cargo:rustc-env=VERGEN_GIT_DESCRIBE={desc}");
    }
    let dirty = git(&["status", "--porcelain"]).map(|s| !s.is_empty()).unwrap_or(false);
    println!("cargo:rustc-env=VERGEN_GIT_DIRTY={dirty}");
    // No reliable build timestamp without a dep; leave VERGEN_BUILD_TIMESTAMP unset.
    for p in [".git/HEAD", ".git/index"] { println!("cargo:rerun-if-changed={p}"); }
    println!("cargo:rerun-if-changed=build.rs");
}
```

- [ ] **Step 8: Commit**

```bash
cd dap && cargo fmt --all && cd ..
git add dap/core/Cargo.toml dap/core/build.rs dap/core/src/identity.rs dap/core/src/lib.rs
git commit -m "feat(identity): build-time firmware version accessor (#95)"
```

---

### Task 2: identity constants + serial + bcdDevice + `UsbIdentity` + `ProductionReadiness` (#96)

**Files:**
- Modify: `dap/core/src/identity.rs`

**Interfaces:**
- Consumes: `FirmwareVersion` (Task 1).
- Produces:
  - `pub const VID: u16 = 0x1209; pub const PID: u16 = 0x0001; pub const PRODUCT: &str = "Soul Audio Listener"; pub const MANUFACTURER: &str = "Soul Audio"; pub const BCD_USB: u16 = 0x0210;`
  - `pub const fn bcd_device_from_semver(major: u8, minor: u8) -> u16`
  - `pub fn bcd_device_current() -> u16`
  - `pub fn serial_from_uid(uid: &[u8; 12]) -> heapless::String<24>`
  - `pub enum ProductionReadiness { Prototype { blocks_release: &'static str }, Assigned }`
  - `pub fn production_readiness() -> ProductionReadiness`
  - `pub struct UsbIdentity { pub vid: u16, pub pid: u16, pub product: &'static str, pub manufacturer: &'static str, pub bcd_usb: u16, pub bcd_device: u16, pub serial: heapless::String<24> }`
  - `impl UsbIdentity { pub fn new(bcd_device: u16, serial: heapless::String<24>) -> Self }`

- [ ] **Step 1: Write the failing tests (append to the `tests` module in `identity.rs`)**

```rust
    #[test]
    fn bcd_device_packs_semver_as_bcd() {
        assert_eq!(bcd_device_from_semver(1, 0), 0x0100);
        assert_eq!(bcd_device_from_semver(0, 1), 0x0001);
        assert_eq!(bcd_device_from_semver(2, 3), 0x0203);
        assert_eq!(bcd_device_from_semver(12, 34), 0x1234);
    }

    #[test]
    fn serial_from_uid_is_deterministic_uppercase_hex() {
        let uid = [0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0x00, 0x11, 0x22, 0x33];
        let s = serial_from_uid(&uid);
        assert_eq!(s.as_str(), "0123456789ABCDEF00112233");
        assert_eq!(s.len(), 24);
        assert_eq!(serial_from_uid(&uid), s); // deterministic
    }

    #[test]
    fn test_pid_is_flagged_as_prototype_that_blocks_release() {
        match production_readiness() {
            ProductionReadiness::Prototype { blocks_release } => {
                assert!(!blocks_release.is_empty(), "a prototype must name what unblocks release");
            }
            ProductionReadiness::Assigned => panic!("PID 0x0001 is the pid.codes Test PID; it must read as Prototype"),
        }
    }
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p dap-core identity::tests`
Expected: FAIL — `bcd_device_from_semver`, `serial_from_uid`, `production_readiness`, `ProductionReadiness` not found.

- [ ] **Step 3: Add the implementation (insert above the `tests` module in `identity.rs`)**

```rust
/// pid.codes vendor ID for OSHW projects under a recognized open-source license
/// (this repo is AGPL-3.0, which qualifies). See ADR 0019.
pub const VID: u16 = 0x1209;

/// pid.codes **Test PID** — reserved for private in-house testing. It is NOT
/// universally unique and MUST NOT ship on any redistributed/sold/manufactured
/// device. A production PID requires a pid.codes PR (ADR 0019). `usb_identity.rs`
/// fails the build if a shipping PID is left at this value.
pub const PID: u16 = 0x0001;

pub const PRODUCT: &str = "Soul Audio Listener";
pub const MANUFACTURER: &str = "Soul Audio";

/// USB 2.1 — enables the BOS descriptor WebUSB / Microsoft-OS-2.0 require.
pub const BCD_USB: u16 = 0x0210;

/// Pack a `major.minor` semver into a USB `bcdDevice` (BCD): `(1,0) -> 0x0100`.
/// Each component is one BCD byte (two decimal digits); values > 99 are clamped
/// by BCD packing and are not expected for a device release number.
pub const fn bcd_device_from_semver(major: u8, minor: u8) -> u16 {
    let bcd = |n: u8| ((n / 10) << 4) | (n % 10);
    ((bcd(major) as u16) << 8) | (bcd(minor) as u16)
}

/// This build's `bcdDevice`, from the crate's major.minor (cargo-provided env).
pub fn bcd_device_current() -> u16 {
    let major = env!("CARGO_PKG_VERSION_MAJOR").parse::<u8>().unwrap_or(0);
    let minor = env!("CARGO_PKG_VERSION_MINOR").parse::<u8>().unwrap_or(0);
    bcd_device_from_semver(major, minor)
}

/// Format the STM32 96-bit device UID (12 bytes) as 24 uppercase hex chars — a
/// stable, globally-unique serial. The board reads the UID (e.g.
/// `embassy_stm32::uid::uid()`) and passes the bytes; identity stays board-agnostic.
pub fn serial_from_uid(uid: &[u8; 12]) -> heapless::String<24> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut s = heapless::String::<24>::new();
    for &b in uid {
        // push_str of a 2-byte str; capacity is exactly 24, so these cannot fail.
        let buf = [HEX[(b >> 4) as usize], HEX[(b & 0x0F) as usize]];
        let _ = s.push_str(core::str::from_utf8(&buf).unwrap_or(""));
    }
    s
}

/// Whether the identity is shippable. `Prototype` names the thing that unblocks
/// release — mirroring `dap_hw_spec::licensing`'s "every declined item names what
/// stops it coming back". Enforced by `usb_identity.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductionReadiness {
    Prototype { blocks_release: &'static str },
    Assigned,
}

/// Today: the PID is the pid.codes Test PID, so identity is a prototype.
pub fn production_readiness() -> ProductionReadiness {
    if PID == 0x0001 {
        ProductionReadiness::Prototype {
            blocks_release: "PID 0x0001 is the pid.codes Test PID; obtain a production PID via a pid.codes PR before release (ADR 0019)",
        }
    } else {
        ProductionReadiness::Assigned
    }
}

/// The USB device-descriptor identity field values. `board-h7a3` maps this to
/// `embassy_usb::Config` in the hardware session (the one mechanical consumer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbIdentity {
    pub vid: u16,
    pub pid: u16,
    pub product: &'static str,
    pub manufacturer: &'static str,
    pub bcd_usb: u16,
    pub bcd_device: u16,
    pub serial: heapless::String<24>,
}

impl UsbIdentity {
    /// Build from the module constants plus a runtime `bcd_device` + `serial`.
    pub fn new(bcd_device: u16, serial: heapless::String<24>) -> Self {
        Self {
            vid: VID,
            pid: PID,
            product: PRODUCT,
            manufacturer: MANUFACTURER,
            bcd_usb: BCD_USB,
            bcd_device,
            serial,
        }
    }
}
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p dap-core identity::tests`
Expected: PASS (all of Task 1 + Task 2 tests).

- [ ] **Step 5: Commit**

```bash
cd dap && cargo fmt --all && cd ..
git add dap/core/src/identity.rs
git commit -m "feat(identity): USB identity constants, serial-from-UID, bcdDevice (#96)"
```

---

### Task 3: `device.json` generator + reserve budget (#97)

**Files:**
- Modify: `dap/core/src/identity.rs`

**Interfaces:**
- Consumes: `UsbIdentity` (Task 2), `FirmwareVersion` (Task 1).
- Produces:
  - `pub const DEVICE_JSON_PATH: &str = "DEVICE.JSON";`
  - `pub const DEVICE_FILE_SCHEMA: u32 = 1;`
  - `pub const DEVICE_FILE_RESERVE_BYTES: u32 = 4096;`
  - `pub fn device_json<const N: usize>(id: &UsbIdentity, ver: &FirmwareVersion, out: &mut heapless::String<N>) -> Result<(), IdentityError>`
  - `pub enum IdentityError { Capacity }`

- [ ] **Step 1: Write the failing test (append to the `tests` module)**

Keep the fixture pin-safe (no `P[A-K][digit]` / peripheral substrings):

```rust
    fn fixture() -> (UsbIdentity, FirmwareVersion) {
        let id = UsbIdentity::new(
            bcd_device_from_semver(0, 1),
            serial_from_uid(&[0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0x00, 0x11, 0x22, 0x33]),
        );
        let ver = FirmwareVersion {
            semver: "0.1.0",
            git_sha: Some("9f3a2c1"),
            git_dirty: false,
            git_describe: Some("v0.1.0-0-g9f3a2c1"),
            build_timestamp: Some("2026-12-17T00:00:00.000000000Z"),
        };
        (id, ver)
    }

    #[test]
    fn device_json_has_the_identity_and_version_fields() {
        let (id, ver) = fixture();
        let mut s = heapless::String::<512>::new();
        device_json(&id, &ver, &mut s).unwrap();
        let j = s.as_str();
        assert!(j.contains("\"schema\":1"));
        assert!(j.contains("\"product\":\"Soul Audio Listener\""));
        assert!(j.contains("\"firmware\":\"0.1.0\""));
        assert!(j.contains("\"git_sha\":\"9f3a2c1\""));
        assert!(j.contains("\"vid\":\"0x1209\""));
        assert!(j.contains("\"pid\":\"0x0001\""));
        assert!(j.contains("\"serial\":\"0123456789ABCDEF00112233\""));
        assert!(j.contains("\"bcd_device\":\"0x0001\""));
    }

    #[test]
    fn device_json_fits_the_reserve_with_margin() {
        let (id, ver) = fixture();
        let mut s = heapless::String::<512>::new();
        device_json(&id, &ver, &mut s).unwrap();
        assert!((s.len() as u32) < DEVICE_FILE_RESERVE_BYTES / 2,
            "device.json ({} B) should sit well inside the {} B reserve", s.len(), DEVICE_FILE_RESERVE_BYTES);
    }

    #[test]
    fn device_json_errors_rather_than_truncates_when_too_small() {
        let (id, ver) = fixture();
        let mut s = heapless::String::<16>::new();
        assert_eq!(device_json(&id, &ver, &mut s), Err(IdentityError::Capacity));
    }
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p dap-core identity::tests`
Expected: FAIL — `device_json`, `IdentityError`, consts not found.

- [ ] **Step 3: Add the implementation (insert above the `tests` module)**

```rust
/// 8.3-safe FAT root filename for the identity file (desktop-readable over MSC).
pub const DEVICE_JSON_PATH: &str = "DEVICE.JSON";
/// device.json schema version; bump on any field-shape change.
pub const DEVICE_FILE_SCHEMA: u32 = 1;
/// Guaranteed on-card budget for device identity files (device.json + headroom
/// for a future VERSION file). The generated JSON must fit well inside this.
pub const DEVICE_FILE_RESERVE_BYTES: u32 = 4096;

/// A generator failure. Only one case today: the output buffer is too small.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityError {
    Capacity,
}

/// Generate `device.json` into `out` (hand-rolled; no serde/alloc). Deterministic
/// field order so the bytes are golden-testable. Returns `Err(Capacity)` rather
/// than truncating if `out` is too small. `git_*`/`build_timestamp` emit `null`
/// when absent (valid JSON either way).
pub fn device_json<const N: usize>(
    id: &UsbIdentity,
    ver: &FirmwareVersion,
    out: &mut heapless::String<N>,
) -> Result<(), IdentityError> {
    use core::fmt::Write;
    // A local helper so every write funnels through the capacity check.
    fn opt(o: Option<&str>) -> OptStr<'_> { OptStr(o) }
    struct OptStr<'a>(Option<&'a str>);
    impl core::fmt::Display for OptStr<'_> {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            match self.0 {
                Some(s) => write!(f, "\"{s}\""),
                None => f.write_str("null"),
            }
        }
    }
    write!(
        out,
        "{{\"schema\":{schema},\
          \"product\":\"{product}\",\
          \"manufacturer\":\"{manufacturer}\",\
          \"firmware\":\"{semver}\",\
          \"git_sha\":{git_sha},\
          \"git_dirty\":{git_dirty},\
          \"git_describe\":{git_describe},\
          \"build_timestamp\":{build_timestamp},\
          \"vid\":\"0x{vid:04X}\",\
          \"pid\":\"0x{pid:04X}\",\
          \"bcd_usb\":\"0x{bcd_usb:04X}\",\
          \"bcd_device\":\"0x{bcd_device:04X}\",\
          \"serial\":\"{serial}\"}}",
        schema = DEVICE_FILE_SCHEMA,
        product = id.product,
        manufacturer = id.manufacturer,
        semver = ver.semver,
        git_sha = opt(ver.git_sha),
        git_dirty = ver.git_dirty,
        git_describe = opt(ver.git_describe),
        build_timestamp = opt(ver.build_timestamp),
        vid = id.vid,
        pid = id.pid,
        bcd_usb = id.bcd_usb,
        bcd_device = id.bcd_device,
        serial = id.serial.as_str(),
    )
    .map_err(|_| IdentityError::Capacity)
}
```

> **Note:** `heapless::String`'s `fmt::Write` returns `Err` on overflow, so a too-small buffer surfaces as `IdentityError::Capacity`. `product`/`manufacturer` are controlled constants with no JSON-special chars, so no escaping is needed; if a future field could contain `"`/`\`, add escaping then.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p dap-core identity`
Expected: PASS (all identity tests).

- [ ] **Step 5: Commit**

```bash
cd dap && cargo fmt --all && cd ..
git add dap/core/src/identity.rs
git commit -m "feat(identity): device.json generator + reserve budget (#97)"
```

---

### Task 4: declare the USB connector as a `dap-hw-spec` fact (connector-agnostic architecture)

**Files:**
- Create: `dap/hw-spec/src/usb.rs`
- Modify: `dap/hw-spec/src/lib.rs` (add `pub mod usb;`)

**Interfaces:**
- Produces: `pub enum UsbConnector { MicroB, TypeC }`, `pub const DEVBOARD_USB_CONNECTOR: UsbConnector = UsbConnector::MicroB;`, `pub const PRODUCTION_USB_CONNECTOR: UsbConnector = UsbConnector::TypeC;`

- [ ] **Step 1: Write the failing test (inline in `dap/hw-spec/src/usb.rs` as you create it)**

```rust
//! USB connector as a board fact — NOT identity.
//!
//! The USB *descriptor* (VID/PID/strings/version, in `dap_core::identity`) is
//! identical regardless of the physical connector. The connector is a board
//! fact: the NUCLEO dev board exposes **micro-B**, the production device will use
//! **USB-C**. Keeping it here (not in identity) is what makes the micro-B -> USB-C
//! swap a one-line config change, guarded by `usb_identity.rs`.

/// The physical USB connector a board exposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsbConnector {
    MicroB,
    TypeC,
}

/// The NUCLEO-H7A3ZI-Q dev board's USB connector.
pub const DEVBOARD_USB_CONNECTOR: UsbConnector = UsbConnector::MicroB;
/// The production device's intended USB connector.
pub const PRODUCTION_USB_CONNECTOR: UsbConnector = UsbConnector::TypeC;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn devboard_is_microb_production_is_typec() {
        assert_eq!(DEVBOARD_USB_CONNECTOR, UsbConnector::MicroB);
        assert_eq!(PRODUCTION_USB_CONNECTOR, UsbConnector::TypeC);
    }
}
```

- [ ] **Step 2: Add `pub mod usb;` to `dap/hw-spec/src/lib.rs`**

Place it alphabetically with the other `pub mod` lines (e.g. after `pub mod pinmap;`). Confirm the exact existing module list first:

Run: `grep -n "pub mod" dap/hw-spec/src/lib.rs`
Then add: `pub mod usb;`

- [ ] **Step 3: Run the test**

Run: `cargo test -p dap-hw-spec usb`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
cd dap && cargo fmt --all && cd ..
git add dap/hw-spec/src/usb.rs dap/hw-spec/src/lib.rs
git commit -m "feat(hw-spec): declare USB connector (micro-B dev, USB-C production)"
```

---

### Task 5: ADR 0019 — USB vendor/product identity (#98) + registration

**Files:**
- Create: `docs/adr/0019-usb-vendor-product-identity.md`
- Modify: `docs/adr/README.md` (index row)
- Modify: `dap/arch-tests/src/adr.rs` (const + `ALL`)
- Modify: `tools/adr-paths.sh` (sidecar line)

**Interfaces:**
- Produces: `dap_arch_tests::adr::USB_IDENTITY` (used by Task 6's gate for `.see()`).

- [ ] **Step 1: Create `docs/adr/0019-usb-vendor-product-identity.md`**

```markdown
# ADR 0019: USB vendor/product identity (pid.codes 0x1209, Test PID is prototype-only)

- Status: Accepted
- Date: 2026-12-17
- Enforced by: `usb_identity.rs` (`dap/arch-tests/tests/usb_identity.rs`)

## Context

Connected to a PC the device must enumerate as "Soul Audio Listener" with a
version, and the companion app matches on VID/PID. Shipping needs a real,
collision-safe USB VID/PID. pid.codes assigns PIDs under its VID `0x1209` to
open-source-hardware projects; this repo is AGPL-3.0, which qualifies. PID
`0x0001` is pid.codes's reserved Test PID — valid for in-house testing but it is
NOT universally unique and must not ship.

## Decision

- Use pid.codes **VID `0x1209`**.
- Use **PID `0x0001` for prototyping only** — it is the Test PID and MUST NOT
  ship. A production PID is obtained via a pid.codes PR; until then the identity's
  `ProductionReadiness` is `Prototype` and that blocks release.
- `bcdUSB = 0x0210` (USB 2.1, WebUSB/MS-OS-2.0 ready); `bcdDevice` = semver -> BCD;
  the serial number is the STM32 96-bit UID as hex (stable + globally unique).
- Do NOT ship ST's `0x0483`, a Microchip/FTDI VID, or the embassy
  `0xc0de:0xcafe` placeholder. A USB-IF VID (US$6,000 one-time) stays the
  documented alternative if a closed-source path is ever needed.

## Consequences

The identity values are pinned by `usb_identity.rs`, so a change is a deliberate,
test-breaking act. Shipping the Test PID is impossible without flipping
`production_readiness()` to `Assigned`, which the gate forces to coincide with a
real PID. The USB connector (micro-B dev, USB-C production) is a `dap-hw-spec`
fact, not identity — so a connector change touches no identity logic.
```

- [ ] **Step 2: Add the ADR const to `dap/arch-tests/src/adr.rs`**

After the `SLICE_HEALTH` const (before `pub const ALL`):

```rust
pub const USB_IDENTITY: Adr = Adr {
    id: "0019",
    slug: "usb-vendor-product-identity",
    title: "USB vendor/product identity (pid.codes 0x1209; Test PID is prototype-only)",
};
```

And append `&USB_IDENTITY,` as the last entry of `pub const ALL`.

- [ ] **Step 3: Add the sidecar line to `tools/adr-paths.sh`**

Append after the `ADR_SLICE_HEALTH=` line:

```sh
ADR_USB_IDENTITY="docs/adr/0019-usb-vendor-product-identity.md"
```

- [ ] **Step 4: Add the README index row to `docs/adr/README.md`**

After the ADR 0018 row:

```markdown
| [0019](0019-usb-vendor-product-identity.md) | USB vendor/product identity (pid.codes `0x1209`; Test PID is prototype-only) | `usb_identity.rs` |
```

- [ ] **Step 5: Run the ADR registry gate**

Run: `cargo test -p dap-arch-tests --test adr_registry`
Expected: PASS (`adr_constants_are_well_formed`, `every_adr_is_registered`).

- [ ] **Step 6: Commit**

```bash
git add docs/adr/0019-usb-vendor-product-identity.md docs/adr/README.md dap/arch-tests/src/adr.rs tools/adr-paths.sh
git commit -m "docs(adr): ADR 0019 USB vendor/product identity (#98)"
```

---

### Task 6: host golden + drift gates (`usb_identity.rs`) + arch-boundary RULES (#99 + §E)

**Files:**
- Create: `dap/arch-tests/tests/usb_identity.rs`
- Modify: `tools/check-arch-boundaries.sh` (add `identity` leaf rule)

**Interfaces:**
- Consumes: `dap_core::identity::*`, `dap_hw_spec::usb::*`, `dap_arch_tests::adr::USB_IDENTITY`.

- [ ] **Step 1: Create `dap/arch-tests/tests/usb_identity.rs`**

```rust
//! Golden + drift gates for the USB identity slice (ADR 0019). Host/std.
//!
//! Pins the identity values so a change is deliberate, forces the Test PID to
//! read as a release-blocking prototype, and keeps identity connector-agnostic.

use dap_arch_tests::adr::USB_IDENTITY;
use dap_core::identity;

#[test]
fn identity_constants_are_pinned() {
    assert_eq!(identity::VID, 0x1209, "VID changed. {}", USB_IDENTITY.see());
    assert_eq!(identity::PID, 0x0001, "PID changed. {}", USB_IDENTITY.see());
    assert_eq!(identity::PRODUCT, "Soul Audio Listener");
    assert_eq!(identity::MANUFACTURER, "Soul Audio");
    assert_eq!(identity::BCD_USB, 0x0210, "bcdUSB must stay USB 2.1 for WebUSB. {}", USB_IDENTITY.see());
}

#[test]
fn the_test_pid_cannot_silently_ship() {
    // The invariant: PID == Test PID  <=>  ProductionReadiness::Prototype.
    let is_test_pid = identity::PID == 0x0001;
    match identity::production_readiness() {
        identity::ProductionReadiness::Prototype { blocks_release } => {
            assert!(is_test_pid, "marked Prototype but PID is not the Test PID. {}", USB_IDENTITY.see());
            assert!(blocks_release.contains("pid.codes"), "a prototype must name the pid.codes PR that unblocks release");
        }
        identity::ProductionReadiness::Assigned => {
            assert!(!is_test_pid, "identity reads Assigned while still on the pid.codes Test PID 0x0001 — it cannot ship. {}", USB_IDENTITY.see());
        }
    }
}

#[test]
fn bcd_device_derivation_is_correct() {
    assert_eq!(identity::bcd_device_from_semver(1, 0), 0x0100);
    assert_eq!(identity::bcd_device_from_semver(0, 1), 0x0001);
    assert_eq!(identity::bcd_device_from_semver(2, 3), 0x0203);
}

#[test]
fn device_json_golden() {
    let id = identity::UsbIdentity::new(
        identity::bcd_device_from_semver(0, 1),
        identity::serial_from_uid(&[0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0x00, 0x11, 0x22, 0x33]),
    );
    let ver = identity::FirmwareVersion {
        semver: "0.1.0",
        git_sha: Some("9f3a2c1"),
        git_dirty: false,
        git_describe: Some("v0.1.0-0-g9f3a2c1"),
        build_timestamp: Some("2026-12-17T00:00:00.000000000Z"),
    };
    let mut s = heapless::String::<512>::new();
    identity::device_json(&id, &ver, &mut s).unwrap();
    let expected = "{\"schema\":1,\
        \"product\":\"Soul Audio Listener\",\
        \"manufacturer\":\"Soul Audio\",\
        \"firmware\":\"0.1.0\",\
        \"git_sha\":\"9f3a2c1\",\
        \"git_dirty\":false,\
        \"git_describe\":\"v0.1.0-0-g9f3a2c1\",\
        \"build_timestamp\":\"2026-12-17T00:00:00.000000000Z\",\
        \"vid\":\"0x1209\",\
        \"pid\":\"0x0001\",\
        \"bcd_usb\":\"0x0210\",\
        \"bcd_device\":\"0x0001\",\
        \"serial\":\"0123456789ABCDEF00112233\"}";
    assert_eq!(s.as_str(), expected, "device.json golden drifted. {}", USB_IDENTITY.see());
    // Must be valid JSON.
    let parsed: serde_json::Value = serde_json::from_str(s.as_str()).expect("device.json is valid JSON");
    assert_eq!(parsed["schema"], 1);
    assert_eq!(parsed["product"], "Soul Audio Listener");
}

#[test]
fn identity_stays_connector_agnostic() {
    // The identity source names no connector/board/embassy concept — the micro-B
    // -> USB-C swap must live in dap-hw-spec, never here.
    let src = std::fs::read_to_string(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../core/src/identity.rs"),
    ).expect("identity.rs readable");
    for forbidden in ["embassy", "UsbConnector", "MicroB", "TypeC", "micro-usb", "usb_otg", "PHY"] {
        assert!(!src.contains(forbidden),
            "dap_core::identity names `{forbidden}` — the USB connector is a dap-hw-spec fact, not identity. {}",
            USB_IDENTITY.see());
    }
    // And the connector IS declared in hw-spec (so the swap has a home).
    assert_eq!(dap_hw_spec::usb::DEVBOARD_USB_CONNECTOR, dap_hw_spec::usb::UsbConnector::MicroB);
    assert_eq!(dap_hw_spec::usb::PRODUCTION_USB_CONNECTOR, dap_hw_spec::usb::UsbConnector::TypeC);
}
```

> **Note:** `dap-arch-tests` is host/std and already depends on `dap-core` + `dap-hw-spec` (check `dap/arch-tests/Cargo.toml`; add `dap-hw-spec`, `heapless`, and `serde_json` as dev-deps/deps if missing — `serde_json` is host-only test tooling here, not on the device path, so it does not violate the no-serde-on-device constraint). If `serde_json` is undesirable even as a test dep, drop the `serde_json` parse lines and keep the exact-string golden.

- [ ] **Step 2: Add the `identity` leaf rule to `tools/check-arch-boundaries.sh`**

In the `RULES=(…)` array add:

```sh
  "identity:app|audio|power|display|screens|firmware|stub"
```

And in the trailing `case "$module"` allowed-echo add an arm:

```sh
        identity) echo "ports" ;;
```

- [ ] **Step 3: Run the gates**

Run: `cargo test -p dap-arch-tests --test usb_identity`
Expected: PASS.
Run: `cargo test -p dap-arch-tests --test firmware_layering`
Expected: PASS (identity imports nothing intra-crate, so it does not violate layering).
Run (repo root): `bash tools/check-arch-boundaries.sh`
Expected: `OK: identity` plus all existing modules; exit 0.

- [ ] **Step 4: Commit**

```bash
cd dap && cargo fmt --all && cd ..
git add dap/arch-tests/tests/usb_identity.rs dap/arch-tests/Cargo.toml tools/check-arch-boundaries.sh
git commit -m "test(identity): golden + drift gates for USB identity (#99)"
```

---

### Task 7: `board-h7a3` — write `device.json` on boot (#97, board side)

**Files:**
- Modify: `dap/board-h7a3/src/main.rs`
- Modify: `dap/board-h7a3/Cargo.toml` (ensure `heapless` + `embassy-stm32` `uid` reachable; both already present transitively — verify)

**Interfaces:**
- Consumes: `dap_core::identity::{UsbIdentity, FirmwareVersion, bcd_device_current, serial_from_uid, device_json, DEVICE_JSON_PATH}`, `embassy_stm32::uid::uid`, `embedded_sdmmc::Mode`.

- [ ] **Step 1: Add the write helper to `main.rs`** (place it near `mount_sd`)

```rust
/// Best-effort: write/refresh `device.json` at the FAT root so a desktop (or a
/// person with a file explorer) can read the device name + firmware version off
/// the card — the Rockbox `rockbox-info.txt` pattern. Non-fatal: any failure is
/// logged and the board boots on (identity-over-SD must never block playback).
/// The file is bounded by `identity::DEVICE_FILE_RESERVE_BYTES`; a full-card
/// write failure is caught here (a hard pre-write free-space gate needs a
/// storage-fat32 enhancement — deferred, see the design spec).
fn write_device_json(vm: &'static DevVolumeMgr) {
    use dap_core::identity;
    use embedded_sdmmc::Mode;

    let uid = embassy_stm32::uid::uid();
    let id = identity::UsbIdentity::new(identity::bcd_device_current(), identity::serial_from_uid(&uid));
    let ver = identity::FirmwareVersion::current();
    let mut json = heapless::String::<512>::new();
    if identity::device_json(&id, &ver, &mut json).is_err() {
        obs::warn!("identity: device.json exceeded buffer; not written");
        return;
    }

    let Ok(volume) = vm.open_raw_volume(VolumeIdx(0)) else {
        obs::warn!("identity: no FAT32 volume for device.json");
        return;
    };
    let Ok(root) = vm.open_root_dir(volume) else {
        obs::warn!("identity: could not open root dir for device.json");
        let _ = vm.close_volume(volume);
        return;
    };
    match vm.open_file_in_dir(root, identity::DEVICE_JSON_PATH, Mode::ReadWriteCreateOrTruncate) {
        Ok(file) => {
            if vm.write(file, json.as_bytes()).is_err() {
                obs::warn!("identity: device.json write failed (card full or read-only?)");
            } else {
                obs::info!("identity: wrote {=str} ({=usize} B)", identity::DEVICE_JSON_PATH, json.len());
            }
            let _ = vm.close_file(file);
        }
        Err(_) => obs::warn!("identity: could not create device.json at the FAT root"),
    }
    let _ = vm.close_dir(root);
    let _ = vm.close_volume(volume);
}
```

- [ ] **Step 2: Call it on boot** — in `main`, immediately after the `let Some(vm) = mount_sd(spi, cs) else { … };` block and **before** the `#[cfg(feature = "bench")]` / `list_and_pick_first` / `SdStorage::new` lines (so it runs before `SdStorage` holds volume 0 open):

```rust
    // Refresh the on-card identity file before storage takes volume 0 (embedded-sdmmc
    // won't open a volume twice). Best-effort; failures are logged, not fatal.
    write_device_json(vm);
```

- [ ] **Step 3: Verify the board Cargo has what the helper needs**

Run: `grep -nE "heapless|embassy-stm32" dap/board-h7a3/Cargo.toml`
Expected: `embassy-stm32` is present (gives `uid`). If `heapless` is not a direct dep, add it under `[dependencies]` as `heapless = { version = "0.9", default-features = false, optional = true }` and append `"dep:heapless"` to the `hardware` feature list. (`dap-core` is already an optional dep enabled by `hardware`.)

- [ ] **Step 4: Compile-check for the target (NO FLASH)**

Run: `cargo check -p board-h7a3 --features hardware --target thumbv7em-none-eabihf 2>&1 | tail -20`
Expected: `Finished` with no errors. **Do not flash** — on-device validation is #100.

- [ ] **Step 5: Clippy the board for the target**

Run: `cargo clippy -p board-h7a3 --features hardware --target thumbv7em-none-eabihf -- -D warnings 2>&1 | tail -20`
Expected: no warnings.

- [ ] **Step 6: Commit**

```bash
cd dap && cargo fmt --all && cd ..
git add dap/board-h7a3/src/main.rs dap/board-h7a3/Cargo.toml
git commit -m "feat(board-h7a3): write device.json to the SD root on boot (#97)"
```

---

### Task 8: full host verification sweep + issue bookkeeping

**Files:** none (verification + optional doc note).

- [ ] **Step 1: Full host test + gate sweep**

Run (from `dap/`):
```
cargo test -p dap-core
cargo test -p dap-hw-spec
cargo test -p dap-arch-tests
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
```
Then from repo root:
```
bash tools/check-arch-boundaries.sh
cargo deny check
```
Expected: all PASS. Capture any failure and fix in the owning task before proceeding.

- [ ] **Step 2: Run the project verify gate**

Run: `cargo xtask verify 2>&1 | tail -30`
Expected: PASS (or the same green set the pre-push gate expects). Address failures.

- [ ] **Step 3: Record the deferred follow-ups** in the design spec's "Deferred" section if anything changed during implementation (e.g. which supply-chain path was taken for vergen-gix). Keep #100 (enumeration) and the hard free-space gate as open follow-ups. Commit any doc change:

```bash
git add docs/superpowers/specs/2026-12-17-usb-device-identity-design.md
git commit -m "docs(usb): record implementation outcomes + deferred follow-ups"
```

---

## Self-Review

**1. Spec coverage:**
- #95 build-time version → Task 1 ✅
- #96 identity constants / serial / bcdDevice / UsbIdentity → Task 2 ✅
- #97 device.json generator + reserve → Task 3; board write-on-boot → Task 7 ✅
- #98 ADR 0019 + decision → Task 5 ✅
- #99 host golden + constant pinning → Task 6 (+ inline unit tests in Tasks 1–3) ✅
- §C connector-agnostic (hw-spec declaration) → Task 4; drift gate → Task 6 ✅
- §E drift guards (pin, test-PID gate, bcdDevice, serial, connector, boundary RULES) → Task 6 ✅
- #100 enumeration + hard free-space gate → explicitly Deferred (not tasked) ✅

**2. Placeholder scan:** No TBD/TODO. The one judgment call (`vergen-gix` 10.x method signatures) is flagged with an explicit verify-step + a complete no-dep fallback — not a placeholder.

**3. Type consistency:** `FirmwareVersion` fields (`semver`, `git_sha: Option`, `git_dirty: bool`, `git_describe: Option`, `build_timestamp: Option`) are identical in Tasks 1, 3, 6. `UsbIdentity::new(bcd_device, serial)` signature identical in Tasks 2, 3, 6, 7. `device_json<N>(&UsbIdentity, &FirmwareVersion, &mut heapless::String<N>) -> Result<(), IdentityError>` identical in Tasks 3, 6, 7. `IdentityError::Capacity`, `ProductionReadiness::{Prototype{blocks_release}, Assigned}`, `DEVICE_JSON_PATH`/`DEVICE_FILE_SCHEMA`/`DEVICE_FILE_RESERVE_BYTES` consistent throughout. ADR const `USB_IDENTITY` (slug `usb-vendor-product-identity`) consistent in Task 5 (adr.rs, sidecar, README, .md filename) and Task 6 (`.see()`).
