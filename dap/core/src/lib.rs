//! Board-agnostic DAP logic and ports.
//!
//! `no_std`, no `unsafe`, no embassy: this crate must build for both the
//! host and embedded targets (e.g. `thumbv7em-none-eabihf`) without pulling
//! in any async runtime or hardware-specific dependency. Board crates
//! (e.g. `board-h7a3`) and host simulation adapters (`dap-sim`) implement
//! the ports defined here.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
#![deny(unconditional_recursion)]

pub mod app;
pub mod audio;
pub mod diagnostics;
pub mod display;
pub mod doctor;
pub mod firmware;
pub mod i18n;
pub mod identity;
pub mod input;
pub mod library;
pub mod lifecycle;
pub mod nav;
pub mod obs;
pub mod ports;
pub mod power;
pub mod screens;
pub mod sd_library;
#[cfg(feature = "stub")]
pub mod stub;
