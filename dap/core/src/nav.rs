//! Screen navigation + back-history state machine for the DAP UI.
//!
//! Ported — to match the Soul Audio Player desktop app (`soul-player-ng`) e2e — from
//! its hand-rolled nav stack (`app/src/main.rs`: `Route`, `NavEntry`, `navigate_to`,
//! `go_back`, `navigate_top_level`). There is no router; navigation is a `Screen` plus
//! a LIFO back-stack of [`NavEntry`] snapshots. The three operations are:
//!
//! - [`Nav::drill_in`] (desktop `navigate_to`): push the current screen (with its
//!   cursor) onto the stack, enter the target, land at the top.
//! - [`Nav::back`] (desktop `go_back`): pop and restore the previous screen, its open
//!   entity, and its cursor; an empty stack falls back to the browse parent (never a
//!   dead end).
//! - [`Nav::tab`] (desktop `navigate_top_level`): a sidebar tap is a *fresh start* —
//!   clear the whole back-stack, then enter the screen.
//!
//! The desktop preserves a pixel scroll offset per route and restores it on back; the
//! DAP's list UI is selection-driven, so the analog is the **cursor** (the selected
//! row index), snapshotted and restored the same way.
//!
//! Pure, `no_std`, no alloc (a fixed-cap [`heapless::Vec`] back-stack), fully unit-
//! tested on the host — the behavior core, independent of rendering or input source.

use heapless::Vec;

/// Back-stack depth. The desktop caps at 64; 16 drill-downs is ample on the DAP, and
/// bounded so the whole `Nav` is a fixed-size value (no heap).
const HISTORY_CAP: usize = 16;

/// A screen the DAP can show. Mirrors `soul-player-ng`'s `Route` (minus desktop-only
/// Lyrics); the sidebar tabs are the six browse roots, the rest are drill-in details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// Landing screen (recents / quick resume).
    Home,
    /// Albums list (sidebar tab).
    Albums,
    /// One album's track list (drilled in from [`Screen::Albums`]).
    Album,
    /// Artists list (sidebar tab).
    Artists,
    /// One artist's detail (drilled in from [`Screen::Artists`]).
    Artist,
    /// Playlists list (sidebar tab).
    Playlists,
    /// One playlist's track list (drilled in from [`Screen::Playlists`]).
    Playlist,
    /// Genres list (sidebar tab).
    Genres,
    /// One genre's track list (drilled in from [`Screen::Genres`]).
    Genre,
    /// All-tracks list (sidebar tab — the desktop's `Route::Library`).
    Tracks,
    /// Full-page now-playing (reached from the now-playing strip).
    NowPlaying,
    /// Settings (footer gear).
    Settings,
}

impl Screen {
    /// The six sidebar tabs, in the desktop's `NAV_DEFS` order
    /// (`app/src/views/sidebar.rs`): Home, Albums, Artists, Playlists, Genres, Tracks.
    pub const TABS: [Screen; 6] = [
        Screen::Home,
        Screen::Albums,
        Screen::Artists,
        Screen::Playlists,
        Screen::Genres,
        Screen::Tracks,
    ];

    /// The [`Msg`](crate::i18n::Msg) for this screen's sidebar/header label — a pure
    /// `Screen -> Msg` mapping, so `nav` stays free of display strings (they live in
    /// `i18n`). Detail sub-routes share their parent tab's label.
    #[must_use]
    pub fn label_msg(self) -> crate::i18n::Msg {
        use crate::i18n::Msg;
        match self {
            Screen::Home => Msg::Home,
            Screen::Albums | Screen::Album => Msg::Albums,
            Screen::Artists | Screen::Artist => Msg::Artists,
            Screen::Playlists | Screen::Playlist => Msg::Playlists,
            Screen::Genres | Screen::Genre => Msg::Genres,
            Screen::Tracks => Msg::Tracks,
            Screen::NowPlaying => Msg::NowPlaying,
            Screen::Settings => Msg::Settings,
        }
    }

    /// Short, localized label for the sidebar / headers — the display string for
    /// [`label_msg`](Self::label_msg) in the current language (via [`crate::i18n::t`]).
    #[must_use]
    pub fn label(self) -> &'static str {
        crate::i18n::t(self.label_msg())
    }

    /// Which sidebar tab this screen lights up — a detail sub-route lights its parent
    /// tab (desktop `nav_active`, `sidebar.rs:94`). Browse roots map to themselves.
    #[must_use]
    pub fn active_tab(self) -> Screen {
        match self {
            Screen::Album => Screen::Albums,
            Screen::Artist => Screen::Artists,
            Screen::Playlist => Screen::Playlists,
            Screen::Genre => Screen::Genres,
            other => other,
        }
    }

    /// The browse parent to fall back to when `back` is pressed with an empty stack
    /// (desktop `go_back`'s `else` arm). Never a dead end: details fall to their list,
    /// everything else to Home.
    #[must_use]
    fn parent(self) -> Screen {
        match self {
            Screen::Album | Screen::Albums => Screen::Albums,
            Screen::Artist | Screen::Artists => Screen::Artists,
            Screen::Genre | Screen::Genres => Screen::Genres,
            Screen::Playlist | Screen::Playlists => Screen::Playlists,
            _ => Screen::Home,
        }
    }
}

/// A snapshot of one navigation step for the back-stack. `context` is the open entity's
/// catalog key (which album/artist/genre/playlist — `None` for list/root screens);
/// `cursor` is the selected row to restore on back (the desktop's `scroll_y` analog).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavEntry {
    /// The screen that was showing.
    pub screen: Screen,
    /// The open entity's catalog key, interpreted per `screen` (`None` for roots).
    pub context: Option<u32>,
    /// The selected row index on that screen, restored on back.
    pub cursor: usize,
}

/// The navigation state: the current screen + open entity + cursor, and the back-stack.
#[derive(Debug, Clone)]
pub struct Nav {
    screen: Screen,
    context: Option<u32>,
    cursor: usize,
    history: Vec<NavEntry, HISTORY_CAP>,
}

impl Default for Nav {
    fn default() -> Self {
        Self::new()
    }
}

impl Nav {
    /// A fresh navigator at [`Screen::Home`] with an empty back-stack.
    #[must_use]
    pub fn new() -> Self {
        Self {
            screen: Screen::Home,
            context: None,
            cursor: 0,
            history: Vec::new(),
        }
    }

    /// The current screen.
    #[must_use]
    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// The open entity key for the current screen (`None` for roots).
    #[must_use]
    pub fn context(&self) -> Option<u32> {
        self.context
    }

    /// The current cursor (selected row index).
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Whether `back` would pop a real history entry (vs the parent fallback) — e.g. to
    /// decide if a back affordance is shown.
    #[must_use]
    pub fn can_pop(&self) -> bool {
        !self.history.is_empty()
    }

    /// Move the cursor within `[0, len)` (a rotary detent / list scroll). A `len` of 0
    /// pins the cursor at 0. Saturating — never wraps, never panics.
    pub fn move_cursor(&mut self, delta: isize, len: usize) {
        if len == 0 {
            self.cursor = 0;
            return;
        }
        let max = len - 1;
        let next = self.cursor as isize + delta;
        self.cursor = next.clamp(0, max as isize) as usize;
    }

    /// Set the cursor directly, clamped to `[0, len)`.
    pub fn set_cursor(&mut self, cursor: usize, len: usize) {
        self.cursor = if len == 0 { 0 } else { cursor.min(len - 1) };
    }

    /// Drill into `screen` (desktop `navigate_to`): snapshot the current screen + cursor
    /// onto the back-stack, enter the target with `context`, and land at the top
    /// (`cursor = 0`). Navigating to the exact same `(screen, context)` is a no-op push
    /// (desktop dedups so re-entry doesn't stack duplicates), but still resets the
    /// cursor to the top like the desktop does.
    pub fn drill_in(&mut self, screen: Screen, context: Option<u32>) {
        if self.screen != screen || self.context != context {
            self.push_current();
        }
        self.screen = screen;
        self.context = context;
        self.cursor = 0;
    }

    /// Go back (desktop `go_back`): pop and restore the previous screen, open entity, and
    /// cursor. With an empty stack, fall back to the current screen's browse parent
    /// (never a dead end). Returns `true` if a real history entry was popped.
    pub fn back(&mut self) -> bool {
        if let Some(prev) = self.history.pop() {
            self.screen = prev.screen;
            self.context = prev.context;
            self.cursor = prev.cursor;
            true
        } else {
            self.screen = self.screen.parent();
            self.context = None;
            self.cursor = 0;
            false
        }
    }

    /// Enter a top-level screen via its sidebar tab (desktop `navigate_top_level`): a
    /// *fresh start* — clear the whole back-stack, then enter the screen at the top.
    pub fn tab(&mut self, screen: Screen) {
        self.history.clear();
        self.screen = screen;
        self.context = None;
        self.cursor = 0;
    }

    /// Push the current screen onto the back-stack, draining the oldest entry if the
    /// fixed-cap stack is full (the desktop drains past its cap of 64 too).
    fn push_current(&mut self) {
        let entry = NavEntry {
            screen: self.screen,
            context: self.context,
            cursor: self.cursor,
        };
        if self.history.is_full() {
            self.history.remove(0);
        }
        // Infallible: capacity was just ensured above.
        let _ = self.history.push(entry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_at_home_empty_stack() {
        let nav = Nav::new();
        assert_eq!(nav.screen(), Screen::Home);
        assert!(!nav.can_pop());
        assert_eq!(nav.cursor(), 0);
    }

    #[test]
    fn tab_order_matches_soul_player_nav_defs() {
        assert_eq!(
            Screen::TABS,
            [
                Screen::Home,
                Screen::Albums,
                Screen::Artists,
                Screen::Playlists,
                Screen::Genres,
                Screen::Tracks
            ]
        );
    }

    #[test]
    fn drill_in_pushes_current_and_lands_at_top() {
        let mut nav = Nav::new();
        nav.tab(Screen::Albums);
        nav.move_cursor(3, 10); // select row 3 in the albums list
        assert_eq!(nav.cursor(), 3);

        nav.drill_in(Screen::Album, Some(42));
        assert_eq!(nav.screen(), Screen::Album);
        assert_eq!(nav.context(), Some(42));
        assert_eq!(nav.cursor(), 0, "forward nav lands at the top");
        assert!(nav.can_pop());
    }

    #[test]
    fn back_restores_screen_entity_and_cursor() {
        let mut nav = Nav::new();
        nav.tab(Screen::Albums);
        nav.move_cursor(3, 10);
        nav.drill_in(Screen::Album, Some(42));
        nav.move_cursor(5, 12); // scroll within the album

        let popped = nav.back();
        assert!(popped);
        assert_eq!(nav.screen(), Screen::Albums);
        assert_eq!(nav.context(), None);
        assert_eq!(
            nav.cursor(),
            3,
            "back restores the saved cursor (scroll analog)"
        );
    }

    #[test]
    fn back_on_empty_stack_falls_back_to_parent() {
        let mut nav = Nav::new();
        // Land directly on a detail with no history (e.g. deep-linked).
        nav.screen = Screen::Album;
        assert!(!nav.can_pop());
        let popped = nav.back();
        assert!(!popped, "no real entry popped");
        assert_eq!(nav.screen(), Screen::Albums, "Album -> its parent Albums");

        nav.screen = Screen::Settings;
        nav.back();
        assert_eq!(nav.screen(), Screen::Home, "Settings -> Home");
    }

    #[test]
    fn tab_clears_history_fresh_start() {
        let mut nav = Nav::new();
        nav.tab(Screen::Albums);
        nav.drill_in(Screen::Album, Some(1));
        nav.drill_in(Screen::Artist, Some(2)); // deep
        assert!(nav.can_pop());

        nav.tab(Screen::Tracks);
        assert_eq!(nav.screen(), Screen::Tracks);
        assert!(
            !nav.can_pop(),
            "a sidebar tab is a fresh start — stack cleared"
        );
        // Back from a freshly-tabbed root falls to its parent (Tracks -> Home).
        nav.back();
        assert_eq!(nav.screen(), Screen::Home);
    }

    #[test]
    fn drill_in_to_same_place_does_not_stack_duplicates() {
        let mut nav = Nav::new();
        nav.tab(Screen::Albums);
        nav.drill_in(Screen::Album, Some(7));
        let depth_before = nav.history.len();
        nav.drill_in(Screen::Album, Some(7)); // same screen+context
        assert_eq!(nav.history.len(), depth_before, "no duplicate push");
    }

    #[test]
    fn history_is_bounded_oldest_dropped() {
        let mut nav = Nav::new();
        // Push well past the cap with distinct contexts.
        for i in 0..(HISTORY_CAP as u32 + 5) {
            nav.drill_in(Screen::Album, Some(i));
        }
        assert_eq!(nav.history.len(), HISTORY_CAP, "stack stays bounded");
        // The most recent entries survive: backing out reaches the newest-pushed first.
        nav.back();
        assert_eq!(nav.context(), Some(HISTORY_CAP as u32 + 3));
    }

    #[test]
    fn active_tab_lights_parent_for_details() {
        assert_eq!(Screen::Album.active_tab(), Screen::Albums);
        assert_eq!(Screen::Artist.active_tab(), Screen::Artists);
        assert_eq!(Screen::Genre.active_tab(), Screen::Genres);
        assert_eq!(Screen::Playlist.active_tab(), Screen::Playlists);
        assert_eq!(Screen::Tracks.active_tab(), Screen::Tracks);
    }

    #[test]
    fn move_cursor_clamps_and_empty_list_pins_zero() {
        let mut nav = Nav::new();
        nav.move_cursor(-5, 10);
        assert_eq!(nav.cursor(), 0, "clamps at 0");
        nav.move_cursor(100, 10);
        assert_eq!(nav.cursor(), 9, "clamps at len-1");
        nav.move_cursor(1, 0);
        assert_eq!(nav.cursor(), 0, "empty list pins at 0");
    }
}
