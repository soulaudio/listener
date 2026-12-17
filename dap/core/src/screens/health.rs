//! The boot healthcheck error screen: shown when the boot doctor reports a
//! degraded or failed system (see [`crate::doctor`]).
//!
//! Layout, top to bottom: the Soul mark, a localized headline for the severity,
//! the diagnostic code (e.g. `E-STORAGE-02`) under its label, and a prompt to
//! open the Soul Audio Player companion app for the full report. The tone is
//! deliberately calm — this tells the user what to do, it does not alarm.
//!
//! Like the other [`crate::screens`] it renders against a generic
//! `DrawTarget<Color = Gray4>`, so it is host-golden-testable. Every string is a
//! [`Msg`]; the `code` is runtime data (like a track title), not a literal.

use embedded_graphics::prelude::*;

use eink_ui::{col, Align, Image, Role, Space, Text, TextScale, Theme, Widget};

use super::soul_mark::{SOUL_MARK_GRAY4, SOUL_MARK_WIDTH};
use crate::display::{DisplayError, Gray4};
use crate::i18n::{self, Msg};

/// Everything [`render`] needs to draw the healthcheck error screen. Built by the
/// caller from the boot [`SystemHealth`](crate::doctor::SystemHealth).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HealthView<'a> {
    /// The diagnostic code to display, e.g. `E-STORAGE-02`
    /// (from [`crate::doctor::SystemHealth::diagnostic_code`]).
    pub code: &'a str,
    /// `true` when the boot *failed* outright, `false` when it is merely degraded —
    /// this selects the headline.
    pub failed: bool,
}

/// Draw the healthcheck error screen onto `d`: the mark, a severity headline, the
/// diagnostic `code` under its label, and a prompt to open the companion app.
///
/// # Errors
/// [`DisplayError::Bus`] if a draw call into `d` fails (see
/// [`crate::screens::now_playing::render`] for why `D::Error` maps to `Bus`).
pub fn render<D: DrawTarget<Color = Gray4>>(
    d: &mut D,
    view: &HealthView<'_>,
) -> Result<(), DisplayError> {
    d.clear(Gray4::WHITE).map_err(|_| DisplayError::Bus)?;

    let headline = if view.failed {
        Msg::HealthNeedsAttention
    } else {
        Msg::HealthLimitedFeatures
    };

    let screen = col((
        Image::new(SOUL_MARK_GRAY4, SOUL_MARK_WIDTH),
        Text::new(i18n::t(headline)).scale(TextScale::Title),
        Text::new(i18n::t(Msg::HealthDiagnosticCode))
            .scale(TextScale::Caption)
            .role(Role::Muted),
        Text::new(view.code).scale(TextScale::Body),
        Text::new(i18n::t(Msg::HealthOpenPlayer))
            .scale(TextScale::Body)
            .role(Role::Muted),
    ))
    .padding(Space::Md)
    .gap(Space::Md)
    .align(Align::Center);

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
        fn inked(&self) -> usize {
            self.pixels.iter().filter(|&&p| p != Gray4::WHITE).count()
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

    fn frame(failed: bool) -> TinyDisplay {
        let mut d = TinyDisplay::new(280, 480);
        render(
            &mut d,
            &HealthView {
                code: "E-STORAGE-02",
                failed,
            },
        )
        .expect("render on a healthy display");
        d
    }

    #[test]
    fn draws_something_for_both_severities() {
        assert!(frame(true).inked() > 100, "failed screen must draw");
        assert!(frame(false).inked() > 100, "degraded screen must draw");
    }

    #[test]
    fn severity_changes_the_headline() {
        // The failed vs degraded headline differs, so the frames must differ.
        assert_ne!(
            frame(true).pixels,
            frame(false).pixels,
            "failed and degraded must render different headlines"
        );
    }
}
