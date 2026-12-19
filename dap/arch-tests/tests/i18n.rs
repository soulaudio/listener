//! Localization discipline (SP-A, soulaudio/listener#116) as fitness functions.
//!
//! The rule: **no hardcoded user-facing strings** — every display label the
//! firmware renders flows through `dap_core::i18n` (`t(Msg::…)`), so a new
//! hardcoded literal in a screen fails CI here, and adding a `Lang` is
//! compile-forced to translate every `Msg`. Same grep-over-source style as the
//! other `dap-arch-tests` boundary/budget guards.

use dap_core::i18n::{self, ALL_LANGS, ALL_MESSAGES};
use dap_core::nav::Screen;

/// Production render source of a screen module, with its `#[cfg(test)]` block
/// stripped (test fixtures legitimately use literal strings as fake view data).
fn production_src(full: &str) -> &str {
    full.split("#[cfg(test)]").next().unwrap_or(full)
}

/// No screen renders a **string literal** into a text widget — every label must
/// come from a variable (`t(Msg::…)` or runtime data like a track title). A raw
/// `Text::new("…")` in production render code is exactly the hardcoded-label
/// regression this rule exists to catch.
#[test]
fn screens_render_no_literal_text() {
    const SCREENS: [(&str, &str); 4] = [
        ("menu.rs", include_str!("../../core/src/screens/menu.rs")),
        (
            "now_playing.rs",
            include_str!("../../core/src/screens/now_playing.rs"),
        ),
        (
            "loading.rs",
            include_str!("../../core/src/screens/loading.rs"),
        ),
        (
            "health.rs",
            include_str!("../../core/src/screens/health.rs"),
        ),
    ];
    for (name, src) in SCREENS {
        let prod = production_src(src);
        assert!(
            !prod.contains("Text::new(\""),
            "screens/{name}: a `Text::new(\"…\")` string literal in production render code is a \
             hardcoded user-facing string — route it through `dap_core::i18n::t(Msg::…)` instead \
             (soulaudio/listener#116)."
        );
    }
}

/// `nav` carries no display strings: its production source has no bare string
/// literals (the labels moved to `i18n::text`; `nav` maps `Screen -> Msg` only).
#[test]
fn nav_holds_no_display_strings() {
    let prod = production_src(include_str!("../../core/src/nav.rs"));
    // The only `"…"` literals allowed in nav are in doc comments (`///`), which
    // `str::contains` over code can't see as string tokens — so scan code lines.
    for (i, line) in prod.lines().enumerate() {
        let code = line.trim_start();
        if code.starts_with("//") || code.starts_with("#!") {
            continue;
        }
        assert!(
            !code.contains("=> \"") && !code.contains(": \""),
            "nav.rs:{}: a display string literal leaked back into `nav` — labels live in \
             `i18n::text`, `nav` returns `Msg` via `label_msg` (soulaudio/listener#116): {code}",
            i + 1
        );
    }
}

/// Every `Msg` resolves to a non-empty string in every `Lang`. The exhaustive
/// match in `i18n::text` guarantees this at compile time; this pins it as an
/// executable contract and catches `ALL_MESSAGES` drifting out of sync with `Msg`.
#[test]
fn every_message_resolves_in_every_language() {
    for &m in ALL_MESSAGES {
        for &lang in ALL_LANGS {
            assert!(
                !i18n::text(lang, m).is_empty(),
                "empty translation for {m:?} in {lang:?}"
            );
        }
    }
}

/// Every `Screen`'s sidebar/header label routes through i18n: `label()` is exactly
/// `t(label_msg())`. Pins that `nav::Screen::label` can't drift back to a direct
/// literal, and that `label_msg` covers every screen (exhaustive match).
#[test]
fn screen_labels_route_through_i18n() {
    const SCREENS: [Screen; 12] = [
        Screen::Home,
        Screen::Albums,
        Screen::Album,
        Screen::Artists,
        Screen::Artist,
        Screen::Playlists,
        Screen::Playlist,
        Screen::Genres,
        Screen::Genre,
        Screen::Tracks,
        Screen::NowPlaying,
        Screen::Settings,
    ];
    for s in SCREENS {
        assert_eq!(
            s.label(),
            i18n::t(s.label_msg()),
            "{s:?}::label() must be exactly t(label_msg()) — no direct literal"
        );
        assert!(!s.label().is_empty(), "{s:?} has an empty label");
    }
}
