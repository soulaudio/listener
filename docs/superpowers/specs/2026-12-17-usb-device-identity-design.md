# USB device identity + firmware versioning — the host-testable foundation slice (design)

**Status:** approved design, ready for an implementation plan.
**Date:** 2026-12-17.
**Implements:** epic soulaudio/listener#101 — sub-issues #95, #96, #97, #98, #99. (#100, on-board enumeration, is hardware-blocked and deferred.)

## Goal

Give the firmware a **logical identity** and a **build-time version**, both defined and regression-tested on the host, and surface them on the SD card as a `device.json` written on boot. Connected to a PC (later, in the hardware session) the device enumerates as **Soul Audio Listener** with a version; today, a human or a desktop app reading the mounted card sees the same identity via `device.json` (the proven Rockbox `rockbox-info.txt` pattern). This is the smallest, lowest-risk, mostly-host-testable foundation of the USB work.

## Why

The firmware has no version it can report and no identity it declares. The host, the companion app, and `device.json` all need **one source of truth**. The current NUCLEO-H7A3ZI-Q is SWD-dead and **no flashing happens this session**, so — exactly as the display slice did — the host is the oracle: we assert the bytes/values and defer silicon enumeration to a debuggable board (#100).

## Scope / non-goals (this session)

**In scope (implemented + host-tested):**
- #95 build-time firmware version (vergen-gix + `build.rs`) + accessor.
- #96 USB identity constants, serial-from-UID, bcdDevice-from-semver — the **logic**, in a host-testable `dap-core` module.
- #97 a pure `device.json` generator + a **best-effort board write-on-boot** with a reserved-budget contract.
- #98 recorded as **ADR 0019**, enforced by a drift test.
- #99 host golden tests for all of the above.

**Explicit non-goals this session:**
- **No `embassy-usb` enumeration wiring.** The USB descriptor identity is defined and golden-tested in `dap-core`, ready for the hardware session to build an `embassy_usb::Config` from it. (Board-side USB clock/OTG/interrupt bring-up + enumeration validation is #100 — hardware-blocked.)
- **No hard pre-write free-space gate.** `embedded-sdmmc` 0.10 keeps the FAT free-cluster count `pub(crate)` (not on the public `VolumeManager` surface), so a hard "refuse to write below reserve" gate would require a FAT walk on boot or a `storage-fat32` enhancement. Deferred as a follow-up that pairs with the Soul Audio Player import flow (see **Deferred** below). This session delivers the reserve as a host-tested **budget contract** + a best-effort write that handles disk-full gracefully.

## Global constraints (every task inherits these)

- `dap-core`: `#![cfg_attr(not(test), no_std)]`, `#![forbid(unsafe_code)]`, no `alloc`, no embassy, no nightly. Identity must build for both host and `thumbv7em-none-eabihf`.
- No `serde`/`serde-json` on the device path (needs alloc or heavy codegen) — `device.json` is hand-rolled into a `heapless::String`.
- Logging only via the `obs` facade (ADR 0017); keep the identity module log-free (it is pure).
- Identity is **logical only**: `dap-core::identity` must not reference the USB connector, PHY, or any board/embassy type (enforced — see §C/§E).
- Two workspaces: identity + arch-tests live in `dap/`. Run `cargo fmt --all` (in `dap/`) before commits; keep `tools/check-arch-boundaries.sh`, `cargo xtask verify`, and the arch gates green.
- New ADR must be registered (the `adr_registry` / `every_adr_is_registered` test) and its enforcing test must exist.

## Research basis (cited, 2026-12-17 pass)

- **pid.codes VID `0x1209`** is for OSHW projects under a recognized open-source license; a production PID requires a PR to the pid.codes repo. **PID `0x0001` is the reserved Test PID — MUST NOT ship on any redistributed/sold/manufactured device**, and code referencing it should warn it is not universally unique. (https://pid.codes/1209/ , https://pid.codes/1209/0001/ , https://hackaday.com/2015/04/03/usb-pids-for-all/) — the repo `LICENSE` is **AGPL-3.0**, which qualifies.
- **USB descriptor conventions:** `bcdUSB = 0x0210` (USB 2.1) is what WebUSB / Microsoft OS 2.0 descriptors require (BOS descriptor); `bcdDevice` is the developer-assigned device/firmware version in BCD and is a recognized way to carry a firmware version; the serial number should be **stable + globally unique** — deriving it from the MCU's 96-bit UID satisfies that. (beyondlogic.org/usbnutshell/usb5.shtml ; learn.microsoft.com Standard USB descriptors ; usb.spec.whatwg.org WebUSB)
- **Firmware versioning:** semver (`CARGO_PKG_VERSION`) + `git describe`/SHA provenance embedded at build time, git provenance as `+build` metadata, parsed/compared host-side; `vergen-gix` (pure-Rust) is the idiomatic Rust `build.rs` backend; `cargo::rerun-if-changed` on git HEAD keeps the SHA fresh. (embeddedartistry.com/blog/2016/12/21/giving-your-firmware-build-a-version/ ; firmwaremodules.com releasing-firmware-using-git ; issue #95)
- **Codebase facts:** `dap-core` is the no_std/no-unsafe/no-embassy host-testable crate; `board-h7a3` has no USB today and a working SD path (`storage-fat32` + `embedded-sdmmc` 0.10, `VolumeManager`); `dap/hw-spec` already carries board facts as typed data (`pinmap`, `licensing`); the repo encodes decisions as ADRs each enforced by a test; `embedded-sdmmc` 0.10 supports `open_file_in_dir(Mode::ReadWriteCreateOrTruncate)` + `write` + `close_file`, but free-cluster count is `pub(crate)`.

---

## A. `dap-core::identity` — the host-testable home

New module `dap/core/src/identity.rs` (+ `pub mod identity;` in `lib.rs`), cut into clear pure pieces. It depends on nothing intra-crate (like `ports`, an innermost leaf). `heapless` is already a dependency.

### A1 — build-time firmware version (#95)
- New `dap/core/build.rs` with `[build-dependencies] vergen-gix`. Emit `VERGEN_GIT_DESCRIBE`, `VERGEN_GIT_SHA` (short), `VERGEN_GIT_DIRTY`, `VERGEN_BUILD_TIMESTAMP`; `println!("cargo::rerun-if-changed=...")` on the git HEAD so the SHA can't go stale. Values read with `env!`/`option_env!` into `&'static str`.
- `FirmwareVersion` (a `Copy` struct of `&'static str` fields) + accessors:
  - `firmware_version() -> &'static str` = `CARGO_PKG_VERSION` + `+g<sha>` and `.dirty` suffix when dirty (e.g. `0.1.0+g9f3a2c1`, `0.1.0+g9f3a2c1.dirty`). Built as a `const`/`concat!`-style `&'static str` where possible; where git values are only available via `option_env!`, fall back to a stable form (semver alone) so a non-git build still yields a valid string.
  - `semver() -> &'static str` (`CARGO_PKG_VERSION`), `git_sha()`, `git_describe()`, `git_dirty() -> bool`, `build_timestamp()`.
- **Which crate's version is authoritative:** `dap-core`'s `CARGO_PKG_VERSION` (the identity/version source of truth). The `board-h7a3` binary version is not used for identity.
- **Worktree note:** vergen-gix (gix backend) resolves the real gitdir from a worktree's `.git` file; the `rerun-if-changed` path must target the resolved HEAD. If gix cannot read provenance (e.g. shallow/no-git CI), `option_env!` fallbacks keep the build and the semver path working.

### A2 — identity constants + serial + bcdDevice (#96)
In `identity`:
- `pub const VID: u16 = 0x1209;` `pub const PID: u16 = 0x0001;` — each documented as the **pid.codes Test PID / do-not-ship**, with the production path (a pid.codes PR) named in the doc comment and enforced by §E.
- `pub const PRODUCT: &str = "Soul Audio Listener";` `pub const MANUFACTURER: &str = "Soul Audio";`
- `pub const BCD_USB: u16 = 0x0210;` (USB 2.1 — WebUSB/MS-OS-2.0 ready).
- `bcd_device_from_semver(major: u8, minor: u8) -> u16` → packed BCD (e.g. `(1,0) -> 0x0100`, `(0,1) -> 0x0001`). Pure; documented mapping; const-evaluable.
- `serial_from_uid(uid: &[u8; 12]) -> heapless::String<24>` → uppercase hex of the STM32 96-bit UID (`0x1FF1_E800` region; the board reads it and passes the bytes — identity stays board-agnostic). Deterministic, so the serial is stable per unit.
- `UsbIdentity` struct bundling the descriptor field values (`vid`, `pid`, `product`, `manufacturer`, `bcd_usb`, `bcd_device`, `serial`) with a constructor `UsbIdentity::new(bcd_device, serial)` (or from a `FirmwareVersion` + UID). `board-h7a3` maps this to `embassy_usb::Config` in the hardware session — the one mechanical, connector-agnostic consumer.
- A `ProductionReadiness` marker (mirroring `hw-spec::licensing`'s typed posture): the identity carries whether its PID is `Prototype { blocks_release_reason }` or `Assigned`, so "not shippable yet" is representable data, enforced by §E rather than a loose comment.

### A3 — `device.json` generator + reserve (#97)
In `identity` (submodule `identity::device_file` is fine):
- `pub const DEVICE_JSON_PATH: &str = "DEVICE.JSN";` (JSON content; 8.3-legal name — `.json` is a 4-char extension `embedded-sdmmc` 0.10 cannot write, see board note), `pub const DEVICE_FILE_SCHEMA: u32 = 1;`
- `pub const DEVICE_FILE_RESERVE_BYTES: u32 = 4096;` — the guaranteed on-card budget for device identity files (device.json + headroom for a future `VERSION`/growth). One FAT cluster is typically ≥ this; the file itself is a few hundred bytes.
- `device_json(id: &UsbIdentity, ver: &FirmwareVersion, out: &mut heapless::String<N>) -> Result<(), IdentityError>` — hand-rolled JSON (no serde): product name, firmware semver + git describe + git sha + dirty + build timestamp, serial, `schema_version`. Deterministic field order (golden-testable). `N` sized to the reserve with margin (e.g. `heapless::String<512>`); returns `Err` on capacity overflow rather than truncating.
- The generator is pure and storage-agnostic — the board owns the actual write.

## B. Board integration — `board-h7a3` device.json write-on-boot (#97, board side)

Compile-checked for `thumbv7em-none-eabihf --features hardware`; **not flash-validated this session** (that is #100-adjacent hardware work).

- After `mount_sd` succeeds and **before** `SdStorage::new` takes volume 0 (embedded-sdmmc won't open a volume twice — same ordering constraint the `bench` feature already respects), open the root dir and write `device.json` with `Mode::ReadWriteCreateOrTruncate`, `write`, `close_file`.
- Build the `UsbIdentity` from `identity` constants + `bcd_device_from_semver` + `serial_from_uid(<96-bit UID read from the H7A3>)`, and the `FirmwareVersion` from the accessors; generate into a stack `heapless::String` and write the bytes.
- **Best-effort + non-fatal:** any error (open/write/disk-full/close) is logged via `obs::warn!`/`error!` with the specific cause and the board continues to boot — identity-over-SD must never brick playback. This is the honest "space check" available under the `pub(crate)` free-cluster limitation: the file is bounded by the reserve, and a full-card failure is caught and reported, not fatal.
- `FixedTime` already exists for FAT write timestamps (currently only read paths use it); the write path reuses it.
- Keep the write small and self-contained in a helper (`write_device_json(vm) -> Result<(), ...>`), logged by the boot doctor summary line.

## C. Connector-agnostic architecture + hw-spec connector declaration

The USB **connector** (micro-USB on the NUCLEO, USB-C in production) is physically independent of the USB **descriptor** — the device descriptor is identical either way. The architecture makes that explicit and swappable:
- Identity logic lives only in `dap-core::identity` (no connector/PHY/board types) → a connector change never touches it.
- Declare the USB connector + USB peripheral as **typed `dap-hw-spec` data** (e.g. `hw_spec::usb::{Connector::MicroB, Connector::TypeC}` + the device-board's current choice), so "NUCLEO = micro-B today, production = Type-C later" is a named, single-source fact — the same pattern `dap-hw-spec::devboard` uses for SD pins (ADR 0007). The board reads the connector from hw-spec; swapping it is a one-line profile change, not a logic edit.
- This keeps the swap a **config change, not a logic change** (ADR 0001 hexagonal), and §E adds the drift guard.

## D. ADR 0019 — USB vendor/product identity (#98)

`docs/adr/0019-usb-vendor-product-identity.md` (Accepted, 2026-12-17), enforced by the §E drift test and registered in `dap/arch-tests/src/adr.rs` + the ADR index README. Decision:
- **pid.codes VID `0x1209`** (AGPL-3.0 qualifies; free, collision-safe).
- **Prototype PID `0x0001` is the pid.codes Test PID and MUST NOT ship**; the production PID is obtained via a pid.codes PR — tracked as the open follow-up from #98.
- Rejected: shipping ST's `0x0483`, a Microchip/FTDI VID, or the embassy `0xc0de:0xcafe` placeholder; USB-IF VID ($6,000) kept as a documented alternative if the project ever needs a closed-source path.
- `bcdUSB = 0x0210`, `bcdDevice` = semver→BCD, serial from the 96-bit UID — all recorded as the identity contract.

## E. Drift / architecture guards (the "check drift" ask + #99 constants)

New `dap/arch-tests/tests/usb_identity.rs` (and a boundary-gate entry), each failure naming ADR 0019:
1. **Identity constants pinned:** assert `VID == 0x1209`, `PID == 0x0001`, `PRODUCT`/`MANUFACTURER` strings, `BCD_USB == 0x0210` — so any change is a deliberate, test-breaking act.
2. **Test-PID-must-not-ship gate:** assert the identity's `ProductionReadiness` is `Prototype` *iff* `PID == 0x0001`, and that a `Prototype` posture names the thing that unblocks release (the pid.codes PR) — mirroring `licensing_posture`'s "every declined item names what stops it coming back". When someone sets a production PID, this is the test that forces the posture flip.
3. **bcdDevice derivation:** golden-assert `bcd_device_from_semver` for representative inputs (BCD packing correctness).
4. **Serial formatting:** assert `serial_from_uid` is deterministic, correct hex, and bounded (`<= 24`).
5. **Connector-agnostic drift:** assert `dap-core::identity` imports no connector/board/embassy symbol (static-grep gate, alongside `check-arch-boundaries.sh`), and that the USB connector is declared in `dap-hw-spec` (so the micro-B→Type-C swap stays a hw-spec fact). Add `identity` to the boundary-gate RULES as a leaf (allowed: nothing intra-crate).

## F. Host golden tests (#99)

In `dap-core` (`#[cfg(test)]`) and `dap-arch-tests`:
- **Version shape:** `firmware_version()` matches `MAJOR.MINOR.PATCH` optionally followed by `+g<hex>`/`.dirty`; `semver()` equals `CARGO_PKG_VERSION`.
- **device.json golden:** exact bytes for a fixed `(UsbIdentity, FirmwareVersion)` fixture (git-provenance fields fed as fixture values so the golden is stable, not build-dependent), schema field present and `== DEVICE_FILE_SCHEMA`, round-trip of the stable fields, and `generated length <= DEVICE_FILE_RESERVE_BYTES` with margin.
- **Capacity:** `device_json` returns `Err` (not truncation) when the output buffer is too small.
- Constants/derivation/serial tests per §E (co-located or in `usb_identity.rs`).

## G. Verification (no flash)

From `dap/`:
- `cargo test -p dap-core`
- `cargo test -p dap-arch-tests`
- `bash ../tools/check-arch-boundaries.sh`
- `cargo fmt --all --check`
- `cargo clippy --all-targets -- -D warnings` (host) and `cargo clippy -p board-h7a3 --features hardware --target thumbv7em-none-eabihf -- -D warnings`
- `cargo check -p board-h7a3 --features hardware --target thumbv7em-none-eabihf` (board write path compiles for target; **not flashed**)
- `cargo xtask verify` and `cargo deny check` (gate the new `vergen-gix` build-dep + supply-chain)

## H. Risks & fallbacks

- **`vergen-gix` supply-chain (`cargo-deny` / `cargo-vet`):** `gix` is a large build-dep tree. It must pass `deny.toml` (advisories/bans) and get `cargo-vet` audit entries (`supply-chain/audits.toml`) — build-deps are host-only but still resolved by cargo-deny. **Fallback:** a minimal hand-rolled `build.rs` that reads `.git/HEAD` + the packed ref itself (no new runtime/build dep) to emit the SHA, dropping only the `git describe` niceties. Try vergen-gix first; report exactly what the gates require before committing to it.
- **device.json path 8.3 vs long name:** `embedded-sdmmc` 0.10 writes **only 8.3** short names (LFN is read-only). `DEVICE.JSON` is NOT 8.3-legal — `.JSON` is a 4-char extension, rejected with `NameTooLong`, so the board write would silently fail (caught by the hardening pass, see outcomes). The file is written as **`DEVICE.JSN`** (JSON content, 8.3-legal); a real `device.json` long name awaits LFN-write support in `storage-fat32`.
- **UID read on H7A3:** reading the 96-bit UID on the board is a small `unsafe`-free peripheral/const-address read in `board-h7a3` (or via embassy-stm32's `uid()` if exposed); it stays board-side, identity takes the bytes.

## Deferred (follow-ups, not this session)

- **#100 USB enumeration: IMPLEMENTED + RTT-validated 2026-12-17** (see the "USB enumeration landed" section below). Remaining: on-PC confirmation over CN13 (WinUSB bind on Windows / `lsusb -v` on Linux / System Information on macOS / Chrome WebUSB on VID 0x1209).
- **Hard free-space gate + reservation enforcement:** surface FAT free-cluster count through `storage-fat32` (or walk the FAT) so the board can refuse to write / actively reserve `DEVICE_FILE_RESERVE_BYTES` below full; pair it with the Soul Audio Player import flow honoring the same reserve.
- **Production PID:** open the pid.codes PR; flip `ProductionReadiness` to `Assigned` (the §E gate forces the update).

## Implementation outcomes (2026-12-17)

Implemented on `worktree-feat+usb-device-identity`, all tasks landed:

- **#95 build-time version:** `vergen-gix` (the #95-preferred pure-Rust backend) was **not usable** — vergen-gix 10.x requires rustc 1.96 while this toolchain is pinned at 1.93.1 (workspace MSRV 1.75). Adopted the planned **dependency-free git-CLI `build.rs`** instead (shells to `git`, emits the same `VERGEN_*` env vars, resolves `--git-path` so it works in a linked worktree, degrades to `None` off-git). **Net dependency delta: zero** — no new crates entered the graph.
- **#96/#97/#98/#99:** landed as designed (`dap-core::identity`, `device.json` generator + reserve, ADR 0019, `usb_identity.rs` golden + drift gates). The connector-agnostic gate strips comments before scanning (doc comments may still *mention* `embassy_usb::Config`; only code is checked — the `firmware_layering` idiom).
- **#97 board write:** `board-h7a3` writes `device.json` on boot; **compiles, clippy-clean, and LINKS for `thumbv7em-none-eabihf`** (verified). Not flashed (on-device validation is #100).

### Verification run (host, no flash)

Green: full `dap` workspace test suite (all crates, incl. 9 identity unit tests + 5 `usb_identity` gates + hw-spec `usb`); `cargo fmt --all --check`; host `cargo clippy --all-targets -D warnings`; board `cargo clippy` for the target; `tools/check-arch-boundaries.sh` (`OK: identity`); ADR registry gate; `dap/` `cargo deny` (advisories/bans/licenses/sources ok).

### Known environment limitations (not code defects)

- **Nested-worktree cargo-config merge:** this worktree lives at `listener/.claude/worktrees/…`, *inside* the main checkout, so cargo's config discovery walks up and merges the main checkout's root `.cargo/config.toml` with the worktree's own — both set `rustflags = [-Tlink.x, -Tdefmt.x]`, which cargo *joins*, so `-Tlink.x` appears twice and a `cargo build` for the target fails `region 'FLASH' already defined`. This blocks `cargo xtask verify`'s two `thumbv7em` cross-**build** steps (board + the untouched `eink-ui`). Proven not to be a code issue: the board links cleanly from the board dir with `RUSTFLAGS="-C link-arg=-Tlink.x -C link-arg=-Tdefmt.x"` (env rustflags replace, not join). A flat CI checkout (one root config) is unaffected. A directory-junction fix also papers over the sibling `soul-audio-core` path dep for the same nesting reason.
- **Pre-existing root advisory:** `cargo deny` on the *root* workspace flags an `anyhow` RUSTSEC advisory in `xtask` (anyhow 1.0.101 → ≥1.0.103). This branch touches no `xtask`/root-lock/`anyhow` files; it is pre-existing and out of scope here.

## Hardening pass (2026-12-17)

A follow-up robustness/anti-pattern/drift pass (self-review + an independent adversarial reviewer). Changes:

- **Real bug caught by a new gate — the board would never have written the file.** `DEVICE.JSON` is not 8.3-legal (`.JSON` = 4 chars), and `embedded-sdmmc` 0.10 writes only 8.3, so `open_file_in_dir` would return `NameTooLong`. Renamed to **`DEVICE.JSN`** (writable); a real `device.json` awaits LFN-write support.
- **`bcd_device_from_semver` saturates** components > 99 to `0x99` (was silent `0xA0`-style garbage).
- **`device.json` string fields are JSON-escaped** (`"`, `\`, control chars) — semi-external values like `git describe` can no longer emit invalid JSON.
- **Durability:** the board logs `wrote` only after `write` **and** `close_file` succeed (embedded-sdmmc commits the dir entry on close); a failed flush now logs "not committed", not success.
- **Single source of truth for size:** one `DEVICE_JSON_BUF` (1 KiB) used by the board and tests, const-asserted ≤ the on-card reserve; the old "fits" test asserted an unreachable 2 KiB bound against a 512 B buffer.
- **`serial_from_uid`** builds via a fixed array with a `UID_BYTES`↔`SERIAL_LEN` coupling const-assert (no silent-truncation path); `TEST_PID` const removes the `0x0001` magic-number duplication.
- **`build.rs`** uses `git status --porcelain --untracked-files=no` so `git_dirty` matches `git describe --dirty` (an untracked file no longer gives contradictory provenance).
- **Gate de-drifted:** `cargo xtask verify` now **reads** the thumbv7em rustflags from `.cargo/config.toml` at runtime (instead of a hand-copied const), so a flag added to config is honored, not dropped.
- **New drift/robustness gates** in `usb_identity.rs`: bcd saturation, no-git valid-JSON (`null` path), special-char escaping round-trip, identity strings ASCII/JSON-safe/length-bounded, 8.3 path + schema pin, full-width-hex serial. Full `cargo xtask verify` green (incl. the `thumbv7em` cross-link).

## USB enumeration landed (#100) — 2026-12-17

The embassy-usb wiring the original scope deferred was implemented + hardware-validated once flashing was authorized:

- **Peripheral/clock:** OTG-FS on **CN13 / PA11(DM)/PA12(DP)** — the H7A3's single OTG instance is named `USB_OTG_HS` in the PAC but runs the internal FS PHY here, so `Driver::new_fs`. 48 MHz from **HSI48** (`config.rcc.hsi48` + `mux.usbsel = HSI48`; no HSE on the board), `vbus_detection = false`. Independent of the SPI3/PER clock.
- **Descriptor from identity:** `embassy_usb::Config` built from `dap_core::identity` — VID 0x1209 / PID 0x0001 / product / manufacturer / serial from the 96-bit UID / `device_release = bcd_device_current()`; `bcd_usb` = USB 2.1 (0x0210).
- **Cross-platform classes:** a vendor-class (0xFF) interface with **MS-OS-2.0 `WINUSB` CompatibleId** (Windows auto-binds WinUSB, no .inf) + a **WebUSB BOS platform capability** (Chrome WebUSB on Linux/macOS/Windows; vendor interface is directly libusb-accessible on Linux/macOS). `embassy-usb` pinned to `0.6` (newest on the `embassy-usb-driver ^0.2` line `embassy-stm32` 0.6 provides; 0.7 needs driver 0.3).
- **Spawned before storage**, so enumeration is independent of the (flaky, hand-wired) SD bus.
- **Hardware-validated (RTT):** `usb: device up — Soul Audio Listener VID=1209 PID=0001 serial=<UID>`, boot doctor green, no HardFault (HSI48 + OTG init OK). On-PC confirmation over CN13 (WinUSB bind / `lsusb -v` / macOS System Information / Chrome WebUSB) is the user's check.
- **Connector-agnostic held:** identity named no connector; CN13 (micro-AB on the dev board) → USB-C in production stays a `dap_hw_spec::usb` fact.
