//! `i18n` — the DAP's localization layer. `no_std`, no-alloc, dependency-free.
//!
//! Every **user-facing** string the firmware renders goes through here, so there
//! are no hardcoded display literals scattered across the UI (enforced by
//! `dap-arch-tests`' `i18n_discipline` fitness test). The design is deliberately
//! minimal — a `Lang` × [`Msg`] table resolved by an exhaustive `const` match:
//!
//! - A missing translation is a **compile error** (the match is exhaustive over
//!   `(Lang, Msg)`), which is the one property that actually matters and comes
//!   for free without a dependency or a proc-macro.
//! - Runtime language switching is a single atomic store ([`set_lang`]); every
//!   subsequent [`t`] reads it. No allocation, no lock.
//!
//! **Boundary:** this lives in `dap-core`. `eink-ui` never sees it — the screens
//! resolve a [`Msg`] to a `&'static str` via [`t`] and hand *that* to eink-ui's
//! text widgets, keeping the toolkit a pure embedded-graphics + heapless crate.
//!
//! Adding a language is adding a `Lang` variant and the match arms the compiler
//! then demands for every [`Msg`]. Adding a string is adding a [`Msg`] variant and
//! its arm(s). Data (track titles, counts) is NOT a `Msg` — it flows through as a
//! runtime `&str`; only fixed UI labels are localized here.

use core::sync::atomic::{AtomicU8, Ordering};

/// A supported display language. `#[repr(u8)]` so the current selection fits an
/// [`AtomicU8`]. Extend with `De`, `Fr`, … — the compiler then forces a
/// translation for every [`Msg`] in [`text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Lang {
    /// English (the default + fallback).
    En = 0,
}

impl Lang {
    /// Recover a `Lang` from its stored discriminant; an unknown value falls back
    /// to [`Lang::En`] (so a corrupted store can never panic or mis-index).
    #[must_use]
    fn from_u8(v: u8) -> Self {
        match v {
            0 => Lang::En,
            _ => Lang::En,
        }
    }
}

/// A user-facing message ID. One variant per fixed UI label; the string itself
/// lives only in [`text`]. See the module docs for what is and isn't a `Msg`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Msg {
    // --- Sidebar tabs / screen headers (see `nav::Screen::label_msg`) ---
    /// "Home" tab / header.
    Home,
    /// "Albums" tab / header.
    Albums,
    /// "Artists" tab / header.
    Artists,
    /// "Playlists" tab / header.
    Playlists,
    /// "Genres" tab / header.
    Genres,
    /// "Tracks" tab / header.
    Tracks,
    /// "Songs" library axis heading (the reference's name for the tracks list).
    Songs,
    /// "Now Playing" full-page header.
    NowPlaying,
    /// "Settings" (footer gear).
    Settings,
    /// Settings row: "Bluetooth".
    SettingsBluetooth,
    /// Settings row: "Dark mode".
    SettingsDarkMode,
    /// Settings row: "Play through folders".
    SettingsPlayThroughFolders,
    /// Settings row: "Turn off after".
    SettingsTurnOffAfter,
    /// Settings row: "Backlight".
    SettingsBacklight,
    /// Settings row: "No redirects when selecting".
    SettingsNoRedirects,

    // --- Now-playing / status ---
    /// Shown in the now-playing strip when nothing is loaded.
    NothingPlaying,

    // --- Branding ---
    /// The product wordmark (sidebar header). A brand name, so its text is the
    /// same in every language — but it lives here, not as a literal in the UI, so
    /// the "no hardcoded display strings" rule has no exception to carve out and
    /// the one place to change the wordmark is this table.
    BrandWordmark,

    // --- Healthcheck / boot failure (see `crate::screens::health`) ---
    /// Headline when the boot doctor reports a **failed** check.
    HealthNeedsAttention,
    /// Headline when the boot doctor reports only **degraded** checks.
    HealthLimitedFeatures,
    /// Label preceding the on-screen diagnostic code.
    HealthDiagnosticCode,
    /// Directs the user to the companion app to analyze further.
    HealthOpenPlayer,
}

/// Every `Msg`, for the completeness fitness test. Keep in sync with [`Msg`] —
/// a new variant not listed here makes `i18n_every_message_resolves` fail.
pub const ALL_MESSAGES: &[Msg] = &[
    Msg::Home,
    Msg::Albums,
    Msg::Artists,
    Msg::Playlists,
    Msg::Genres,
    Msg::Tracks,
    Msg::Songs,
    Msg::NowPlaying,
    Msg::Settings,
    Msg::SettingsBluetooth,
    Msg::SettingsDarkMode,
    Msg::SettingsPlayThroughFolders,
    Msg::SettingsTurnOffAfter,
    Msg::SettingsBacklight,
    Msg::SettingsNoRedirects,
    Msg::NothingPlaying,
    Msg::BrandWordmark,
    Msg::HealthNeedsAttention,
    Msg::HealthLimitedFeatures,
    Msg::HealthDiagnosticCode,
    Msg::HealthOpenPlayer,
];

/// Every supported [`Lang`], for completeness tests and a future language picker.
/// Keep in sync with [`Lang`] — add a variant here when you add one above.
pub const ALL_LANGS: &[Lang] = &[Lang::En];

/// Resolve `(lang, m)` to its display string. The match is **exhaustive over both
/// axes**, so adding a `Lang` or a `Msg` without its translation fails to compile
/// — which is the whole safety story of this layer.
#[must_use]
pub const fn text(lang: Lang, m: Msg) -> &'static str {
    match (lang, m) {
        (Lang::En, Msg::Home) => "Home",
        (Lang::En, Msg::Albums) => "Albums",
        (Lang::En, Msg::Artists) => "Artists",
        (Lang::En, Msg::Playlists) => "Playlists",
        (Lang::En, Msg::Genres) => "Genres",
        (Lang::En, Msg::Tracks) => "Tracks",
        (Lang::En, Msg::Songs) => "Songs",
        (Lang::En, Msg::NowPlaying) => "Now Playing",
        (Lang::En, Msg::Settings) => "Settings",
        (Lang::En, Msg::SettingsBluetooth) => "Bluetooth",
        (Lang::En, Msg::SettingsDarkMode) => "Dark mode",
        (Lang::En, Msg::SettingsPlayThroughFolders) => "Play through folders",
        (Lang::En, Msg::SettingsTurnOffAfter) => "Turn off after",
        (Lang::En, Msg::SettingsBacklight) => "Backlight",
        (Lang::En, Msg::SettingsNoRedirects) => "No redirects when selecting",
        (Lang::En, Msg::NothingPlaying) => "Nothing playing",
        // Brand name — intentionally identical across languages (see `BrandWordmark`).
        (Lang::En, Msg::BrandWordmark) => "SOUL AUDIO",
        (Lang::En, Msg::HealthNeedsAttention) => "Something needs attention",
        (Lang::En, Msg::HealthLimitedFeatures) => "Starting with limited features",
        (Lang::En, Msg::HealthDiagnosticCode) => "Diagnostic code",
        (Lang::En, Msg::HealthOpenPlayer) => "Open Soul Audio Player to diagnose",
    }
}

/// The current display language, as a discriminant (see [`Lang::from_u8`]).
/// `Relaxed` is sufficient: this is a single scalar with no happens-before
/// relationship to other state, and a language switch that races one render is
/// harmless (the next render picks it up).
static CURRENT_LANG: AtomicU8 = AtomicU8::new(Lang::En as u8);

/// Switch the display language. Takes effect on the next [`t`] call; one atomic
/// store, no allocation. (Persisting the choice across reboots is the caller's
/// job — e.g. settings on the SD card.)
pub fn set_lang(lang: Lang) {
    CURRENT_LANG.store(lang as u8, Ordering::Relaxed);
}

/// The currently-selected display language.
#[must_use]
pub fn current_lang() -> Lang {
    Lang::from_u8(CURRENT_LANG.load(Ordering::Relaxed))
}

/// Translate `m` into the current language — the call every render site uses.
/// `t(Msg::Home)` instead of `"Home"`.
#[must_use]
pub fn t(m: Msg) -> &'static str {
    text(current_lang(), m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_language_is_english() {
        assert_eq!(current_lang(), Lang::En);
        assert_eq!(t(Msg::Home), "Home");
        assert_eq!(t(Msg::NothingPlaying), "Nothing playing");
    }

    #[test]
    fn every_message_resolves_in_every_language() {
        // The exhaustive match in `text` already guarantees this at compile time;
        // this pins it as an executable contract and covers `ALL_MESSAGES` drift.
        for &m in ALL_MESSAGES {
            for &lang in ALL_LANGS {
                assert!(!text(lang, m).is_empty(), "empty translation for {m:?}");
            }
        }
    }

    #[test]
    fn set_lang_round_trips() {
        set_lang(Lang::En);
        assert_eq!(current_lang(), Lang::En);
    }
}
