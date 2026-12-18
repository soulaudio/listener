//! The home screen — the DAP's landing page, modeled 1:1 on the E-Ink Player
//! reference.
//!
//! Three stacked regions under a full-width [`Align::Stretch`] column:
//!
//! 1. a minimal **status bar** — the time (toward center) and a [`Battery`]
//!    indicator pinned right (no brand wordmark, unlike the content header);
//! 2. a **now-playing block** — a muted "Now Playing" eyebrow with a play/pause
//!    glyph, the track title in display type, then a [`Cover`] thumbnail beside
//!    the album title and artist;
//! 3. a large **nav list** — the five library axes (Albums · Songs · Artists ·
//!    Playlists · Genres) in display type, each with a trailing selection
//!    [`Dot`] (filled for the current row).
//!
//! Built fresh each frame from a [`HomeView`]; no retained state.

use eink_ui::{
    col, row, Align, Battery, Cover, Dot, Flexible, Glyph, Icon, Role, Space, Spacer, Text,
    TextScale, Theme, Widget,
};
use embedded_graphics::prelude::*;

use crate::display::{DisplayError, Gray4};
use crate::i18n::{self, Msg};
use crate::library::Axis;

/// Album-art placeholder size in the now-playing block.
const COVER_PX: u32 = 72;
/// Play/pause glyph size in the now-playing eyebrow.
const PLAY_ICON: u32 = 16;

/// Everything [`render`] needs to draw one home frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HomeView<'a> {
    /// Wall-clock time for the status bar, e.g. `"12:47 AM"`.
    pub time: &'a str,
    /// Battery charge for the status-bar indicator, per-mille (`0..=1000`).
    pub battery_permille: u16,
    /// Whether the deck is playing (drives the eyebrow's play/pause glyph).
    pub playing: bool,
    /// Current track title, shown large (`""` if nothing is loaded).
    pub track_title: &'a str,
    /// Current album title.
    pub album: &'a str,
    /// Current artist.
    pub artist: &'a str,
    /// Cover-art bytes for the now-playing block (`Gray4`, [`COVER_PX`] wide), or
    /// `None` for the placeholder.
    pub cover: Option<&'a [u8]>,
    /// Selected nav row, `0..`[`Axis::ALL`]`.len()`.
    pub selected: usize,
}

/// Draw the home screen onto `d`.
///
/// # Errors
/// [`DisplayError::Bus`] if a draw call into `d` fails (see
/// [`crate::screens::now_playing::render`] for why `D::Error` maps to `Bus`).
pub fn render<D: DrawTarget<Color = Gray4>>(
    d: &mut D,
    view: &HomeView<'_>,
) -> Result<(), DisplayError> {
    d.clear(Gray4::WHITE).map_err(|_| DisplayError::Bus)?;

    // 1. Status bar: time toward center, battery pinned right.
    let status = row((
        Spacer::new(),
        Text::new(view.time)
            .scale(TextScale::Caption)
            .role(Role::Muted),
        Spacer::new(),
        Battery::new(view.battery_permille).role(Role::Muted),
    ))
    .gap(Space::Sm)
    .align(Align::Center);

    // 2. Now-playing block.
    let np_glyph = if view.playing {
        Glyph::Play
    } else {
        Glyph::Pause
    };
    let now_playing = col((
        row((
            Text::new(i18n::t(Msg::NowPlaying))
                .scale(TextScale::Caption)
                .role(Role::Muted)
                .italic(),
            Spacer::new(),
            Icon::new(np_glyph, PLAY_ICON).role(Role::Muted),
        ))
        .align(Align::Center),
        Text::new(view.track_title).scale(TextScale::Display),
        row((
            match view.cover {
                Some(data) => Cover::image(COVER_PX, data),
                None => Cover::new(COVER_PX),
            },
            Flexible::new(
                col((
                    Text::new(view.album).scale(TextScale::Body).wrap(2),
                    Text::new(view.artist)
                        .scale(TextScale::Caption)
                        .role(Role::Muted)
                        .italic(),
                ))
                .gap(Space::Xs),
            ),
        ))
        .gap(Space::Md)
        .align(Align::Center),
    ))
    .gap(Space::Sm)
    .align(Align::Stretch);

    // 3. Nav list — the five axes in display type with trailing dots.
    let nav_item = |axis: Axis, i: usize| {
        // The current row is bold-italic, like the reference.
        let label = Text::new(i18n::t(axis.heading())).scale(TextScale::Display);
        let label = if i == view.selected {
            label.italic()
        } else {
            label
        };
        row((label, Spacer::new(), Dot::new(i == view.selected))).align(Align::Center)
    };
    let nav = col((
        nav_item(Axis::Albums, 0),
        nav_item(Axis::Songs, 1),
        nav_item(Axis::Artists, 2),
        nav_item(Axis::Playlists, 3),
        nav_item(Axis::Genres, 4),
    ))
    .gap(Space::Lg)
    .align(Align::Stretch);

    let screen = col((status, now_playing, nav))
        .align(Align::Stretch)
        .padding(Space::Lg)
        .gap(Space::Xl);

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

    fn view() -> HomeView<'static> {
        HomeView {
            time: "12:47 AM",
            battery_permille: 820,
            playing: true,
            track_title: "Alpaca Mountain",
            album: "The Rabbit That Hunts Tigers",
            artist: "Yin Yin",
            cover: None,
            selected: 0,
        }
    }

    #[test]
    fn render_draws_a_non_blank_frame() {
        let mut d = TinyDisplay::new(280, 480);
        render(&mut d, &view()).expect("home render");
        let inked = d.pixels.iter().filter(|&&p| p != Gray4::WHITE).count();
        assert!(inked > 0, "home must draw something");
    }

    #[test]
    fn nav_selection_changes_the_frame() {
        let mut a = TinyDisplay::new(280, 480);
        let mut b = TinyDisplay::new(280, 480);
        render(
            &mut a,
            &HomeView {
                selected: 0,
                ..view()
            },
        )
        .expect("a");
        render(
            &mut b,
            &HomeView {
                selected: 3,
                ..view()
            },
        )
        .expect("b");
        assert_ne!(
            a.pixels, b.pixels,
            "a different nav row must render differently"
        );
    }
}
