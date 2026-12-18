//! [`Flexible`] — wrap a child so a flex container grows it to fill leftover
//! main-axis space (CSS `flex-grow`).
//!
//! The container ignores a flexible child's intrinsic main-axis size and instead
//! hands it a share of the slack (see `draw_flex`), while the child's cross-axis
//! size still comes through. This is how a [`ProgressBar`](super::ProgressBar) —
//! which otherwise measures to the full available width — is stretched to exactly
//! the gap between two fixed labels in a row.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::Rectangle;

use crate::theme::Theme;
use crate::widget::{Constraints, DrawError, Size, Widget};

/// Wraps `child` with a flex grow factor so a [`Flex`](super::Flex) container
/// stretches it along the main axis. `Flexible::new` grows with weight `1`;
/// [`Flexible::grow`] weights it against other flexible siblings.
#[derive(Debug, Clone, Copy)]
pub struct Flexible<T> {
    child: T,
    grow: u32,
}

impl<T: Widget> Flexible<T> {
    /// Wrap `child` with grow factor `1`.
    #[must_use]
    pub const fn new(child: T) -> Self {
        Flexible { child, grow: 1 }
    }

    /// Set the grow factor (weight against other flexible siblings).
    #[must_use]
    pub const fn grow(mut self, grow: u32) -> Self {
        self.grow = grow;
        self
    }
}

impl<T: Widget> Widget for Flexible<T> {
    fn measure(&self, limits: Constraints, theme: &Theme) -> Size {
        // The container ignores the main-axis extent for a flexible child; the
        // cross-axis extent (e.g. a bar's thickness) still flows through.
        self.child.measure(limits, theme)
    }

    fn flex(&self) -> u32 {
        self.grow
    }

    fn draw<D: DrawTarget<Color = Gray4>>(
        &self,
        target: &mut D,
        rect: Rectangle,
        theme: &Theme,
    ) -> Result<(), DrawError<D::Error>> {
        self.child.draw(target, rect, theme)
    }
}
