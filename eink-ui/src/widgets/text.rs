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
}

impl<'a> Text<'a> {
    /// Create a `Text` widget over `content`, defaulting to
    /// [`TextScale::Body`] / [`Role::Ink`], upright.
    #[must_use]
    pub const fn new(content: &'a str) -> Self {
        Text {
            content,
            scale: TextScale::Body,
            role: Role::Ink,
            italic: false,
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

/// Dispatch `content` to the Helvetica face for `scale` and draw it into
/// `target` at `pos`. Generic over the target so the same path serves both the
/// panel and the [`Shear`] faux-italic wrapper.
fn draw_scaled<T>(
    scale: TextScale,
    content: &str,
    pos: Point,
    color: Gray4,
    target: &mut T,
) -> Result<(), DrawError<T::Error>>
where
    T: DrawTarget<Color = Gray4>,
{
    match scale {
        TextScale::Caption => {
            render_line::<fonts::u8g2_font_helvR10_tf, T>(content, pos, color, target)
        }
        TextScale::Body => {
            render_line::<fonts::u8g2_font_helvR12_tf, T>(content, pos, color, target)
        }
        TextScale::Title => {
            render_line::<fonts::u8g2_font_helvB14_tf, T>(content, pos, color, target)
        }
        TextScale::Display => {
            render_line::<fonts::u8g2_font_helvB18_tf, T>(content, pos, color, target)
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
        let pos = rect.top_left;
        if self.italic {
            // Pivot at the line's baseline-ish bottom so the top leans right.
            let pivot_y = rect.top_left.y + i32::try_from(line_height(self.scale)).unwrap_or(0);
            let mut shear = Shear {
                inner: target,
                pivot_y,
            };
            draw_scaled(self.scale, self.content, pos, color, &mut shear)
        } else {
            draw_scaled(self.scale, self.content, pos, color, target)
        }
    }
}
