//! The widget library. Leaves: [`Text`], [`Container`], [`Spacer`],
//! [`ProgressBar`], [`Button`], [`Icon`] (vector glyphs), and [`Image`] (the one
//! raster leaf, for baked artwork). Flexbox containers: [`Flex`] (via [`row`] /
//! [`col`]) and [`Stack`]. The browse primitive: [`List`]. An `alloc`-gated
//! owned-text `Label` follows in a later phase.

mod avatar;
mod battery;
mod button;
mod container;
mod cover;
mod dot;
mod flex;
mod flexible;
mod icon;
mod image;
mod list;
mod progress;
mod spacer;
mod stack;
mod text;
mod toggle;

pub use avatar::Avatar;
pub use battery::Battery;
pub use button::Button;
pub use container::Container;
pub use cover::Cover;
pub use dot::Dot;
pub use flex::{col, row, Flex};
pub use flexible::Flexible;
pub use icon::{Glyph, Icon};
pub use image::Image;
pub use list::List;
pub use progress::ProgressBar;
pub use spacer::Spacer;
pub use stack::Stack;
pub use text::Text;
pub use toggle::Toggle;
