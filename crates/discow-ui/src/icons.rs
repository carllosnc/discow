use std::borrow::Cow;

use gpui::{AssetSource, Hsla, Result, SharedString, Styled, Svg, px, svg};

/// Official Phosphor Icons (Regular weight) bundled with `discow-ui`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhosphorIcon {
    HardDrive,
    ArrowsClockwise,
    CircleNotch,
    MagnifyingGlass,
    FolderOpen,
    X,
    ChartPieSlice,
    ChartBarHorizontal,
    Broom,
    TreeStructure,
    Folder,
    File,
    Link,
    LockSimple,
    Trash,
    CaretRight,
    CaretDown,
    Check,
    Warning,
    ArrowLeft,
    ArrowSquareOut,
    ArrowsInLineVertical,
    CheckSquare,
    XCircle,
}

impl PhosphorIcon {
    /// Returns the asset path used by GPUI's `AssetSource`.
    pub const fn path(self) -> &'static str {
        match self {
            Self::HardDrive => "icons/hard-drive.svg",
            Self::ArrowsClockwise => "icons/arrows-clockwise.svg",
            Self::CircleNotch => "icons/circle-notch.svg",
            Self::MagnifyingGlass => "icons/magnifying-glass.svg",
            Self::FolderOpen => "icons/folder-open.svg",
            Self::X => "icons/x.svg",
            Self::ChartPieSlice => "icons/chart-pie-slice.svg",
            Self::ChartBarHorizontal => "icons/chart-bar-horizontal.svg",
            Self::Broom => "icons/broom.svg",
            Self::TreeStructure => "icons/tree-structure.svg",
            Self::Folder => "icons/folder.svg",
            Self::File => "icons/file.svg",
            Self::Link => "icons/link.svg",
            Self::LockSimple => "icons/lock-simple.svg",
            Self::Trash => "icons/trash.svg",
            Self::CaretRight => "icons/caret-right.svg",
            Self::CaretDown => "icons/caret-down.svg",
            Self::Check => "icons/check.svg",
            Self::Warning => "icons/warning.svg",
            Self::ArrowLeft => "icons/arrow-left.svg",
            Self::ArrowSquareOut => "icons/arrow-square-out.svg",
            Self::ArrowsInLineVertical => "icons/arrows-in-line-vertical.svg",
            Self::CheckSquare => "icons/check-square.svg",
            Self::XCircle => "icons/x-circle.svg",
        }
    }

    /// Returns the embedded SVG bytes for this icon.
    pub const fn bytes(self) -> &'static [u8] {
        match self {
            Self::HardDrive => include_bytes!("../assets/icons/hard-drive.svg"),
            Self::ArrowsClockwise => include_bytes!("../assets/icons/arrows-clockwise.svg"),
            Self::CircleNotch => include_bytes!("../assets/icons/circle-notch.svg"),
            Self::MagnifyingGlass => include_bytes!("../assets/icons/magnifying-glass.svg"),
            Self::FolderOpen => include_bytes!("../assets/icons/folder-open.svg"),
            Self::X => include_bytes!("../assets/icons/x.svg"),
            Self::ChartPieSlice => include_bytes!("../assets/icons/chart-pie-slice.svg"),
            Self::ChartBarHorizontal => include_bytes!("../assets/icons/chart-bar-horizontal.svg"),
            Self::Broom => include_bytes!("../assets/icons/broom.svg"),
            Self::TreeStructure => include_bytes!("../assets/icons/tree-structure.svg"),
            Self::Folder => include_bytes!("../assets/icons/folder.svg"),
            Self::File => include_bytes!("../assets/icons/file.svg"),
            Self::Link => include_bytes!("../assets/icons/link.svg"),
            Self::LockSimple => include_bytes!("../assets/icons/lock-simple.svg"),
            Self::Trash => include_bytes!("../assets/icons/trash.svg"),
            Self::CaretRight => include_bytes!("../assets/icons/caret-right.svg"),
            Self::CaretDown => include_bytes!("../assets/icons/caret-down.svg"),
            Self::Check => include_bytes!("../assets/icons/check.svg"),
            Self::Warning => include_bytes!("../assets/icons/warning.svg"),
            Self::ArrowLeft => include_bytes!("../assets/icons/arrow-left.svg"),
            Self::ArrowSquareOut => include_bytes!("../assets/icons/arrow-square-out.svg"),
            Self::ArrowsInLineVertical => {
                include_bytes!("../assets/icons/arrows-in-line-vertical.svg")
            }
            Self::CheckSquare => include_bytes!("../assets/icons/check-square.svg"),
            Self::XCircle => include_bytes!("../assets/icons/x-circle.svg"),
        }
    }

    pub const ALL: &'static [PhosphorIcon] = &[
        Self::HardDrive,
        Self::ArrowsClockwise,
        Self::CircleNotch,
        Self::MagnifyingGlass,
        Self::FolderOpen,
        Self::X,
        Self::ChartPieSlice,
        Self::ChartBarHorizontal,
        Self::Broom,
        Self::TreeStructure,
        Self::Folder,
        Self::File,
        Self::Link,
        Self::LockSimple,
        Self::Trash,
        Self::CaretRight,
        Self::CaretDown,
        Self::Check,
        Self::Warning,
        Self::ArrowLeft,
        Self::ArrowSquareOut,
        Self::ArrowsInLineVertical,
        Self::CheckSquare,
        Self::XCircle,
    ];
}

/// Embedded GPUI `AssetSource` serving bundled Phosphor Icons SVGs.
pub struct DiscowAssets;

impl AssetSource for DiscowAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        for &icon in PhosphorIcon::ALL {
            if icon.path() == path {
                return Ok(Some(Cow::Borrowed(icon.bytes())));
            }
        }
        Ok(None)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let matches = PhosphorIcon::ALL
            .iter()
            .map(|icon| icon.path())
            .filter(|p| p.starts_with(path))
            .map(SharedString::from)
            .collect();
        Ok(matches)
    }
}

/// Renders a tinted Phosphor SVG icon at the given pixel size.
pub fn icon(icon: PhosphorIcon, size_px: f32, color: Hsla) -> Svg {
    svg()
        .path(icon.path())
        .size(px(size_px))
        .text_color(color)
        .flex_shrink_0()
}

#[cfg(test)]
mod tests {
    use gpui::AssetSource;

    use super::{DiscowAssets, PhosphorIcon};

    #[test]
    fn all_phosphor_icons_load_valid_svg() {
        let assets = DiscowAssets;
        for &ic in PhosphorIcon::ALL {
            let loaded = assets
                .load(ic.path())
                .expect("asset load should succeed")
                .expect("icon should exist");
            let text = std::str::from_utf8(&loaded).expect("svg should be valid utf-8");
            assert!(
                text.starts_with("<svg") && text.contains("viewBox"),
                "unexpected SVG content for {}",
                ic.path()
            );
        }

        let listed = assets.list("icons/").expect("list should succeed");
        assert_eq!(listed.len(), PhosphorIcon::ALL.len());
    }
}
