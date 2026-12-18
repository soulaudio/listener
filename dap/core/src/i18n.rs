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
    /// German (Deutsch).
    De = 1,
    /// French (Français).
    Fr = 2,
    /// Spanish (Español).
    Es = 3,
}

impl Lang {
    /// Recover a `Lang` from its stored discriminant; an unknown value falls back
    /// to [`Lang::En`] (so a corrupted store can never panic or mis-index).
    #[must_use]
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Lang::De,
            2 => Lang::Fr,
            3 => Lang::Es,
            _ => Lang::En,
        }
    }

    /// A short label for this language (for a picker / the gallery).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::De => "Deutsch",
            Lang::Fr => "Français",
            Lang::Es => "Español",
        }
    }

    /// Lowercase ISO-639-1 code (`"en"`, `"de"`, …) — used for the gallery slugs.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::De => "de",
            Lang::Fr => "fr",
            Lang::Es => "es",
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
pub const ALL_LANGS: &[Lang] = &[Lang::En, Lang::De, Lang::Fr, Lang::Es];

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

        // --- German (Deutsch) ---
        (Lang::De, Msg::Home) => "Start",
        (Lang::De, Msg::Albums) => "Alben",
        (Lang::De, Msg::Artists) => "Künstler",
        (Lang::De, Msg::Playlists) => "Wiedergabelisten",
        (Lang::De, Msg::Genres) => "Genres",
        (Lang::De, Msg::Tracks) => "Titel",
        (Lang::De, Msg::Songs) => "Lieder",
        (Lang::De, Msg::NowPlaying) => "Wird gespielt",
        (Lang::De, Msg::Settings) => "Einstellungen",
        (Lang::De, Msg::SettingsBluetooth) => "Bluetooth",
        (Lang::De, Msg::SettingsDarkMode) => "Dunkelmodus",
        (Lang::De, Msg::SettingsPlayThroughFolders) => "Ordner durchspielen",
        (Lang::De, Msg::SettingsTurnOffAfter) => "Ausschalten nach",
        (Lang::De, Msg::SettingsBacklight) => "Beleuchtung",
        (Lang::De, Msg::SettingsNoRedirects) => "Keine Umleitung bei Auswahl",
        (Lang::De, Msg::NothingPlaying) => "Nichts wird gespielt",
        (Lang::De, Msg::BrandWordmark) => "SOUL AUDIO",
        (Lang::De, Msg::HealthNeedsAttention) => "Etwas erfordert Aufmerksamkeit",
        (Lang::De, Msg::HealthLimitedFeatures) => "Start mit eingeschränkten Funktionen",
        (Lang::De, Msg::HealthDiagnosticCode) => "Diagnosecode",
        (Lang::De, Msg::HealthOpenPlayer) => "Soul Audio Player zur Diagnose öffnen",

        // --- French (Français) ---
        (Lang::Fr, Msg::Home) => "Accueil",
        (Lang::Fr, Msg::Albums) => "Albums",
        (Lang::Fr, Msg::Artists) => "Artistes",
        (Lang::Fr, Msg::Playlists) => "Listes de lecture",
        (Lang::Fr, Msg::Genres) => "Genres",
        (Lang::Fr, Msg::Tracks) => "Pistes",
        (Lang::Fr, Msg::Songs) => "Chansons",
        (Lang::Fr, Msg::NowPlaying) => "Lecture en cours",
        (Lang::Fr, Msg::Settings) => "Réglages",
        (Lang::Fr, Msg::SettingsBluetooth) => "Bluetooth",
        (Lang::Fr, Msg::SettingsDarkMode) => "Mode sombre",
        (Lang::Fr, Msg::SettingsPlayThroughFolders) => "Lire les dossiers",
        (Lang::Fr, Msg::SettingsTurnOffAfter) => "Éteindre après",
        (Lang::Fr, Msg::SettingsBacklight) => "Rétroéclairage",
        (Lang::Fr, Msg::SettingsNoRedirects) => "Pas de redirection à la sélection",
        (Lang::Fr, Msg::NothingPlaying) => "Aucune lecture",
        (Lang::Fr, Msg::BrandWordmark) => "SOUL AUDIO",
        (Lang::Fr, Msg::HealthNeedsAttention) => "Un problème est survenu",
        (Lang::Fr, Msg::HealthLimitedFeatures) => "Démarrage en mode limité",
        (Lang::Fr, Msg::HealthDiagnosticCode) => "Code de diagnostic",
        (Lang::Fr, Msg::HealthOpenPlayer) => "Ouvrez Soul Audio Player pour diagnostiquer",

        // --- Spanish (Español) ---
        (Lang::Es, Msg::Home) => "Inicio",
        (Lang::Es, Msg::Albums) => "Álbumes",
        (Lang::Es, Msg::Artists) => "Artistas",
        (Lang::Es, Msg::Playlists) => "Listas",
        (Lang::Es, Msg::Genres) => "Géneros",
        (Lang::Es, Msg::Tracks) => "Pistas",
        (Lang::Es, Msg::Songs) => "Canciones",
        (Lang::Es, Msg::NowPlaying) => "Reproduciendo",
        (Lang::Es, Msg::Settings) => "Ajustes",
        (Lang::Es, Msg::SettingsBluetooth) => "Bluetooth",
        (Lang::Es, Msg::SettingsDarkMode) => "Modo oscuro",
        (Lang::Es, Msg::SettingsPlayThroughFolders) => "Reproducir carpetas",
        (Lang::Es, Msg::SettingsTurnOffAfter) => "Apagar tras",
        (Lang::Es, Msg::SettingsBacklight) => "Retroiluminación",
        (Lang::Es, Msg::SettingsNoRedirects) => "Sin redirección al elegir",
        (Lang::Es, Msg::NothingPlaying) => "Nada en reproducción",
        (Lang::Es, Msg::BrandWordmark) => "SOUL AUDIO",
        (Lang::Es, Msg::HealthNeedsAttention) => "Algo requiere atención",
        (Lang::Es, Msg::HealthLimitedFeatures) => "Iniciando con funciones limitadas",
        (Lang::Es, Msg::HealthDiagnosticCode) => "Código de diagnóstico",
        (Lang::Es, Msg::HealthOpenPlayer) => "Abre Soul Audio Player para diagnosticar",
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
