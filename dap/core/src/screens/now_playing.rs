//! The Now-Playing screen — modeled 1:1 on the E-Ink Player reference.
//!
//! Top to bottom: a "Now Playing" header with repeat/shuffle action icons, the
//! album title as a muted subtitle, a large [`Cover`] of the artwork, a progress
//! bar with an elapsed/total readout, and the track title + artist centered
//! below.
//!
//! Every field on [`NowPlayingView`] is computed fresh each frame; the elapsed
//! and total times are formatted into stack `heapless::String` buffers and
//! borrowed by `eink_ui::Text` for the draw only (no per-frame allocation — this
//! crate is `no_std`/no-alloc on target). One immediate-mode widget tree per
//! frame. (The cover is a placeholder until the art pipeline lands.)

use core::fmt::Write as _;

use eink_ui::{
    col, row, Align, Cover, Flexible, Glyph, Icon, ProgressBar, Role, Space, Spacer, Text,
    TextScale, Theme, Widget,
};
use embedded_graphics::prelude::*;
use heapless::String;

use crate::display::{DisplayError, Gray4};

/// Cover-art size in the now-playing screen, pixels (near the full panel width).
const COVER_PX: u32 = 248;
/// Header action-icon size, pixels.
const ACTION_ICON: u32 = 18;

/// Everything [`render`] needs to draw one frame of the Now-Playing screen.
/// Built fresh by the caller (typically [`crate::app::App::render`]) from the
/// player state at that moment — not retained state of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NowPlayingView<'a> {
    /// Track title, shown centered below the progress bar.
    pub title: &'a str,
    /// Album title, shown as a muted subtitle under the header.
    pub album: &'a str,
    /// Artist, shown centered under the title.
    pub artist: &'a str,
    /// Cover-art bytes (`Gray4`, [`COVER_PX`] wide), or `None` for the placeholder.
    pub cover: Option<&'a [u8]>,
    /// Elapsed playback position, seconds.
    pub elapsed_s: u32,
    /// Track total duration, seconds (`0` if unknown).
    pub total_s: u32,
}

/// Draw `view` onto `d`.
///
/// # Errors
/// [`DisplayError::Bus`] if any draw call into `d` fails. `D::Error` (an
/// associated type with no fixed meaning) is mapped to `Bus` rather than
/// `Timeout`, since [`DisplayError`] has no generic "drawing failed" variant of
/// its own — and a failed in-memory draw is, for every real controller this
/// crate targets, a transfer/bus-level fault rather than a `BUSY`-line timeout.
/// Bound on [`DrawTarget`] rather than [`Display`](crate::display::Display) — it
/// only ever *draws* (the `render_calls_no_refresh_itself` test pins that), and
/// the looser bound is what lets [`App::render`](crate::app::App::render) draw
/// through an `eink_ui::refresh::DirtyTracker` wrapper to measure the dirty
/// region a partial refresh needs. Every `Display` still satisfies it.
pub fn render<D: DrawTarget<Color = Gray4>>(
    d: &mut D,
    view: &NowPlayingView<'_>,
) -> Result<(), DisplayError> {
    d.clear(Gray4::WHITE).map_err(|_| DisplayError::Bus)?;

    let mut elapsed_buf: String<8> = String::new();
    let _ = write_mmss(&mut elapsed_buf, view.elapsed_s);
    let mut total_buf: String<8> = String::new();
    let _ = write_mmss(&mut total_buf, view.total_s);

    let screen = col((
        // Header: title + repeat/shuffle action icons.
        row((
            Text::new(i18n_now_playing()).scale(TextScale::Display),
            Spacer::new(),
            Icon::new(Glyph::Repeat, ACTION_ICON).role(Role::Muted),
            Icon::new(Glyph::Shuffle, ACTION_ICON).role(Role::Muted),
        ))
        .gap(Space::Sm)
        .align(Align::Center),
        // Album subtitle (italic, per the reference).
        Text::new(view.album)
            .scale(TextScale::Body)
            .role(Role::Muted)
            .italic(),
        // Large cover artwork (centered within the stretched row).
        match view.cover {
            Some(data) => Cover::image(COVER_PX, data),
            None => Cover::new(COVER_PX),
        },
        // Inline progress: elapsed, a bar filling the middle, total.
        row((
            Text::new(&elapsed_buf)
                .scale(TextScale::Caption)
                .role(Role::Muted),
            Flexible::new(ProgressBar::new(view.elapsed_s, view.total_s).thickness(Space::Sm)),
            Text::new(&total_buf)
                .scale(TextScale::Caption)
                .role(Role::Muted),
        ))
        .gap(Space::Sm)
        .align(Align::Center),
        // Track title + artist, centered.
        col((
            Text::new(view.title).scale(TextScale::Display),
            Text::new(view.artist)
                .scale(TextScale::Body)
                .role(Role::Muted),
        ))
        .gap(Space::Xs)
        .align(Align::Center),
    ))
    .align(Align::Stretch)
    .padding(Space::Lg)
    .gap(Space::Md);

    let area = d.bounding_box();
    let theme = Theme::default();
    screen
        .draw(d, area, &theme)
        .map_err(|_| DisplayError::Bus)?;
    Ok(())
}

/// The localized "Now Playing" header string.
fn i18n_now_playing() -> &'static str {
    crate::i18n::t(crate::i18n::Msg::NowPlaying)
}

/// Format `secs` as `"M:SS"` into `buf` (minutes not zero-padded, matching the
/// reference "2:42"). Silently truncates (never panics) if `buf` is too small.
fn write_mmss(buf: &mut String<8>, secs: u32) -> core::fmt::Result {
    write!(buf, "{}:{:02}", secs / 60, secs % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny in-memory `Display`: a `Vec<Gray4>` big enough for these tests'
    /// assertions. Panics on out-of-bounds writes — fine here since the screen
    /// is drawn into this display's full bounds.
    struct TinyDisplay {
        width: u32,
        height: u32,
        pixels: std::vec::Vec<Gray4>,
        full_refresh_count: u32,
    }

    impl TinyDisplay {
        fn new(width: u32, height: u32) -> Self {
            Self {
                width,
                height,
                pixels: std::vec![Gray4::WHITE; (width * height) as usize],
                full_refresh_count: 0,
            }
        }
    }

    impl embedded_graphics::draw_target::DrawTarget for TinyDisplay {
        type Color = Gray4;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = embedded_graphics::Pixel<Self::Color>>,
        {
            for embedded_graphics::Pixel(point, color) in pixels {
                if point.x >= 0
                    && point.y >= 0
                    && (point.x as u32) < self.width
                    && (point.y as u32) < self.height
                {
                    let idx = point.y as u32 * self.width + point.x as u32;
                    self.pixels[idx as usize] = color;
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

    impl crate::display::EinkRefresh for TinyDisplay {
        fn full_refresh(&mut self) -> Result<(), DisplayError> {
            self.full_refresh_count += 1;
            Ok(())
        }
        fn partial_refresh(
            &mut self,
            _area: crate::display::Rectangle,
        ) -> Result<(), DisplayError> {
            Ok(())
        }
    }

    fn sample_view() -> NowPlayingView<'static> {
        NowPlayingView {
            title: "Alpaca Mountain",
            album: "The Rabbit That Hunts Tigers",
            artist: "Yin Yin",
            cover: None,
            elapsed_s: 162,
            total_s: 335,
        }
    }

    #[test]
    fn render_draws_a_non_blank_frame() {
        let mut d = TinyDisplay::new(280, 480);
        render(&mut d, &sample_view()).expect("render must succeed on a healthy display");
        let non_white = d.pixels.iter().filter(|&&p| p != Gray4::WHITE).count();
        assert!(
            non_white > 0,
            "render must leave at least one non-white pixel"
        );
    }

    #[test]
    fn render_differs_between_distinct_titles() {
        let mut a = TinyDisplay::new(280, 480);
        let mut b = TinyDisplay::new(280, 480);
        render(
            &mut a,
            &NowPlayingView {
                title: "Alpha",
                ..sample_view()
            },
        )
        .expect("render a");
        render(
            &mut b,
            &NowPlayingView {
                title: "Zulu Zulu",
                ..sample_view()
            },
        )
        .expect("render b");
        assert_ne!(a.pixels, b.pixels, "distinct titles must draw differently");
    }

    #[test]
    fn render_calls_no_refresh_itself() {
        // `render` only draws; committing the frame (`full_refresh`) is the
        // caller's job (`App::render` calls both).
        let mut d = TinyDisplay::new(280, 480);
        render(&mut d, &sample_view()).expect("render");
        assert_eq!(d.full_refresh_count, 0);
    }

    #[test]
    fn write_mmss_formats_minutes_and_seconds() {
        let mut buf: String<8> = String::new();
        write_mmss(&mut buf, 162).expect("fits");
        assert_eq!(buf.as_str(), "2:42");
    }

    #[test]
    fn write_mmss_zero_is_zero() {
        let mut buf: String<8> = String::new();
        write_mmss(&mut buf, 0).expect("fits");
        assert_eq!(buf.as_str(), "0:00");
    }
}
