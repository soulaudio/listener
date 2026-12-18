//! The browse-list screen — one renderer shared by every per-axis page (Albums,
//! Artists, Playlists, Genres, Tracks).
//!
//! Each page is the shared [status-bar header](super::header), a heading (the
//! axis name, localized), and a selectable [`List`] of item names. Only the data
//! differs between pages; the chrome is identical, so there is exactly one render
//! path to keep consistent. `no_std`/no-alloc: the row widgets live in a
//! fixed-capacity stack [`Vec`].

use eink_ui::{col, Align, List, Role, Space, Text, TextScale, Theme, Widget};
use embedded_graphics::prelude::*;
use heapless::Vec;

use crate::display::{DisplayError, Gray4};
use crate::i18n::{self, Msg};

/// Rows shown at once on the 280×480 panel (a screenful). Items beyond this are
/// not drawn — scrolling is a follow-up when real libraries exceed a screen.
pub const MAX_ROWS: usize = 12;

/// Everything [`render`] needs to draw one browse page. Built by the caller from
/// the current axis + the library slice for it.
#[derive(Debug, Clone, Copy)]
pub struct BrowseView<'a> {
    /// Wall-clock string for the header, e.g. `"14:30"`.
    pub time: &'a str,
    /// Battery charge for the header indicator, per-mille (`0..=1000`).
    pub battery_permille: u16,
    /// The axis heading — `Msg::Albums`, `Msg::Artists`, … (localized).
    pub heading: Msg,
    /// Item names to list (album/artist/track titles). Shown up to [`MAX_ROWS`].
    pub items: &'a [&'a str],
    /// Selected row index (the rotary cursor), clamped into range.
    pub selected: usize,
}

/// Draw `view` onto `d`: the shared header, the axis heading, and the item list.
///
/// # Errors
/// [`DisplayError::Bus`] if a draw call into `d` fails (see
/// [`crate::screens::now_playing::render`] for why `D::Error` maps to `Bus`).
pub fn render<D: DrawTarget<Color = Gray4>>(
    d: &mut D,
    view: &BrowseView<'_>,
) -> Result<(), DisplayError> {
    d.clear(Gray4::WHITE).map_err(|_| DisplayError::Bus)?;

    // Row widgets in a fixed-capacity stack Vec (no alloc); `List` borrows them.
    let mut rows: Vec<Text, MAX_ROWS> = Vec::new();
    for &item in view.items.iter().take(MAX_ROWS) {
        let _ = rows.push(Text::new(item).scale(TextScale::Body));
    }
    let selected = view.selected.min(rows.len().saturating_sub(1));
    let list = List::new(rows.as_slice())
        .selected(Some(selected))
        .highlight(Role::Faint)
        .gap(Space::Sm);

    let screen = col((
        super::header::status_bar(view.time, view.battery_permille),
        Text::new(i18n::t(view.heading)).scale(TextScale::Title),
        list,
    ))
    .align(Align::Stretch)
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

    fn view() -> BrowseView<'static> {
        BrowseView {
            time: "14:30",
            battery_permille: 820,
            heading: Msg::Albums,
            items: &["Golden Hour", "Random Access Memories", "In Rainbows"],
            selected: 1,
        }
    }

    #[test]
    fn renders_a_non_blank_frame() {
        let mut d = TinyDisplay::new(280, 480);
        render(&mut d, &view()).expect("browse render");
        let inked = d.pixels.iter().filter(|&&p| p != Gray4::WHITE).count();
        assert!(inked > 0, "browse page must draw its header + list");
    }

    #[test]
    fn selection_changes_the_frame() {
        let mut a = TinyDisplay::new(280, 480);
        let mut b = TinyDisplay::new(280, 480);
        render(
            &mut a,
            &BrowseView {
                selected: 0,
                ..view()
            },
        )
        .expect("a");
        render(
            &mut b,
            &BrowseView {
                selected: 2,
                ..view()
            },
        )
        .expect("b");
        assert_ne!(
            a.pixels, b.pixels,
            "a different selection must render differently"
        );
    }
}
