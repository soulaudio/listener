//! Screens: discrete, self-contained render functions over
//! [`crate::display::Display`] — the board-agnostic half of the DAP's UI.
//!
//! [`crate::app::App::render`] drives these from the [`crate::nav::Nav`] state:
//! [`menu`] (the sidebar), [`now_playing`], and (later) the per-axis browse lists.

pub mod menu;
pub mod now_playing;
