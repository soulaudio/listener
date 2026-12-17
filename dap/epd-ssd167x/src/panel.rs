//! Panel descriptors — compile-time configuration for the SSD1677/SSD2677 driver.
//!
//! Each supported panel is a zero-sized type implementing [`Panel`], carrying its
//! geometry, scan direction, and waveform source as associated consts plus an
//! associated framebuffer type sized exactly for the panel. The driver
//! [`Ssd167x`](crate::Ssd167x) is generic over `P: Panel`.

/// 1bpp framebuffer byte count for a `w × h` panel, rows padded to whole bytes.
#[must_use]
pub const fn mono_len(w: u32, h: u32) -> usize {
    (w as usize).div_ceil(8) * (h as usize)
}

/// Build a "blank" (all-white, `0xFF`) fixed-size buffer. Safe const-generic blanket
/// impl over byte arrays — no `generic_const_exprs`, no unsafe.
pub trait Blank {
    /// All-white buffer (SSD1677 B/W RAM: `1` = white).
    fn blank() -> Self;
}
impl<const N: usize> Blank for [u8; N] {
    fn blank() -> Self {
        [0xFF; N]
    }
}

/// Color capability a panel's waveforms drive. v1 uses `Mono`; `Gray4` is reserved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    /// 1bpp black/white.
    Mono,
    /// 2bpp 4-level gray (reserved — not implemented in v1).
    Gray4,
}

/// The three MCU-loaded waveform tables for panels that drive LUTs via command `0x32`.
#[derive(Debug, Clone, Copy)]
pub struct PanelLuts {
    /// Full / grayscale-clear (GC) waveform.
    pub full: &'static [u8],
    /// Fast mono (DU) waveform.
    pub fast: &'static [u8],
    /// Partial mono (A2) waveform.
    pub partial: &'static [u8],
}

/// Compile-time description of an e-paper panel for the SSD1677/SSD2677 driver.
pub trait Panel {
    /// Visible width in pixels.
    const WIDTH: u32;
    /// Visible height in pixels.
    const HEIGHT: u32;
    /// Color capability (v1 drives `Mono` only).
    const COLOR_MODE: ColorMode;
    /// `true` when gates scan bottom-to-top, so `y_ram = HEIGHT-1-y` (GDEM0397T81P).
    const GATE_SCAN_REVERSED: bool;
    /// `true` when the panel's source outputs run right-to-left vs the driver's
    /// left-to-right RAM-X assumption, so the `DrawTarget` packs logical column `x`
    /// at framebuffer column `WIDTH-1-x` (horizontal mirror). Waveshare 3.7" needs
    /// this (hardware-confirmed 2026-12-16 via the e-ink emulator: the panel shows
    /// mirror_x of the logical image); GDEM0397T81P does not. The bulk
    /// `update_buffer` path assumes native-order data and does not apply it.
    const X_SCAN_REVERSED: bool;
    /// RAM-window X origin **in pixels** (0 unless the visible area is offset in
    /// controller RAM).
    const X_OFFSET: u8;
    /// Data-entry mode byte (command `0x11`). `0x01` = X+, Y− (matches reversed scan).
    const DATA_ENTRY_MODE: u8;
    /// `None` ⇒ controller OTP waveforms via mode-bytes; `Some` ⇒ MCU LUTs via `0x32`.
    const LUTS: Option<PanelLuts>;
    /// DisplayUpdateCtrl2 mode-byte for full refresh (OTP path).
    const OTP_FULL: u8;
    /// DisplayUpdateCtrl2 mode-byte for fast refresh (OTP path).
    const OTP_FAST: u8;
    /// DisplayUpdateCtrl2 mode-byte for partial refresh (OTP path).
    const OTP_PARTIAL: u8;
    /// Matching `eink-specs` descriptor, so hardware + sim/refresh descriptors can't drift.
    const SPEC: &'static eink_specs::DisplaySpec;
    /// Framebuffer sized exactly for this panel at 1bpp (`[u8; mono_len(W, H)]`).
    type Buffer: AsMut<[u8]> + AsRef<[u8]> + Blank;
}

/// Good Display GDEM0397T81P — 800×480 mono, SSD1677, OTP waveforms (production).
///
/// A behavior-preserving description of the original hardcoded driver.
pub struct Gdem0397t81p;
impl Panel for Gdem0397t81p {
    const WIDTH: u32 = 800;
    const HEIGHT: u32 = 480;
    const COLOR_MODE: ColorMode = ColorMode::Mono;
    const GATE_SCAN_REVERSED: bool = true;
    const X_SCAN_REVERSED: bool = false;
    const X_OFFSET: u8 = 0;
    const DATA_ENTRY_MODE: u8 = 0x01;
    const LUTS: Option<PanelLuts> = None;
    const OTP_FULL: u8 = 0xF7;
    const OTP_FAST: u8 = 0xC7;
    // DS-documented DisplayUpdateCtrl2 mode-2 display (Waveshare reuses 0xCF);
    // replaces undocumented 0xFC. hardware-validate.
    const OTP_PARTIAL: u8 = 0xCF;
    const SPEC: &'static eink_specs::DisplaySpec = &eink_specs::displays::GDEM0397T81P;
    type Buffer = [u8; 48_000];
}

/// Waveshare 3.7" 1-gray (B/W) waveform LUTs, from the public `waveshareteam/e-Paper`
/// C reference (`EPD_3in7.c`): `lut_1Gray_GC` (full), `lut_1Gray_DU` (fast),
/// `lut_1Gray_A2` (partial). 105 bytes each. GC + DU are verbatim; A2's frame-rate
/// bytes are tuned faster (0x22 → 0x88) — see the comment on that array.
#[rustfmt::skip]
const WS37_LUT_GC: [u8; 105] = [
    0x2A, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x05, 0x2A, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x2A, 0x15, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x05, 0x0A, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x02, 0x03, 0x0A, 0x00, 0x02, 0x06, 0x0A, 0x05, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x22, 0x22, 0x22, 0x22, 0x22,
];
#[rustfmt::skip]
const WS37_LUT_DU: [u8; 105] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x01, 0x2A, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x0A, 0x55, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x05, 0x05, 0x00, 0x05, 0x03, 0x05, 0x05, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x22, 0x22, 0x22, 0x22, 0x22,
];
#[rustfmt::skip]
const WS37_LUT_A2: [u8; 105] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x0A, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    // TP[0C]=3, TP[0D]=5 → 8 drive frames (OEM shape kept — best contrast). Measured
    // 2026-12-17: reducing to 3 frames only cut BUSY 262→238 ms, so this A2 path is
    // dominated by a ~224 ms FIXED floor, NOT the frame count — so we keep 8 frames.
    0x00, 0x00, 0x03, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    // Frame-rate bytes [100..104]: 0x88 vs the OEM 0x22 — the one safe lever that helped
    // (382→262 ms, ~1.46x). ONLY the frame rate is changed from Waveshare's lut_1Gray_A2;
    // every voltage (VS) byte [0..49] is identical, so a refresh delivers strictly LESS
    // impulse than OEM and cannot over-drive the panel (worst case: cosmetic ghosting,
    // cleared by the periodic full refresh). The remaining ~224 ms fixed floor (vs
    // Fastwave's ~30 ms on the same silicon) is a measured follow-up — likely a separate
    // frame-rate register or the dual-plane path, not the LUT. See issue #107.
    0x88, 0x88, 0x88, 0x88, 0x88,
];

/// Bundled 3.7" 1-gray waveforms.
pub const WS37_1GRAY: PanelLuts = PanelLuts {
    full: &WS37_LUT_GC,
    fast: &WS37_LUT_DU,
    partial: &WS37_LUT_A2,
};

/// Waveshare 3.7" e-Paper HAT — 280×480 mono (v1), SSD1677, MCU-loaded 1-gray LUTs.
pub struct Waveshare37;
impl Panel for Waveshare37 {
    const WIDTH: u32 = 280;
    const HEIGHT: u32 = 480;
    const COLOR_MODE: ColorMode = ColorMode::Mono;
    const GATE_SCAN_REVERSED: bool = true;
    const X_SCAN_REVERSED: bool = true;
    const X_OFFSET: u8 = 0;
    const DATA_ENTRY_MODE: u8 = 0x01;
    const LUTS: Option<PanelLuts> = Some(WS37_1GRAY);
    const OTP_FULL: u8 = 0xF7;
    const OTP_FAST: u8 = 0xC7;
    // DS-documented DisplayUpdateCtrl2 mode-2 display (Waveshare reuses 0xCF);
    // replaces undocumented 0xFC. hardware-validate.
    const OTP_PARTIAL: u8 = 0xCF;
    const SPEC: &'static eink_specs::DisplaySpec = &eink_specs::displays::WAVESHARE_37;
    type Buffer = [u8; 16_800];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mono_len_rounds_rows_to_whole_bytes() {
        assert_eq!(mono_len(800, 480), 48_000); // 100 bytes/row
        assert_eq!(mono_len(280, 480), 16_800); // 35 bytes/row (280/8 exact)
        assert_eq!(mono_len(250, 122), 32 * 122); // 250 -> 32 bytes/row (rounds up)
    }

    #[test]
    fn blank_fills_white() {
        let b: [u8; 4] = Blank::blank();
        assert_eq!(b, [0xFF; 4]);
    }

    #[test]
    // GATE_SCAN_REVERSED is a plain `bool` assoc const; this intentionally pins
    // its compile-time value for GDEM0397T81P (clippy sees it as "constant").
    #[allow(clippy::assertions_on_constants)]
    fn gdem_panel_matches_production_geometry() {
        assert_eq!(Gdem0397t81p::WIDTH, 800);
        assert_eq!(Gdem0397t81p::HEIGHT, 480);
        assert_eq!(Gdem0397t81p::COLOR_MODE, ColorMode::Mono);
        assert!(Gdem0397t81p::GATE_SCAN_REVERSED);
        assert_eq!(Gdem0397t81p::DATA_ENTRY_MODE, 0x01);
        assert!(Gdem0397t81p::LUTS.is_none());
        assert_eq!(Gdem0397t81p::OTP_FULL, 0xF7);
        assert_eq!(Gdem0397t81p::OTP_PARTIAL, 0xCF);
        assert_eq!(
            core::mem::size_of::<<Gdem0397t81p as Panel>::Buffer>(),
            48_000
        );
    }

    #[test]
    #[allow(clippy::assertions_on_constants)]
    fn x_scan_reversed_only_for_waveshare37() {
        // Waveshare 3.7" source outputs run opposite the driver's left-to-right RAM-X
        // assumption — hardware-confirmed via the e-ink emulator (panel = mirror_x of
        // the logical image). GDEM0397T81P does not.
        assert!(Waveshare37::X_SCAN_REVERSED);
        assert!(!Gdem0397t81p::X_SCAN_REVERSED);
    }

    #[test]
    fn gdem_panel_does_not_drift_from_eink_specs() {
        assert_eq!(Gdem0397t81p::WIDTH, Gdem0397t81p::SPEC.width);
        assert_eq!(Gdem0397t81p::HEIGHT, Gdem0397t81p::SPEC.height);
    }

    #[test]
    fn waveshare37_geometry_and_buffer() {
        assert_eq!(Waveshare37::WIDTH, 280);
        assert_eq!(Waveshare37::HEIGHT, 480);
        assert_eq!(Waveshare37::COLOR_MODE, ColorMode::Mono);
        assert_eq!(
            core::mem::size_of::<<Waveshare37 as Panel>::Buffer>(),
            16_800
        );
        assert_eq!(mono_len(Waveshare37::WIDTH, Waveshare37::HEIGHT), 16_800);
    }

    #[test]
    fn waveshare37_has_three_105_byte_luts() {
        let luts = Waveshare37::LUTS.expect("dev panel drives MCU LUTs");
        assert_eq!(luts.full.len(), 105, "GC LUT is 105 bytes");
        assert_eq!(luts.fast.len(), 105, "DU LUT is 105 bytes");
        assert_eq!(luts.partial.len(), 105, "A2 LUT is 105 bytes");
    }

    #[test]
    fn waveshare37_does_not_drift_from_eink_specs() {
        assert_eq!(Waveshare37::WIDTH, Waveshare37::SPEC.width);
        assert_eq!(Waveshare37::HEIGHT, Waveshare37::SPEC.height);
    }
}
