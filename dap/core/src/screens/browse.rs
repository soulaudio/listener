//! The browse-list screen — one renderer shared by every list axis (Albums,
//! Songs, Playlists, …).
//!
//! Each page is the [content header](super::header::content_header) (the axis
//! title + the Grid/Sort/Search/Shuffle action icons) over a selectable,
//! **virtualized** list: the screen reads only the rows in the visible window
//! from a [`Library`], via `library.row_into(axis, scroll + i, &mut scratch)`, so
//! a huge library never materializes in RAM (and a lazy SD reader, which can't
//! hand back borrowed rows, resolves into the caller's scratch). Each row is two
//! lines — a bold `name` over a muted
//! `detail` (artist/year, "N songs", …), matching the reference.
//!
//! `no_std`/no-alloc: the visible row widgets live in a fixed-capacity stack
//! [`Vec`]. (Cover thumbnails per the reference are a follow-up once the art
//! pipeline lands.)

use eink_ui::{
    col, row, Align, Cover, Dot, Flex, Flexible, List, Role, Space, Text, TextScale, Theme, Widget,
};
use embedded_graphics::prelude::*;
use heapless::Vec;

use crate::display::{DisplayError, Gray4};
use crate::i18n;
use crate::library::{Axis, Library, RowScratch};

/// Rows materialized at once (the visible window). A 280×480 panel fits ~8
/// thumbnail rows under the header; the rest are reached by scrolling `scroll`.
pub const WINDOW: usize = 8;

/// Browse-row cover thumbnail size, pixels.
const THUMB_PX: u32 = 40;

/// Everything [`render`] needs to draw one browse page. The data comes from a
/// [`Library`] keyed by [`Axis`] — not a baked slice — so the same view drives
/// the sim's fixture and the device's SD index.
pub struct BrowseView<'a, L: Library + ?Sized> {
    /// Which library axis this page shows.
    pub axis: Axis,
    /// The library to read rows from (sized or a `&dyn Library`).
    pub library: &'a L,
    /// Selected row index, **absolute** within the axis (not window-relative).
    pub selected: usize,
    /// Index of the first visible row — the virtualization scroll offset.
    pub scroll: usize,
    /// Show a leading cover thumbnail per row (Albums). `false` for text-first
    /// lists like Songs, matching the reference.
    pub covers: bool,
    /// The focused header action icon (index into the *shown* action set for this
    /// axis), drawn selected; `None` when the list — not the toolbar — has focus.
    pub header_focus: Option<usize>,
}

/// A list row: a cover thumbnail, a flexible two-line name/detail block (which
/// fills the width between the cover and the dot, so long names truncate rather
/// than clip), and a trailing selection [`Dot`] (filled for the selected row).
type RowWidget<'a> = Flex<(Cover<'a>, Flexible<Flex<(Text<'a>, Text<'a>)>>, Dot)>;

/// Draw `view` onto `d`: the content header over the virtualized item window.
///
/// # Errors
/// [`DisplayError::Bus`] if a draw call into `d` fails (see
/// [`crate::screens::now_playing::render`] for why `D::Error` maps to `Bus`).
pub fn render<D, L>(d: &mut D, view: &BrowseView<'_, L>) -> Result<(), DisplayError>
where
    D: DrawTarget<Color = Gray4>,
    L: Library + ?Sized,
{
    d.clear(Gray4::WHITE).map_err(|_| DisplayError::Bus)?;

    // Resolve the visible window [scroll, scroll + WINDOW) into caller-owned
    // scratches FIRST — the `&mut` borrows are sequential and each ends before the
    // next — so a lazy SD reader (whose rows can't be borrowed from the library)
    // works exactly like the fixture. The row widgets below then borrow the
    // now-immutable scratches, and all `count` of them stay valid at once (the
    // list draws them together).
    let mut scratches: [RowScratch; WINDOW] = [RowScratch::new(); WINDOW];
    let mut count = 0;
    for (i, scratch) in scratches.iter_mut().enumerate() {
        if view.library.row_into(view.axis, view.scroll + i, scratch) {
            count += 1;
        } else {
            break;
        }
    }

    // Each row carries its own selection dot, so the list needs no highlight bar.
    let mut rows: Vec<RowWidget, WINDOW> = Vec::new();
    for (i, scratch) in scratches.iter().enumerate().take(count) {
        let idx = view.scroll + i;
        let r = scratch.as_row();
        // When the header toolbar has focus, the list is the inactive zone — no row
        // reads as selected, so the only highlight is the focused toolbar chip.
        let selected = idx == view.selected && view.header_focus.is_none();
        // The selected row's name is bold-italic; artists are italic throughout.
        let name = Text::new(r.name).scale(TextScale::Title);
        let name = if selected { name.italic() } else { name };
        let cover = if view.covers {
            match view.library.cover(view.axis, idx, THUMB_PX) {
                Some(data) => Cover::image(THUMB_PX, data),
                None => Cover::new(THUMB_PX),
            }
        } else {
            // No thumbnail (text-first list); a zero-size cover draws nothing.
            Cover::new(0)
        };
        let item = row((
            cover,
            Flexible::new(
                col((
                    name,
                    Text::new(r.detail.unwrap_or(""))
                        .scale(TextScale::Caption)
                        .role(Role::Muted)
                        .italic(),
                ))
                .gap(Space::Xs),
            ),
            Dot::new(selected),
        ))
        .gap(Space::Sm)
        .align(Align::Center);
        let _ = rows.push(item);
    }

    let list = List::new(rows.as_slice()).gap(Space::Md);

    // The Grid (view-toggle) icon only on the visual axes; Songs/Playlists are
    // list-only, so they drop it (Sort/Search/Shuffle), matching the reference.
    let mut icons = super::header::action_icons();
    // Albums shows the whole set; list-only axes drop the leading Grid icon.
    let start = usize::from(!matches!(view.axis, Axis::Albums));
    if let Some(f) = view.header_focus {
        if let Some(icon) = icons.get_mut(start + f) {
            *icon = icon.selected(true);
        }
    }
    let actions: &[_] = &icons[start..];
    let screen = col((
        super::header::content_header(i18n::t(view.axis.heading()), actions),
        list,
    ))
    .align(Align::Stretch)
    .padding(Space::Lg)
    .gap(Space::Lg);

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
    use crate::library::FixtureLibrary;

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

    fn render_albums(selected: usize, scroll: usize) -> TinyDisplay {
        let lib = FixtureLibrary;
        let mut d = TinyDisplay::new(280, 480);
        render(
            &mut d,
            &BrowseView {
                axis: Axis::Albums,
                library: &lib,
                selected,
                scroll,
                covers: true,
                header_focus: None,
            },
        )
        .expect("browse render");
        d
    }

    #[test]
    fn renders_a_non_blank_frame() {
        let d = render_albums(1, 0);
        let inked = d.pixels.iter().filter(|&&p| p != Gray4::WHITE).count();
        assert!(inked > 0, "browse page must draw its header + rows");
    }

    #[test]
    fn selection_changes_the_frame() {
        assert_ne!(
            render_albums(0, 0).pixels,
            render_albums(2, 0).pixels,
            "a different selection must render differently"
        );
    }

    #[test]
    fn scrolling_shows_a_different_window() {
        // With a scroll offset the materialized rows differ (virtualization).
        assert_ne!(
            render_albums(0, 0).pixels,
            render_albums(0, 2).pixels,
            "scrolling must change which rows are drawn"
        );
    }
}
