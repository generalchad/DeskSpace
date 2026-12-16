//! Composable OS-era chrome, scroll bar, and control primitives for `Theme`.

use serde::{Deserialize, Serialize};

use crate::fold::FoldAnchor;

/// Bounds for surface glass sheen intensity, in percent.
pub const SURFACE_SHEEN_RANGE: (u8, u8) = (0, 100);
/// Bounds for explicit item highlight corner radius, in 96-DPI pixels.
pub const ITEM_HIGHLIGHT_RADIUS_RANGE: (u8, u8) = (0, 12);

/// How a space's title bar background is filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleBarStyle {
    /// Translucent black/white wash over the body backdrop (Windows 11 default).
    #[default]
    Shaded,
    /// Flat solid fill (Windows 8, Windows 10).
    Solid,
    /// Left-to-right gradient from `title_fill_color` to `title_fill_end` (Windows 98).
    HorizontalGradient,
    /// Top-to-bottom glossy gradient from `title_fill_color` to `title_fill_end` (Windows XP Luna).
    VerticalGradient,
    /// Translucent Aero glass band with top highlight and diagonal sheen (Windows Vista).
    AeroGlass,
}

/// Where a space's title bar background color comes from when `TitleBarStyle`
/// is not `Shaded` (or when overridden).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleColorSource {
    /// Derived from the body tint and `title_shading`.
    #[default]
    Auto,
    /// Follows Windows' accent color (falling back to `title_fill_color`).
    Accent,
    /// Uses `title_fill_color` (and `title_fill_end` for gradients).
    Custom,
}

/// Where the title bar's text color comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleTextSource {
    /// Matches the body's `item_text` color.
    #[default]
    Body,
    /// Picks high-contrast light or dark text against the resolved title fill.
    AutoContrast,
    /// Uses `title_text_color`.
    Custom,
}

/// Horizontal alignment of a space's title text (outside grouped tabs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleAlignment {
    #[default]
    Left,
    Center,
}

/// Decorative text treatment on the space title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleTextEffect {
    #[default]
    None,
    /// Crisp 1 px dark drop shadow (Windows XP Luna).
    DropShadow,
    /// Soft luminous halo behind dark text on glass (Windows Vista Aero).
    GlassGlow,
}

/// How the outer window frame and content edge are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameStyle {
    /// Single-stroke border around the space (Windows 8, 10, 11).
    #[default]
    Flat,
    /// Classic 3D raised outer bevel with sunken inner content well (Windows 95–98).
    Bevel3D,
    /// Aero double-bevel glass rim (dark outer edge + bright inner specular rim).
    GlassBevel,
    /// Windows XP Luna thick blue frame with inner highlight and outer edge.
    Luna,
}

/// Which corners of a space window receive `corner_radius`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CornerRounding {
    /// All four corners round equally.
    #[default]
    All,
    /// Only the top two corners round; the bottom corners stay square (Windows XP Luna).
    TopOnly,
}

/// Visual style of a space's scroll bar track, thumb, and optional arrow buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollBarStyle {
    /// Minimal floating thumb pill over an unpainted track (Windows 11).
    #[default]
    Floating,
    /// Flat tracked bar with crisp rectangular thumb and flat arrow buttons (Windows 8, 10).
    FlatTracked,
    /// Translucent Aero glass track and bordered pill thumb (Windows Vista).
    Aero,
    /// Soft Luna blue thumb with grip dashes on a warm cream track (Windows XP).
    Luna,
    /// Raised 3D beveled classic thumb and arrow buttons (Windows 95–98).
    Classic3D,
}

/// How thick a space's scroll bar is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollBarWidth {
    /// The 4 px bar spaces have always had.
    #[default]
    Thin,
    Medium,
    Wide,
    /// Classic 16 px Windows desktop scroll bar.
    Classic,
}

impl ScrollBarWidth {
    /// The bar's thickness in 96-DPI pixels.
    pub const fn px(self) -> i32 {
        match self {
            Self::Thin => 4,
            Self::Medium => 6,
            Self::Wide => 8,
            Self::Classic => 16,
        }
    }
}

/// Visual language for item highlights, checkboxes, inline edits, tabs, and headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlStyle {
    /// Windows 11 rounded translucent fills and Fluent controls.
    #[default]
    Fluent,
    /// Windows 8 / 10 sharp rectangular fills and crisp borders.
    Flat,
    /// Windows Vista translucent glossy bordered pills.
    Aero,
    /// Windows XP Luna light blue bordered highlights and warm chrome.
    Luna,
    /// Windows 95–98 opaque navy selection with inverted white text and 3D controls.
    Classic,
}

/// Pixel insets (at 96 DPI) for a space's interior content well.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContentWellInsets {
    /// Outer gap from the left/right window edges to the well's outer edge.
    pub outer_x: i32,
    /// Outer gap from `content_top` / `content_bottom` to the well's outer edge.
    pub outer_y: i32,
    /// Thickness of the well's own inset border/bevel drawn inside the well rect.
    pub border: i32,
}

impl ContentWellInsets {
    /// Total horizontal inset from the space's left/right edge to the interior.
    pub const fn inner_x(self) -> i32 {
        self.outer_x + self.border
    }

    /// Total vertical inset from `content_top` / `content_bottom` to the interior.
    pub const fn inner_y(self) -> i32 {
        self.outer_y + self.border
    }
}

/// Returns the content well insets when `has_content_well` is true.
pub const fn content_well_insets(
    frame_style: FrameStyle,
    has_content_well: bool,
) -> Option<ContentWellInsets> {
    if !has_content_well {
        return None;
    }
    Some(match frame_style {
        FrameStyle::Bevel3D => ContentWellInsets {
            outer_x: 4,
            outer_y: 2,
            border: 2,
        },
        FrameStyle::Luna => ContentWellInsets {
            outer_x: 3,
            outer_y: 2,
            border: 1,
        },
        FrameStyle::Flat | FrameStyle::GlassBevel => ContentWellInsets {
            outer_x: 2,
            outer_y: 2,
            border: 1,
        },
    })
}

/// Optional workspace defaults bundled inside a `.plinth-theme.toml` pack for
/// All spaces / new spaces and lenses.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeDefaults {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space_status_bar: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lens_status_bar: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compact_view: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compact_fold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_anchor: Option<FoldAnchor>,
}

impl ThemeDefaults {
    pub fn is_empty(&self) -> bool {
        self.space_status_bar.is_none()
            && self.lens_status_bar.is_none()
            && self.compact_view.is_none()
            && self.compact_fold.is_none()
            && self.fold_anchor.is_none()
    }
}
