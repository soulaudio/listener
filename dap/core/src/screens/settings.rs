//! The settings screen — a "Settings" title over a list of rows, each a label
//! with a right-aligned control, matching the E-Ink Player reference.
//!
//! Two control kinds: a [`Toggle`] pill for boolean options (Dark mode, Play
//! through folders, …) and a hollow [`Dot`] disclosure marker for rows that open
//! a sub-screen (Bluetooth, Turn off after, Backlight). The six rows are a fixed,
//! heterogeneous column (mixed row types in one tuple — no `List`, since the
//! control type differs per row). All labels go through [`i18n`].

use eink_ui::{col, row, Align, Dot, Space, Spacer, Text, TextScale, Theme, Toggle, Widget};
use embedded_graphics::prelude::*;

use crate::display::{DisplayError, Gray4};
use crate::i18n::{self, Msg};

/// Draw the settings screen onto `d`.
///
/// # Errors
/// [`DisplayError::Bus`] if a draw call into `d` fails (see
/// [`crate::screens::now_playing::render`] for why `D::Error` maps to `Bus`).
pub fn render<D: DrawTarget<Color = Gray4>>(d: &mut D) -> Result<(), DisplayError> {
    d.clear(Gray4::WHITE).map_err(|_| DisplayError::Bus)?;

    let toggle_row = |msg: Msg, on: bool| {
        row((
            Text::new(i18n::t(msg)).scale(TextScale::Body),
            Spacer::new(),
            Toggle::new(on),
        ))
        .align(Align::Center)
    };
    let nav_row = |msg: Msg| {
        row((
            Text::new(i18n::t(msg)).scale(TextScale::Body),
            Spacer::new(),
            Dot::new(false),
        ))
        .align(Align::Center)
    };

    let list = col((
        nav_row(Msg::SettingsBluetooth),
        toggle_row(Msg::SettingsDarkMode, false),
        toggle_row(Msg::SettingsPlayThroughFolders, true),
        nav_row(Msg::SettingsTurnOffAfter),
        nav_row(Msg::SettingsBacklight),
        toggle_row(Msg::SettingsNoRedirects, false),
    ))
    .gap(Space::Md)
    .align(Align::Stretch);

    let screen = col((
        Text::new(i18n::t(Msg::Settings)).scale(TextScale::Display),
        list,
    ))
    .align(Align::Stretch)
    .padding(Space::Md)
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

    #[test]
    fn settings_renders_non_blank() {
        let mut d = TinyDisplay::new(280, 480);
        render(&mut d).expect("settings render");
        let inked = d.pixels.iter().filter(|&&p| p != Gray4::WHITE).count();
        assert!(inked > 0, "settings must draw its rows + controls");
    }
}
