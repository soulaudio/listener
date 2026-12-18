//! [`Text`] — a single line of styled text, the toolkit's basic leaf widget.
//!
//! Rendered with a proportional **Helvetica** face via `u8g2-fonts` (bitmap
//! glyphs, `no_std`/no-alloc), chosen per [`TextScale`]: regular Helvetica for
//! Caption/Body, bold Helvetica for Title/Display. This replaces the earlier
//! monospace `embedded-graphics` `MonoFont` so the UI matches the reference's
//! proportional type.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::Rectangle;
use u8g2_fonts::types::{FontColor, VerticalPosition};
use u8g2_fonts::{fonts, Error, Font, FontRenderer};

use crate::theme::{Role, TextScale, Theme};
use crate::widget::{Constraints, DrawError, Size, Widget};

/// A single line of text rendered with a [`TextScale`] font at a [`Role`]
/// color.
///
/// `Text` borrows its content (`&'a str`) and carries no allocation, so it
/// is usable in the default no-alloc build. Construct with [`Text::new`]
/// and chain [`Text::scale`] / [`Text::role`] to style it; both default to
/// [`TextScale::Body`] / [`Role::Ink`].
///
/// # Examples
///
/// ```
/// use eink_ui::{Role, Text, TextScale};
///
/// let label = Text::new("Now Playing").scale(TextScale::Title).role(Role::Ink);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Text<'a> {
    content: &'a str,
    scale: TextScale,
    role: Role,
}

impl<'a> Text<'a> {
    /// Create a `Text` widget over `content`, defaulting to
    /// [`TextScale::Body`] / [`Role::Ink`].
    #[must_use]
    pub const fn new(content: &'a str) -> Self {
        Text {
            content,
            scale: TextScale::Body,
            role: Role::Ink,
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

impl<'a> Widget for Text<'a> {
    fn measure(&self, limits: Constraints, _theme: &Theme) -> Size {
        let w = match self.scale {
            TextScale::Caption => advance_width::<fonts::u8g2_font_helvR10_tf>(self.content),
            TextScale::Body => advance_width::<fonts::u8g2_font_helvR12_tf>(self.content),
            TextScale::Title => advance_width::<fonts::u8g2_font_helvB14_tf>(self.content),
            TextScale::Display => advance_width::<fonts::u8g2_font_helvB18_tf>(self.content),
        };
        limits.clamp(Size::new(w, line_height(self.scale)))
    }

    fn draw<D: DrawTarget<Color = Gray4>>(
        &self,
        target: &mut D,
        rect: Rectangle,
        theme: &Theme,
    ) -> Result<(), DrawError<D::Error>> {
        let color = theme.color(self.role);
        let pos = rect.top_left;
        match self.scale {
            TextScale::Caption => {
                render_line::<fonts::u8g2_font_helvR10_tf, D>(self.content, pos, color, target)
            }
            TextScale::Body => {
                render_line::<fonts::u8g2_font_helvR12_tf, D>(self.content, pos, color, target)
            }
            TextScale::Title => {
                render_line::<fonts::u8g2_font_helvB14_tf, D>(self.content, pos, color, target)
            }
            TextScale::Display => {
                render_line::<fonts::u8g2_font_helvB18_tf, D>(self.content, pos, color, target)
            }
        }
    }
}
