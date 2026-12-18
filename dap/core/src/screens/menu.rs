//! The sidebar menu screen — the DAP's main navigation.
//!
//! Modeled on the Soul Audio Player desktop app's left sidebar
//! (`app/src/views/sidebar.rs`): the six browse tabs in `NAV_DEFS` order
//! (Home · Albums · Artists · Playlists · Genres · Tracks), each with a trailing
//! status **dot** — filled for the active tab, faint otherwise (`nav_item`). On the
//! desktop the dots are hidden in the narrow "mobile" layout; here the 280×480 panel
//! renders them anyway (the desktop "rail" look), per the product ask.
//!
//! Composed with the `eink-ui` toolkit the same immediate-mode way as
//! [`crate::screens::now_playing`]: a [`MenuView`] built fresh each frame, one widget
//! tree, no retained state. The selected row (the rotary cursor) is highlighted by the
//! [`List`] widget; a compact now-playing strip is docked at the bottom.

use eink_ui::{
    col, row, Battery, Glyph, Icon, List, Role, Space, Spacer, Text, TextScale, Theme, Widget,
};
use embedded_graphics::prelude::*;

use crate::display::{DisplayError, Gray4};
use crate::i18n::{self, Msg};
use crate::nav::Screen;

/// Everything [`render`] needs to draw one frame of the menu. Built by the caller
/// (`App::render`) from the [`Nav`](crate::nav::Nav) state + the now-playing state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuView<'a> {
    /// Selected row index (the rotary cursor), `0..6` over [`Screen::TABS`].
    pub selected: usize,
    /// Which tab is the current route — its dot is filled (the rest are faint).
    pub active_tab: Screen,
    /// Now-playing title for the bottom strip (`""` if nothing is loaded).
    pub now_playing: &'a str,
    /// Whether the deck is playing (drives the strip's play/pause glyph).
    pub playing: bool,
    /// Wall-clock time for the status bar, e.g. `"14:30"`.
    pub time: &'a str,
    /// Battery charge for the status-bar indicator, per-mille (`0..=1000`).
    pub battery_permille: u16,
}

/// Draw the sidebar menu onto `d`: an eyebrow header, the six browse tabs as a
/// selectable list with trailing active-dots, and a bottom now-playing strip.
///
/// # Errors
/// [`DisplayError::Bus`] if a draw call into `d` fails (see
/// [`crate::screens::now_playing::render`] for why `D::Error` maps to `Bus`).
pub fn render<D: DrawTarget<Color = Gray4>>(
    d: &mut D,
    view: &MenuView<'_>,
) -> Result<(), DisplayError> {
    d.clear(Gray4::WHITE).map_err(|_| DisplayError::Bus)?;

    // Trailing dot: filled (Ink) for the active tab, faint for the rest — the Gray4
    // analog of the desktop's filled-vs-hollow ring.
    let dot = |s: Screen| {
        let role = if s.active_tab() == view.active_tab {
            Role::Ink
        } else {
            Role::Faint
        };
        Icon::new(Glyph::Stop, 8).role(role)
    };
    let tab = |s: Screen| {
        row((
            Text::new(s.label()).scale(TextScale::Body),
            Spacer::new(),
            dot(s),
        ))
        .align(eink_ui::Align::Center)
    };

    // The six browse tabs, in NAV_DEFS order (Screen::TABS). All rows share one type,
    // so they live in an array the `List` borrows.
    let rows = [
        tab(Screen::Home),
        tab(Screen::Albums),
        tab(Screen::Artists),
        tab(Screen::Playlists),
        tab(Screen::Genres),
        tab(Screen::Tracks),
    ];
    let menu = List::new(&rows)
        .selected(Some(view.selected.min(rows.len() - 1)))
        .highlight(Role::Faint)
        .gap(Space::Sm);

    let np_glyph = if view.playing {
        Glyph::Play
    } else {
        Glyph::Pause
    };

    let screen = col((
        // Status bar: the wordmark on the left, the clock + battery indicator on the
        // right (per the status-bar convention).
        row((
            Text::new(i18n::t(Msg::BrandWordmark))
                .scale(TextScale::Caption)
                .role(Role::Muted),
            Spacer::new(),
            Text::new(view.time)
                .scale(TextScale::Caption)
                .role(Role::Muted),
            Battery::new(view.battery_permille).role(Role::Muted),
        ))
        .gap(Space::Sm)
        .align(eink_ui::Align::Start),
        menu,
        Spacer::new(), // push the now-playing strip to the bottom
        row((
            Icon::new(np_glyph, 16),
            Text::new(view.now_playing).scale(TextScale::Caption),
        ))
        .gap(eink_ui::Space::Sm)
        .align(eink_ui::Align::Center),
    ))
    .align(eink_ui::Align::Stretch)
    .padding(Space::Md)
    .gap(Space::Md);

    let area = d.bounding_box();
    let theme = Theme::default();
    screen
        .draw(d, area, &theme)
        .map_err(|_| DisplayError::Bus)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TinyDisplay {
        width: u32,
        height: u32,
        pixels: std::vec::Vec<Gray4>,
    }
    impl TinyDisplay {
        fn new(width: u32, height: u32) -> Self {
            Self {
                width,
                height,
                pixels: std::vec![Gray4::WHITE; (width * height) as usize],
            }
        }
    }
    impl DrawTarget for TinyDisplay {
        type Color = Gray4;
        type Error = core::convert::Infallible;
        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = embedded_graphics::Pixel<Self::Color>>,
        {
            for embedded_graphics::Pixel(p, c) in pixels {
                if p.x >= 0 && p.y >= 0 && (p.x as u32) < self.width && (p.y as u32) < self.height {
                    self.pixels[(p.y as u32 * self.width + p.x as u32) as usize] = c;
                }
            }
            Ok(())
        }
    }
    impl embedded_graphics::geometry::OriginDimensions for TinyDisplay {
        fn size(&self) -> embedded_graphics::geometry::Size {
            embedded_graphics::geometry::Size::new(self.width, self.height)
        }
    }

    fn view() -> MenuView<'static> {
        MenuView {
            selected: 1,
            active_tab: Screen::Albums,
            now_playing: "Nothing playing",
            playing: false,
            time: "14:30",
            battery_permille: 820,
        }
    }

    #[test]
    fn render_draws_a_non_blank_frame() {
        let mut d = TinyDisplay::new(280, 480);
        render(&mut d, &view()).expect("render on a healthy display");
        let non_white = d.pixels.iter().filter(|&&p| p != Gray4::WHITE).count();
        assert!(non_white > 0, "menu must draw something");
    }

    #[test]
    fn selection_changes_the_frame() {
        let mut a = TinyDisplay::new(280, 480);
        let mut b = TinyDisplay::new(280, 480);
        render(
            &mut a,
            &MenuView {
                selected: 0,
                ..view()
            },
        )
        .expect("a");
        render(
            &mut b,
            &MenuView {
                selected: 4,
                ..view()
            },
        )
        .expect("b");
        assert_ne!(
            a.pixels, b.pixels,
            "a different selection must render differently"
        );
    }

    #[test]
    fn selected_index_is_clamped() {
        // An out-of-range cursor must not panic (clamped to the last row).
        let mut d = TinyDisplay::new(280, 480);
        render(
            &mut d,
            &MenuView {
                selected: 99,
                ..view()
            },
        )
        .expect("clamped render");
    }
}
