//! Screens: discrete, self-contained render functions over
//! [`crate::display::Display`] — the board-agnostic half of the DAP's UI.
//!
//! [`crate::app::App::render`] drives these from the [`crate::nav::Nav`] state:
//! [`menu`] (the sidebar), [`now_playing`], and (later) the per-axis browse lists.

pub mod browse;
pub mod grid;
pub mod header;
pub mod health;
pub mod home;
pub mod loading;
pub mod menu;
pub mod now_playing;
pub mod settings;

/// The Soul Audio mark as a baked `Gray4` bitmap — `@generated` by
/// `cargo xtask gen-logo`, consumed by [`loading`].
mod soul_mark;
