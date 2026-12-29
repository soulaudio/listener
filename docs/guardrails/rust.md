# Rust

Long-form practices: `docs/BEST_PRACTICES.md`, `docs/ABSTRACTIONS.md`.

## Toolchain (ADR 0023)

1. `rust-toolchain.toml` pins `1.100.1` with `rustfmt`, `clippy`, `llvm-tools` and the
   `thumbv7em-none-eabihf` target. rustup installs it on first use; it governs the root, `dap/`
   and `eink-ui/` workspaces.
2. Workflows install the same version: `dtolnay/rust-toolchain@1.100.1`.
3. Exceptions, both documented in place: `tools/mcu-stackprobe/rust-toolchain.toml` (1.100.0,
   part of a measured stack budget) and `check-stack.sh` (`cargo +nightly` for
   `-Z emit-stack-sizes`).
4. Bump the pin as one change: `rust-toolchain.toml`, the workflow pins, a full
   `cargo xtask verify`, and the CI budget jobs green.

## Code

1. `cargo fmt` is law. Clippy is clean with `-D warnings` (CI sets `RUSTFLAGS=-D warnings`).
2. `todo!()` and `unimplemented!()` are denied workspace lints.
3. Every crate opts into the workspace `[lints]` table.
4. Avoid `unwrap()`/`expect()`/`panic!` in firmware code: handle the error. Tests and `xtask` may
   use them.
5. Errors on the embedded path are plain enums; no `thiserror`/`anyhow` on the device.
6. Document public APIs with `///`. Use `#[must_use]` on results that matter.
7. Typestate and const generics over runtime checks where they fit; `heapless` over `alloc`.

## Dependencies

1. `cargo-deny` (`deny.toml`) and `cargo-audit` run in CI on `dap/` and `eink-ui/`.
2. Banned: `epd-waveshare` (wrong controller), `minimp3` (unsound) (ADR 0009).
3. No audio codec crates: decode comes from `soul-audio-core` (sibling, pinned).
4. `cargo-machete` checks for unused dependencies; remove a dependency rather than ignore it.
5. Pin new dependencies to a version; justify a new one in the PR.

## Logging

1. Firmware logs only through `dap_core::obs::{info,warn,error}!` (ADR 0017). `defmt` is named
   only in `dap-core/src/obs.rs`.
