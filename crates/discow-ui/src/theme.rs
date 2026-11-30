use gpui::{Hsla, rgb};

/// Flat dark theme palette and formatting utilities for `discow-ui`.
pub struct DiscowTheme;

impl DiscowTheme {
    pub const BG_CANVAS: u32 = 0x0E1015;
    pub const BG_HOVER: u32 = 0x161A23;
    pub const BG_ACTIVE_ROW: u32 = 0x1B202B;
    pub const BORDER_HAIRLINE: u32 = 0x1E2430;
    pub const TEXT_PRIMARY: u32 = 0xF1F5F9;
    pub const TEXT_MUTED: u32 = 0x94A3B8;
    pub const TEXT_DIM: u32 = 0x64748B;

    pub const COLOR_USER: u32 = 0x3B82F6;
    #[allow(dead_code)]
    pub const COLOR_CYAN: u32 = 0x06B6D4;
    pub const COLOR_CLEANABLE: u32 = 0xF59E0B;
    pub const COLOR_READONLY: u32 = 0x64748B;
    pub const COLOR_FREE: u32 = 0x10B981;
    #[allow(dead_code)]
    pub const COLOR_DANGER: u32 = 0xEF4444;

    pub fn color(hex: u32) -> Hsla {
        rgb(hex).into()
    }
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
    use super::format_bytes;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.50 KB");
        assert_eq!(format_bytes(24 * 1024 * 1024 * 1024), "24.0 GB");
        let tb_1_10 = ((1.10_f64) * 1024.0 * 1024.0 * 1024.0 * 1024.0).round() as u64;
        assert_eq!(format_bytes(tb_1_10), "1.10 TB");
    }
}
