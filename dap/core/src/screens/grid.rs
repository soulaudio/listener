//! The grid screen — Artists and Genres as a 2-column grid of circular tiles,
//! matching the E-Ink Player reference.
//!
//! The [content header](super::header::content_header) (axis title + action
//! icons) sits above a grid whose cells are each an [`Avatar`] circle over a
//! name + trailing selection [`Dot`]. Artists use a ring placeholder (photo
//! slot); genres use a filled disc (icon-in-circle slot). Cell rects are placed
//! by hand — a flexbox pass can't give two equal-width columns without flex
//! weights the toolkit doesn't expose — and the loop stops at the panel edge, so
//! only the visible rows are drawn (**virtualized**, like [`super::browse`]).
//!
//! `no_std`/no-alloc: no per-row allocation; each cell is drawn then discarded.

use eink_ui::{
    row, Align, Avatar, Constraints, Dot, Flexible, Role, Size, Space, Text, TextScale, Theme,
    Widget,
};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;

use crate::display::{DisplayError, Gray4};
use crate::i18n;
use crate::library::{Axis, Library, RowScratch};

/// Maximum cells considered per frame (the loop also stops at the panel edge).
pub const WINDOW: usize = 8;
/// Avatar diameter, pixels.
const AVATAR_PX: u32 = 96;
/// Columns in the grid.
const COLS: u32 = 2;
/// Reserved height for a cell's name row, pixels.
const NAME_H: u32 = 14;

/// Everything [`render`] needs to draw one grid page (Artists or Genres).
pub struct GridView<'a, L: Library + ?Sized> {
    /// Which axis — [`Axis::Artists`] (rings) or [`Axis::Genres`] (filled discs).
    pub axis: Axis,
    /// The library to read tiles from (sized or a `&dyn Library`).
    pub library: &'a L,
    /// Selected tile index, absolute within the axis.
    pub selected: usize,
    /// Index of the first visible tile — the virtualization scroll offset.
    pub scroll: usize,
    /// The focused header action icon (index into the action set), drawn selected;
    /// `None` when the grid — not the toolbar — has focus.
    pub header_focus: Option<usize>,
}

/// Draw `view` onto `d`.
///
/// # Errors
/// [`DisplayError::Bus`] if a draw call into `d` fails (see
/// [`crate::screens::now_playing::render`] for why `D::Error` maps to `Bus`).
pub fn render<D, L>(d: &mut D, view: &GridView<'_, L>) -> Result<(), DisplayError>
where
    D: DrawTarget<Color = Gray4>,
    L: Library + ?Sized,
{
    d.clear(Gray4::WHITE).map_err(|_| DisplayError::Bus)?;
    let theme = Theme::default();
    let area = d.bounding_box();
    let w = area.size.width;
    let h = area.size.height;

    let pad = theme.space(Space::Lg);
    let inner_w = w.saturating_sub(pad.saturating_mul(2));
    let pad_i = i32::try_from(pad).unwrap_or(0);

    // Header — grid axes keep the full action set (Grid/Sort/Search/Shuffle).
    let mut icons = super::header::action_icons();
    if let Some(f) = view.header_focus {
        if let Some(icon) = icons.get_mut(f) {
            *icon = icon.selected(true);
        }
    }
    let header = super::header::content_header(i18n::t(view.axis.heading()), &icons);
    let header_h = header
        .measure(Constraints::loose(Size::new(inner_w, h)), &theme)
        .h;
    let header_rect = Rectangle::new(
        Point::new(pad_i, pad_i),
        Size::new(inner_w, header_h).to_eg(),
    );
    header
        .draw(d, header_rect, &theme)
        .map_err(|_| DisplayError::Bus)?;

    // Grid geometry.
    let col_gap = theme.space(Space::Md);
    let row_gap = theme.space(Space::Lg);
    let text_gap = theme.space(Space::Xs);
    let cell_w = inner_w.saturating_sub(col_gap) / COLS;
    let cell_h = AVATAR_PX + text_gap + NAME_H;
    let grid_top = pad + header_h + theme.space(Space::Md);
    let filled = matches!(view.axis, Axis::Genres);

    // One reusable scratch: the grid draws each cell immediately then drops it, so
    // a resolved row need only outlive its own cell draw (no window to keep alive,
    // unlike `browse`). This also lets a lazy SD reader resolve straight into it.
    let mut scratch = RowScratch::new();
    for i in 0..WINDOW {
        let idx = view.scroll + i;
        if !view.library.row_into(view.axis, idx, &mut scratch) {
            break;
        }
        let r = scratch.as_row();
        let i_u = u32::try_from(i).unwrap_or(0);
        let col = i_u % COLS;
        let rown = i_u / COLS;
        let cx = pad + col * (cell_w + col_gap);
        let cy = grid_top + rown * (cell_h + row_gap);
        if cy + cell_h > h {
            break; // Virtualization: nothing more fits on the panel.
        }
        let cx_i = i32::try_from(cx).unwrap_or(0);
        let cy_i = i32::try_from(cy).unwrap_or(0);

        // Avatar circle, centered in the cell's top band. Genres are solid black
        // discs (the reference's icon-in-circle); artist rings stay muted.
        let avatar_role = if filled { Role::Ink } else { Role::Muted };
        let avatar_rect =
            Rectangle::new(Point::new(cx_i, cy_i), Size::new(cell_w, AVATAR_PX).to_eg());
        Avatar::new(AVATAR_PX)
            .filled(filled)
            .role(avatar_role)
            .draw(d, avatar_rect, &theme)
            .map_err(|_| DisplayError::Bus)?;

        // Name + trailing dot, across the cell width below the avatar.
        let name_y = cy_i + i32::try_from(AVATAR_PX + text_gap).unwrap_or(0);
        let name_rect = Rectangle::new(Point::new(cx_i, name_y), Size::new(cell_w, NAME_H).to_eg());
        // The name fills the cell (so it truncates rather than overrunning into
        // the neighbouring column), with the selection dot pinned to the right.
        row((
            Flexible::new(Text::new(r.name).scale(TextScale::Body)),
            // No tile reads as selected while the header toolbar has focus.
            Dot::new(idx == view.selected && view.header_focus.is_none()),
        ))
        .gap(Space::Xs)
        .align(Align::Center)
        .draw(d, name_rect, &theme)
        .map_err(|_| DisplayError::Bus)?;
    }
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

    fn render_axis(axis: Axis, selected: usize) -> TinyDisplay {
        let lib = FixtureLibrary;
        let mut d = TinyDisplay::new(280, 480);
        render(
            &mut d,
            &GridView {
                axis,
                library: &lib,
                selected,
                scroll: 0,
                header_focus: None,
            },
        )
        .expect("grid render");
        d
    }

    #[test]
    fn artists_grid_is_non_blank() {
        let d = render_axis(Axis::Artists, 1);
        let inked = d.pixels.iter().filter(|&&p| p != Gray4::WHITE).count();
        assert!(inked > 0, "grid must draw tiles");
    }

    #[test]
    fn genres_fill_more_ink_than_artist_rings() {
        // Filled genre discs put far more ink down than artist rings.
        let artists = render_axis(Axis::Artists, 0);
        let genres = render_axis(Axis::Genres, 0);
        let ink = |d: &TinyDisplay| d.pixels.iter().filter(|&&p| p != Gray4::WHITE).count();
        assert!(
            ink(&genres) > ink(&artists),
            "filled genre discs should ink more than artist rings"
        );
    }

    #[test]
    fn selection_changes_the_frame() {
        assert_ne!(
            render_axis(Axis::Artists, 0).pixels,
            render_axis(Axis::Artists, 3).pixels,
            "a different selection must render differently"
        );
    }
}
