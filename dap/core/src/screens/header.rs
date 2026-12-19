//! The shared status-bar header, used verbatim by every content screen so the
//! top of the UI is identical everywhere.
//!
//! Layout: the Soul Audio wordmark on the left, then the clock and the battery
//! indicator pushed to the right — all in [`Role::Muted`] at `Caption` scale, the
//! battery sized to the text. The boot [`loading`](super::loading) and
//! [`health`](super::health) screens deliberately omit it: they are full-bleed
//! pre-/post-app states, not part of the normal chrome.
//!
//! **Consumption:** drop [`status_bar`] in as a screen column's first child. It
//! relies on that column being [`Align::Stretch`] on its cross axis so the row
//! spans the panel and the [`Spacer`] can push the clock+battery to the right
//! edge (a content-width row would leave them clustered on the left).

use eink_ui::{row, Align, Battery, Glyph, Icon, Role, Space, Spacer, Text, TextScale, Widget};

use crate::i18n::{self, Msg};

/// Action-icon box size for the content header, in pixels. The glyph itself draws
/// inset within this box (see `eink_ui::Icon`), so the visible mark is a bit
/// smaller — this is the box the selection chip fills.
const ACTION_ICON: u32 = 22;

/// Build the status-bar header: `[SOUL AUDIO]  ····  [HH:MM] [battery]`.
///
/// `time` is the wall-clock string (e.g. `"14:30"`); `battery_permille` is the
/// charge, `0..=1000`. Returned as an opaque [`Widget`] so every screen embeds
/// the exact same header — change the chrome here, once, and all pages follow.
pub fn status_bar(time: &str, battery_permille: u16) -> impl Widget + '_ {
    row((
        Text::new(i18n::t(Msg::BrandWordmark))
            .scale(TextScale::Caption)
            .role(Role::Muted),
        Spacer::new(),
        Text::new(time).scale(TextScale::Caption).role(Role::Muted),
        Battery::new(battery_permille).role(Role::Muted),
    ))
    .gap(Space::Sm)
    .align(Align::Start)
}

/// Build a content-screen header: a bold `title` on the left, then the Grid /
/// Sort / Search / Shuffle action icons on the right (per the reference). Used by
/// the browse and detail screens in place of the status bar.
///
/// Like [`status_bar`], relies on its parent column being [`Align::Stretch`] so
/// the row spans the panel and the [`Spacer`] pushes the icons to the right edge.
pub fn content_header<'a>(title: &'a str, actions: &'a [Icon]) -> impl Widget + 'a {
    row((
        Text::new(title).scale(TextScale::Display),
        Spacer::new(),
        row(actions).gap(Space::Md),
    ))
    .gap(Space::Sm)
    .align(Align::Center)
}

/// The content-header action icons, **Grid first**. The caller hands a sub-slice
/// to [`content_header`]: the full set on grid-capable axes (Albums / Artists /
/// Genres), or `&icons[1..]` (Sort / Search / Shuffle) on list-only axes (Songs /
/// Playlists), matching the reference. Returned by value so it lives in the
/// caller's frame for the duration of the draw.
#[must_use]
pub fn action_icons() -> [Icon; 4] {
    [
        Icon::new(Glyph::Grid, ACTION_ICON),
        Icon::new(Glyph::Sort, ACTION_ICON),
        Icon::new(Glyph::Search, ACTION_ICON),
        Icon::new(Glyph::Shuffle, ACTION_ICON),
    ]
}

#[cfg(test)]
mod tests {
    use eink_ui::Theme;
    use embedded_graphics::prelude::*;

    use super::*;
    use crate::display::Gray4;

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
                pixels: std::vec![Gray4::new(0xF); (width * height) as usize],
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

    #[test]
    fn status_bar_draws_wordmark_time_and_battery() {
        let mut d = TinyDisplay::new(280, 16);
        let theme = Theme::default();
        let rect = embedded_graphics::primitives::Rectangle::new(
            Point::new(0, 0),
            embedded_graphics::geometry::Size::new(d.width, d.height),
        );
        status_bar("14:30", 820)
            .draw(&mut d, rect, &theme)
            .expect("header draws");
        let inked = d.pixels.iter().filter(|&&p| p != Gray4::new(0xF)).count();
        // Wordmark + clock digits + battery outline/fill all leave ink.
        assert!(inked > 50, "header must draw its content (got {inked} px)");
    }
}
