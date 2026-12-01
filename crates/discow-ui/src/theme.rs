use std::borrow::Cow;

use gpui::{Background, Hsla, Pixels, linear_color_stop, linear_gradient, px, rgb};

/// Flat dark theme palette, typography scale, and formatting utilities for `discow-ui`.
pub struct DiscowTheme;

impl DiscowTheme {
    pub const FONT_FAMILY: &'static str = "Inter";
    pub const FONT_MONO: &'static str = "JetBrains Mono";

    /// Typography scale (in pixels) tuned for Inter on desktop displays.
    pub const TEXT_XS: f32 = 12.0;
    pub const TEXT_SM: f32 = 13.5;
    pub const TEXT_MD: f32 = 14.5;
    pub const TEXT_LG: f32 = 16.0;
    pub const TEXT_XL: f32 = 19.0;

    pub const SECTION_RADIUS: f32 = 12.0;
    pub const SECTION_GAP: f32 = 8.0;

    // Tailwind CSS Neutral dark palette (floating section-based layout)
    pub const BG_SHELL: u32 = 0x050505;        // outer window shell behind sections
    pub const BG_CANVAS: u32 = 0x121212;       // section surface
    pub const BG_SIDEBAR: u32 = 0x121212;      // sidebar section surface (matches dashboard)
    pub const BG_SELECTED_ROW: u32 = 0x181818; // subtle selected row tint
    pub const BG_HOVER: u32 = 0x1E1E1E;        // hover surface
    pub const BG_ACTIVE_ROW: u32 = 0x262626;   // neutral-800
    pub const BORDER_HAIRLINE: u32 = 0x262626; // neutral-800
    pub const BORDER_SUBTLE_ACTIVE: u32 = 0x404040; // neutral-700
    pub const TEXT_PRIMARY: u32 = 0xF5F5F5;    // neutral-100
    pub const TEXT_MUTED: u32 = 0xA3A3A3;      // neutral-400
    pub const TEXT_DIM: u32 = 0x737373;        // neutral-500

    pub const COLOR_USER: u32 = 0x3B82F6;
    #[allow(dead_code)]
    pub const COLOR_CYAN: u32 = 0x06B6D4;
    pub const COLOR_CLEANABLE: u32 = 0xF59E0B;
    pub const COLOR_READONLY: u32 = 0x737373;  // neutral-500
    pub const COLOR_FREE: u32 = 0x10B981;
    pub const COLOR_BAR_FREE: u32 = 0xE5E5E5;  // neutral-200
    pub const COLOR_DANGER: u32 = 0xEF4444;

    pub fn color(hex: u32) -> Hsla {
        rgb(hex).into()
    }

    /// Vertical gradient (lighter top -> darker base) for primary blue buttons.
    pub fn primary_button_bg() -> Background {
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0x3B82F6), 0.0),
            linear_color_stop(rgb(0x1D4ED8), 1.0),
        )
    }

    /// Vertical gradient (lighter top -> darker base) for danger red buttons.
    pub fn danger_button_bg() -> Background {
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0xEF4444), 0.0),
            linear_color_stop(rgb(0xB91C1C), 1.0),
        )
    }

    /// Vertical gradient (lighter top -> darker base) for secondary dark buttons.
    pub fn secondary_button_bg() -> Background {
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0x262626), 0.0),
            linear_color_stop(rgb(0x171717), 1.0),
        )
    }

    pub fn text_xs() -> Pixels {
        px(Self::TEXT_XS)
    }

    pub fn text_sm() -> Pixels {
        px(Self::TEXT_SM)
    }

    pub fn text_md() -> Pixels {
        px(Self::TEXT_MD)
    }

    pub fn text_lg() -> Pixels {
        px(Self::TEXT_LG)
    }

    pub fn text_xl() -> Pixels {
        px(Self::TEXT_XL)
    }

    /// Embedded Inter and JetBrains Mono font weights registered with GPUI's `TextSystem` on startup.
    pub fn embedded_fonts() -> Vec<Cow<'static, [u8]>> {
        vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Regular.ttf")),
            Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Medium.ttf")),
            Cow::Borrowed(include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
            Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Bold.ttf")),
            Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf")),
            Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf")),
            Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-SemiBold.ttf")),
        ]
    }
}

/// Formats an integer count with thousands separators (e.g. `1,657,916`).
pub fn format_count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (digits.len() - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Formats a byte count into a human-readable string (`B`, `KB`, `MB`, `GB`, `TB`, `PB`).
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    const KIB: f64 = 1024.0;

    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64 / KIB;
    let mut unit_idx = 0;

    while value >= KIB && unit_idx + 1 < UNITS.len() {
        value /= KIB;
        unit_idx += 1;
    }

    let unit = UNITS[unit_idx];
    if value < 10.0 {
        format!("{value:.2} {unit}")
    } else if value < 100.0 {
        format!("{value:.1} {unit}")
    } else {
        format!("{value:.0} {unit}")
    }
}

#[cfg(test)]
mod tests {
    use super::{DiscowTheme, format_bytes};

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.50 KB");
        assert_eq!(format_bytes(24 * 1024 * 1024 * 1024), "24.0 GB");
        let tb_1_10 = ((1.10_f64) * 1024.0 * 1024.0 * 1024.0 * 1024.0).round() as u64;
        assert_eq!(format_bytes(tb_1_10), "1.10 TB");
    }

    #[test]
    fn test_embedded_fonts_are_valid_ttf() {
        let fonts = DiscowTheme::embedded_fonts();
        assert_eq!(fonts.len(), 7);
        for font in fonts {
            assert!(font.len() > 10_000, "font payload unexpectedly small");
            assert_eq!(
                &font[..4],
                &[0x00, 0x01, 0x00, 0x00],
                "expected TrueType sfnt header"
            );
        }
    }
}
