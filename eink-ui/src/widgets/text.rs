//! [`Text`] — a single line of styled text, the toolkit's basic leaf widget.
//!
//! Rendered with a proportional **Helvetica** face via `u8g2-fonts` (bitmap
//! glyphs, `no_std`/no-alloc), chosen per [`TextScale`]: regular Helvetica for
//! Caption/Body, bold Helvetica for Title/Display. [`Text::italic`] slants the
//! glyphs to the right with a faux-italic shear (u8g2's Helvetica has no true
//! italic face), which composes with the bold faces to give bold-italic.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{Dimensions, Point};
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::Pixel;
use u8g2_fonts::types::{FontColor, VerticalPosition};
use u8g2_fonts::{fonts, Error, Font, FontRenderer};

use crate::theme::{Role, TextScale, Theme};
use crate::widget::{Constraints, DrawError, Size, Widget};

/// A single line of text rendered with a [`TextScale`] font at a [`Role`]
/// color, optionally [`italic`](Text::italic).
///
/// `Text` borrows its content (`&'a str`) and carries no allocation, so it
/// is usable in the default no-alloc build. Construct with [`Text::new`]
/// and chain [`Text::scale`] / [`Text::role`] / [`Text::italic`] to style it.
///
/// # Examples
///
/// ```
/// use eink_ui::{Role, Text, TextScale};
///
/// let label = Text::new("Now Playing").scale(TextScale::Title).role(Role::Ink);
/// let artist = Text::new("Yin Yin").italic();
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Text<'a> {
    content: &'a str,
    scale: TextScale,
    role: Role,
    italic: bool,
    /// `0` = single line (clip); `n > 0` = word-wrap up to `n` lines.
    wrap_lines: u16,
}

impl<'a> Text<'a> {
    /// Create a `Text` widget over `content`, defaulting to
    /// [`TextScale::Body`] / [`Role::Ink`], upright, single-line.
    #[must_use]
    pub const fn new(content: &'a str) -> Self {
        Text {
            content,
            scale: TextScale::Body,
            role: Role::Ink,
            italic: false,
            wrap_lines: 0,
        }
    }

    /// Set the typography scale.
    #[must_use]
    pub const fn scale(mut self, scale: TextScale) -> Self {
        self.scale = scale;
        self
    }

    /// Set the color role.
    #[must_use]
    pub const fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// Render the glyphs slanted (faux-italic).
    #[must_use]
    pub const fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    /// Word-wrap across up to `lines` lines (to the draw rect's width) instead of
    /// clipping to a single line. Reserves `lines` line-heights of vertical space.
    /// Place the `Text` in a [`Flexible`](super::Flexible) (or give it a bounded
    /// width) so it wraps to the intended width rather than its natural one.
    #[must_use]
    pub const fn wrap(mut self, lines: u16) -> Self {
        self.wrap_lines = lines;
        self
    }
}

/// Line box reserved per scale (pixels) — held constant per scale so rows align
/// regardless of a given string's ascenders/descenders. Roughly the Helvetica
/// face's full em height.
const fn line_height(scale: TextScale) -> u32 {
    match scale {
        TextScale::Caption => 14,
        TextScale::Body => 16,
        TextScale::Title => 19,
        TextScale::Display => 24,
    }
}

/// Faux-italic slant denominator: a pixel `dy` above the baseline shifts right by
/// `dy / SLANT_DEN`. `4` ≈ 14° — a legible italic lean at these sizes.
const SLANT_DEN: i32 = 4;

/// Advance width of `content` in Helvetica face `F` (0 if empty / unmeasurable).
fn advance_width<F: Font>(content: &str) -> u32 {
    if content.is_empty() {
        return 0;
    }
    FontRenderer::new::<F>()
        .get_rendered_dimensions(content, Point::zero(), VerticalPosition::Top)
        .ok()
        .map(|d| u32::try_from(d.advance.x.max(0)).unwrap_or(0))
        .unwrap_or(0)
}

/// Render `content` in Helvetica face `F` at `pos` (top-left), `color`. A glyph
/// the face lacks is skipped rather than failing the frame; only a real target
/// (bus) error propagates.
fn render_line<F, D>(
    content: &str,
    pos: Point,
    color: Gray4,
    target: &mut D,
) -> Result<(), DrawError<D::Error>>
where
    F: Font,
    D: DrawTarget<Color = Gray4>,
{
    match FontRenderer::new::<F>().render(
        content,
        pos,
        VerticalPosition::Top,
        FontColor::Transparent(color),
        target,
    ) {
        Ok(_) => Ok(()),
        Err(Error::DisplayError(e)) => Err(DrawError::Target(e)),
        // GlyphNotFound / unsupported background: best-effort, skip.
        Err(_) => Ok(()),
    }
}

/// Word-wrap `content` into `rect` (left-aligned) in face `F`, up to `max_lines`
/// lines. Breaks on ASCII spaces; a word wider than the line overflows rather
/// than splitting mid-word; lines past `max_lines` are dropped.
fn wrap_line<F, D>(
    content: &str,
    rect: Rectangle,
    color: Gray4,
    line_h: u32,
    max_lines: u32,
    target: &mut D,
) -> Result<(), DrawError<D::Error>>
where
    F: Font,
    D: DrawTarget<Color = Gray4>,
{
    let max_w = rect.size.width;
    let x = rect.top_left.x;
    let step = i32::try_from(line_h).unwrap_or(0);
    let mut y = rect.top_left.y;
    let mut lines: u32 = 0;
    let mut line_start = 0usize; // byte offset where the current line begins
    let mut line_end = 0usize; // end of the last word accepted onto the line
    let mut offset = 0usize; // running byte offset into `content`

    for word in content.split(' ') {
        let word_start = offset;
        let word_end = offset + word.len();
        offset = word_end + 1; // step past the single separating space
        if word.is_empty() {
            continue; // consecutive spaces
        }
        let fits = advance_width::<F>(&content[line_start..word_end]) <= max_w;
        if fits || line_end == line_start {
            // Accept the word (force the first word even if it overflows).
            line_end = word_end;
        } else {
            render_line::<F, D>(
                &content[line_start..line_end],
                Point::new(x, y),
                color,
                target,
            )?;
            y = y.saturating_add(step);
            lines += 1;
            if lines >= max_lines {
                return Ok(()); // out of lines: drop the rest
            }
            line_start = word_start;
            line_end = word_end;
        }
    }
    if line_start < line_end && lines < max_lines {
        render_line::<F, D>(
            &content[line_start..line_end],
            Point::new(x, y),
            color,
            target,
        )?;
    }
    Ok(())
}

/// Dispatch a word-wrap to the Helvetica face for `scale`.
fn wrap_scaled<D>(
    scale: TextScale,
    content: &str,
    rect: Rectangle,
    color: Gray4,
    max_lines: u32,
    target: &mut D,
) -> Result<(), DrawError<D::Error>>
where
    D: DrawTarget<Color = Gray4>,
{
    let line_h = line_height(scale);
    match scale {
        TextScale::Caption => wrap_line::<fonts::u8g2_font_helvR10_tf, D>(
            content, rect, color, line_h, max_lines, target,
        ),
        TextScale::Body => wrap_line::<fonts::u8g2_font_helvR12_tf, D>(
            content, rect, color, line_h, max_lines, target,
        ),
        TextScale::Title => wrap_line::<fonts::u8g2_font_helvB14_tf, D>(
            content, rect, color, line_h, max_lines, target,
        ),
        TextScale::Display => wrap_line::<fonts::u8g2_font_helvB18_tf, D>(
            content, rect, color, line_h, max_lines, target,
        ),
    }
}

/// Draw `content` in face `F` at `rect`'s top-left, truncating with an ellipsis
/// if it is wider than `rect`. Renders the longest char-aligned prefix that
/// leaves room for `"..."`, then the ellipsis.
fn draw_fitted<F, T>(
    content: &str,
    rect: Rectangle,
    color: Gray4,
    target: &mut T,
) -> Result<(), DrawError<T::Error>>
where
    F: Font,
    T: DrawTarget<Color = Gray4>,
{
    let pos = rect.top_left;
    let max_w = rect.size.width;
    if advance_width::<F>(content) <= max_w {
        return render_line::<F, T>(content, pos, color, target);
    }
    const ELL: &str = "...";
    let ell_w = advance_width::<F>(ELL);
    let avail = max_w.saturating_sub(ell_w);
    // Largest prefix (whole chars) whose advance still fits in `avail`.
    let mut end = 0usize;
    for (i, ch) in content.char_indices() {
        let next = i + ch.len_utf8();
        if advance_width::<F>(&content[..next]) <= avail {
            end = next;
        } else {
            break;
        }
    }
    render_line::<F, T>(&content[..end], pos, color, target)?;
    let ell_x = pos
        .x
        .saturating_add(i32::try_from(advance_width::<F>(&content[..end])).unwrap_or(0));
    render_line::<F, T>(ELL, Point::new(ell_x, pos.y), color, target)
}

/// Dispatch a truncating single-line draw to the Helvetica face for `scale`.
fn fitted_scaled<T>(
    scale: TextScale,
    content: &str,
    rect: Rectangle,
    color: Gray4,
    target: &mut T,
) -> Result<(), DrawError<T::Error>>
where
    T: DrawTarget<Color = Gray4>,
{
    match scale {
        TextScale::Caption => {
            draw_fitted::<fonts::u8g2_font_helvR10_tf, T>(content, rect, color, target)
        }
        TextScale::Body => {
            draw_fitted::<fonts::u8g2_font_helvR12_tf, T>(content, rect, color, target)
        }
        TextScale::Title => {
            draw_fitted::<fonts::u8g2_font_helvB14_tf, T>(content, rect, color, target)
        }
        TextScale::Display => {
            draw_fitted::<fonts::u8g2_font_helvB18_tf, T>(content, rect, color, target)
        }
    }
}

/// A [`DrawTarget`] wrapper that slants everything drawn through it to the right
/// (faux-italic): a pixel `dy` pixels above `pivot_y` is shifted right by
/// `dy / SLANT_DEN`. Overriding only `draw_iter` is enough — the default
/// `fill_contiguous`/`fill_solid` route through it.
struct Shear<'a, D> {
    inner: &'a mut D,
    pivot_y: i32,
}

impl<D: Dimensions> Dimensions for Shear<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

impl<D: DrawTarget<Color = Gray4>> DrawTarget for Shear<'_, D> {
    type Color = Gray4;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Gray4>>,
    {
        let pivot = self.pivot_y;
        self.inner
            .draw_iter(pixels.into_iter().map(move |Pixel(p, c)| {
                let dx = (pivot - p.y) / SLANT_DEN;
                Pixel(Point::new(p.x + dx, p.y), c)
            }))
    }
}

impl<'a> Widget for Text<'a> {
    fn measure(&self, limits: Constraints, _theme: &Theme) -> Size {
        let w = match self.scale {
            TextScale::Caption => advance_width::<fonts::u8g2_font_helvR10_tf>(self.content),
            TextScale::Body => advance_width::<fonts::u8g2_font_helvR12_tf>(self.content),
            TextScale::Title => advance_width::<fonts::u8g2_font_helvB14_tf>(self.content),
            TextScale::Display => advance_width::<fonts::u8g2_font_helvB18_tf>(self.content),
        };
        let h = line_height(self.scale);
        if self.wrap_lines > 0 {
            // Reserve N lines; the real wrap happens against the draw rect's width.
            let total_h = h.saturating_mul(u32::from(self.wrap_lines));
            return limits.clamp(Size::new(w, total_h));
        }
        // Italic leans the top right; reserve that extra advance so it never clips.
        let lean = if self.italic {
            u32::try_from(h.max(1) as i32 / SLANT_DEN).unwrap_or(0)
        } else {
            0
        };
        limits.clamp(Size::new(w.saturating_add(lean), h))
    }

    fn draw<D: DrawTarget<Color = Gray4>>(
        &self,
        target: &mut D,
        rect: Rectangle,
        theme: &Theme,
    ) -> Result<(), DrawError<D::Error>> {
        let color = theme.color(self.role);
        if self.wrap_lines > 0 {
            return wrap_scaled(
                self.scale,
                self.content,
                rect,
                color,
                u32::from(self.wrap_lines),
                target,
            );
        }
        if self.italic {
            // Pivot at the line's baseline-ish bottom so the top leans right.
            let pivot_y = rect.top_left.y + i32::try_from(line_height(self.scale)).unwrap_or(0);
            let mut shear = Shear {
                inner: target,
                pivot_y,
            };
            fitted_scaled(self.scale, self.content, rect, color, &mut shear)
        } else {
            fitted_scaled(self.scale, self.content, rect, color, target)
        }
    }
}
