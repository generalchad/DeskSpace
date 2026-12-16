mod chrome;
mod color;
mod palette;
mod presets;

use serde::{Deserialize, Serialize};

use crate::lenient::known_or_default;

pub use chrome::{
    ContentWellInsets, ControlStyle, CornerRounding, FrameStyle, ITEM_HIGHLIGHT_RADIUS_RANGE,
    SURFACE_SHEEN_RANGE, ScrollBarStyle, ScrollBarWidth, ThemeDefaults, TitleAlignment,
    TitleBarStyle, TitleColorSource, TitleTextEffect, TitleTextSource, content_well_insets,
};
pub use color::{
    CHECK_ACCENT, Color, Hsv, MARQUEE_COLOR_DEFAULT, RECENT_COLORS_LIMIT, percent_to_alpha,
    remember_color,
};
pub use palette::{EditColors, Palette};
pub use presets::{BUILTIN_THEMES, BuiltinTheme, builtin_theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

impl ThemeMode {
    /// Resolves the mode to "dark?" against the system's app theme, which
    /// `System` follows.
    pub fn resolve(self, system_dark: bool) -> bool {
        match self {
            ThemeMode::System => system_dark,
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
        }
    }
}

/// The material behind a space body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Backdrop {
    /// Frosted (blur plus noise) view of whatever is behind the space.
    #[default]
    Acrylic,
    /// Plain blur of whatever is behind the space. Accepts "mica" from early
    /// v2 configs; Mica only renders on active windows, and spaces never are.
    #[serde(alias = "mica")]
    Blur,
    /// No backdrop material; the tint is drawn fully opaque.
    Solid,
    /// Plain glass: no blur, only the tint at its opacity. At 0 % tint, no
    /// title shading, and no border, only the icons and labels are visible.
    Clear,
    /// Wallpaper-sampled heavy blur with luminosity stabilization, tinted by
    /// the theme's tint color and opacity (UI label "Mica").
    Wallpaper,
}

impl Backdrop {
    /// Whether the backdrop is a blur material drawn by DWM.
    pub const fn is_blurred(self) -> bool {
        matches!(self, Self::Acrylic | Self::Blur)
    }
}

/// Whether item labels get a shadow to stay legible over a transparent space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabelShadow {
    /// Only when the effective tint is below the legibility threshold.
    #[default]
    Auto,
    On,
    Off,
}

/// When a space's title bar draws its fold/unfold chevron button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FoldButtonVisibility {
    /// Show when the pointer is over the space's title bar.
    #[default]
    OnHover,
    /// Always show in the title bar.
    Always,
    /// Never draw the title-bar fold button.
    Hidden,
}

/// Where a space's scroll bar color comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollBarColor {
    /// The space's text color, as before the setting.
    #[default]
    Text,
    /// Windows' accent color.
    Accent,
    /// `Theme::scroll_bar_color`.
    Custom,
}

/// The ends of a space's scroll bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollBarShape {
    /// Round ends, as before the setting.
    #[default]
    Rounded,
    Square,
}

/// Where a space's border color comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorderSource {
    /// White in dark mode, black in light mode, as Explorer's window
    /// borders are, whatever the custom text color.
    #[default]
    Mode,
    /// Windows' accent color. Opt-in: it is not how Explorer draws its
    /// borders, so `use_accent` alone never colors the border.
    Accent,
    /// `Theme::border_color`.
    Custom,
}

/// A bundle of item-display choices. `MatchExplorer` mirrors Explorer's own
/// item rendering (icon size, spacing, check boxes, and extensions); `Custom` uses
/// Plinth's own item settings. More presets and import/export are planned;
/// this is the seed of that system (ROADMAP F-48).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    /// Use Plinth's item settings.
    Custom,
    /// Mirror Explorer's item rendering.
    #[default]
    MatchExplorer,
}

/// Corner radii in pixels at 96 DPI. `SMALL` and `WINDOWS` match the Windows
/// 11 design guidance (4 px for small surfaces, 8 px for windows), and DWM
/// draws them natively; other radii are drawn by Plinth.
/// https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/apply-rounded-corners
pub mod corner {
    pub const SQUARE: u8 = 0;
    pub const SMALL: u8 = 4;
    pub const WINDOWS: u8 = 8;
    pub const ROUND: u8 = 16;
    pub const MAX: u8 = 24;
}

/// The shell draws its icon overlay (the shortcut arrow) a touch larger than
/// most people want, so Plinth's default is smaller than Explorer's 100%.
pub const OVERLAY_SIZE_DEFAULT: u8 = 80;
/// The bounds an overlay size is clamped to. 100% matches Explorer exactly.
pub const OVERLAY_SIZE_RANGE: (u8, u8) = (40, 100);
/// The default item icon size, in percent: 48 px at 96 DPI, Explorer's
/// "Medium icons". The zoom pop-up's Reset returns to it.
pub const ICON_SIZE_DEFAULT: u8 = 100;
/// The bounds an item icon size is clamped to, as a percent of the default.
pub const ICON_SIZE_RANGE: (u8, u8) = (50, 200);
/// The bounds an item label size is clamped to, as a percent of the default.
pub const LABEL_SIZE_RANGE: (u8, u8) = (60, 160);
/// The bounds a tint opacity is clamped to, in percent.
pub const TINT_OPACITY_RANGE: (u8, u8) = (0, 100);
/// The bounds a title-bar shading is clamped to, in percent.
pub const TITLE_SHADING_RANGE: (u8, u8) = (0, 100);
/// The bounds a border thickness is clamped to, in pixels at 96 DPI.
pub const BORDER_WIDTH_RANGE: (u8, u8) = (1, 8);
/// The bounds a border's opacity is clamped to, in percent.
pub const BORDER_OPACITY_RANGE: (u8, u8) = (0, 100);
/// The border's default opacity: 19 % (0x30), as it was before the setting.
pub const BORDER_OPACITY_DEFAULT: u8 = 19;
/// The bounds a shadow's reach is clamped to, in pixels at 96 DPI.
pub const SHADOW_SIZE_RANGE: (u8, u8) = (2, 48);
/// A shadow's default reach, close to the Windows 11 window shadow's.
pub const SHADOW_SIZE_DEFAULT: u8 = 16;
/// The bounds a shadow's opacity is clamped to, in percent.
pub const SHADOW_OPACITY_RANGE: (u8, u8) = (0, 100);
/// A shadow's default strength, as a percentage of black.
pub const SHADOW_OPACITY_DEFAULT: u8 = 35;
/// The bounds a scroll bar's opacity is clamped to, in percent. A bar too
/// faint to see is what auto-hide is for.
pub const SCROLL_BAR_OPACITY_RANGE: (u8, u8) = (10, 100);
/// The scroll bar's default opacity: 43 % (alpha 110), as it was before the
/// setting.
pub const SCROLL_BAR_OPACITY_DEFAULT: u8 = 43;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    /// The color mode of the spaces. `ui_mode` colors Plinth's own chrome.
    #[serde(deserialize_with = "known_or_default")]
    pub mode: ThemeMode,
    /// The color mode of Plinth's own chrome (the settings window and popup
    /// menus). Separate from `mode`, which only colors the spaces.
    #[serde(deserialize_with = "known_or_default")]
    pub ui_mode: ThemeMode,
    /// The material behind a space's tint.
    #[serde(deserialize_with = "known_or_default")]
    pub backdrop: Backdrop,
    /// Corner radius in pixels, `0..=corner::MAX`. Also reads the older
    /// `corners = "round" | "small" | "square"` setting.
    #[serde(alias = "corners", deserialize_with = "radius_or_style")]
    pub corner_radius: u8,
    /// How strongly the tint covers the backdrop, in percent.
    pub tint_opacity: u8,
    /// How much darker (dark mode) or lighter (light mode) the title bar is
    /// than the body, in percent.
    pub title_shading: u8,
    /// Draw a border around each space.
    pub show_border: bool,
    /// The border's thickness in pixels at 96 DPI, scaled with the monitor.
    pub border_width: u8,
    /// Where the border's color comes from.
    #[serde(deserialize_with = "known_or_default")]
    pub border_source: BorderSource,
    /// The custom border color; used only with `BorderSource::Custom`.
    pub border_color: Color,
    /// The border's opacity, in percent, whatever its color.
    pub border_opacity: u8,
    /// Draw a shadow under each space where Windows draws none (ROADMAP
    /// D15).
    pub show_shadow: bool,
    /// How far the shadow's blur reaches past the space, in pixels at 96
    /// DPI, scaled with the monitor.
    pub shadow_size: u8,
    /// How strongly the shadow is laid down, in percent of black. The blur
    /// softens its peak to about three quarters of this below the space and
    /// half beside it.
    pub shadow_opacity: u8,
    /// Item label lines, 1 or 2.
    pub label_lines: u8,
    /// Item label font size as a percent of the default (100).
    pub label_size: u8,
    /// Item icon size as a percent of the default (100). Scales the icon and
    /// the grid cell it sits in, so a larger icon gets more room.
    pub icon_size: u8,
    /// The shell's icon overlay (the shortcut arrow, a sync badge) as a percent
    /// of the icon size (100 is Explorer's own proportion).
    pub overlay_size: u8,
    /// When item labels get a 1 px text shadow.
    #[serde(deserialize_with = "known_or_default")]
    pub label_shadow: LabelShadow,
    /// When false, `tint` and `text` are ignored and the palette follows the
    /// light or dark mode.
    pub custom_colors: bool,
    /// The custom background tint; used only with `custom_colors`.
    pub tint: Color,
    /// The custom title and item text color; used only with `custom_colors`.
    pub text: Color,
    /// The rubber-band selection box color. Explorer draws the box in the
    /// system highlight color; this defaults to Windows blue and follows the
    /// accent while `use_accent` is on.
    pub marquee_color: Color,
    /// Whether the rubber-band selection box draws its border.
    pub show_marquee_border: bool,
    /// The item-display preset. `MatchExplorer` mirrors Explorer's icon size,
    /// spacing, check boxes, and extensions; `Custom` uses the settings above.
    /// Also reads the older `match_explorer = true|false` setting.
    #[serde(alias = "match_explorer", deserialize_with = "preset_or_legacy")]
    pub preset: Preset,
    /// Replace the selection highlight and border with Windows' accent color.
    pub use_accent: bool,
    /// When the title bar draws the fold/unfold chevron button.
    #[serde(deserialize_with = "known_or_default")]
    pub fold_button: FoldButtonVisibility,
    /// Hide the scroll bar until the pointer is over the space or a click
    /// gives the space focus.
    pub auto_hide_scroll_bar: bool,
    /// How thick the scroll bar is.
    #[serde(deserialize_with = "known_or_default")]
    pub scroll_bar_width: ScrollBarWidth,
    /// The ends of the scroll bar.
    #[serde(deserialize_with = "known_or_default")]
    pub scroll_bar_shape: ScrollBarShape,
    /// Where the scroll bar's color comes from.
    #[serde(deserialize_with = "known_or_default")]
    pub scroll_bar_source: ScrollBarColor,
    /// The custom scroll bar color; used only with `ScrollBarColor::Custom`.
    pub scroll_bar_color: Color,
    /// The scroll bar's opacity, in percent, whatever its color.
    pub scroll_bar_opacity: u8,
    /// How the space's title bar background is filled.
    #[serde(deserialize_with = "known_or_default")]
    pub title_bar_style: TitleBarStyle,
    /// Where the title bar background color comes from.
    #[serde(deserialize_with = "known_or_default")]
    pub title_color_source: TitleColorSource,
    /// Custom or fallback title bar start color.
    pub title_fill_color: Color,
    /// End color of a gradient title bar.
    pub title_fill_end: Color,
    /// Where the title text color comes from.
    #[serde(deserialize_with = "known_or_default")]
    pub title_text_source: TitleTextSource,
    /// Custom title text color; used with `TitleTextSource::Custom`.
    pub title_text_color: Color,
    /// Horizontal alignment of the title text.
    #[serde(deserialize_with = "known_or_default")]
    pub title_alignment: TitleAlignment,
    /// Decorative effect behind the title text.
    #[serde(deserialize_with = "known_or_default")]
    pub title_text_effect: TitleTextEffect,
    /// Draw a subtle hairline divider under the title bar.
    pub title_divider: bool,
    /// Visual style of the outer window frame.
    #[serde(deserialize_with = "known_or_default")]
    pub frame_style: FrameStyle,
    /// Which corners receive `corner_radius`.
    #[serde(deserialize_with = "known_or_default")]
    pub corner_rounding: CornerRounding,
    /// Glass specular sheen intensity across the window surface, in percent.
    pub surface_sheen: u8,
    /// Optional interior content well fill color (for classic sunken wells).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_well_color: Option<Color>,
    /// Visual style of scroll bars.
    #[serde(deserialize_with = "known_or_default")]
    pub scroll_bar_style: ScrollBarStyle,
    /// Show clickable arrow buttons at scroll bar track ends (non-floating bars).
    pub scroll_bar_arrows: bool,
    /// Optional explicit scroll bar track fill color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_bar_track_color: Option<Color>,
    /// Visual language for item highlights, checkboxes, edits, tabs, and headers.
    #[serde(deserialize_with = "known_or_default")]
    pub control_style: ControlStyle,
    /// Explicit item selection highlight corner radius; `None` follows `control_style`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_highlight_radius: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hover_fill_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_fill_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_text_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_box_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit_fill_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit_text_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit_border_color: Option<Color>,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            mode: ThemeMode::System,
            ui_mode: ThemeMode::System,
            backdrop: Backdrop::Acrylic,
            corner_radius: corner::WINDOWS,
            tint_opacity: 40,
            title_shading: 30,
            show_border: true,
            border_width: BORDER_WIDTH_RANGE.0,
            border_source: BorderSource::Mode,
            border_color: Color::rgb(255, 255, 255),
            border_opacity: BORDER_OPACITY_DEFAULT,
            show_shadow: true,
            shadow_size: SHADOW_SIZE_DEFAULT,
            shadow_opacity: SHADOW_OPACITY_DEFAULT,
            label_lines: 2,
            label_size: 100,
            icon_size: ICON_SIZE_DEFAULT,
            overlay_size: OVERLAY_SIZE_DEFAULT,
            label_shadow: LabelShadow::Auto,
            custom_colors: false,
            tint: palette::DARK_TINT,
            text: palette::DARK_TEXT,
            marquee_color: MARQUEE_COLOR_DEFAULT,
            show_marquee_border: true,
            preset: Preset::MatchExplorer,
            use_accent: false,
            fold_button: FoldButtonVisibility::OnHover,
            auto_hide_scroll_bar: false,
            scroll_bar_width: ScrollBarWidth::Thin,
            scroll_bar_shape: ScrollBarShape::Rounded,
            scroll_bar_source: ScrollBarColor::Text,
            scroll_bar_color: palette::DARK_TEXT,
            scroll_bar_opacity: SCROLL_BAR_OPACITY_DEFAULT,
            title_bar_style: TitleBarStyle::Shaded,
            title_color_source: TitleColorSource::Auto,
            title_fill_color: Color::rgb(0x00, 0x54, 0xE3),
            title_fill_end: Color::rgb(0x10, 0x84, 0xD0),
            title_text_source: TitleTextSource::Body,
            title_text_color: Color::rgb(255, 255, 255),
            title_alignment: TitleAlignment::Left,
            title_text_effect: TitleTextEffect::None,
            title_divider: false,
            frame_style: FrameStyle::Flat,
            corner_rounding: CornerRounding::All,
            surface_sheen: 0,
            content_well_color: None,
            scroll_bar_style: ScrollBarStyle::Floating,
            scroll_bar_arrows: false,
            scroll_bar_track_color: None,
            control_style: ControlStyle::Fluent,
            item_highlight_radius: None,
            hover_fill_color: None,
            selected_fill_color: None,
            selected_text_color: None,
            check_box_color: None,
            edit_fill_color: None,
            edit_text_color: None,
            edit_border_color: None,
        }
    }
}

fn preset_or_legacy<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Preset, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum PresetOrLegacy {
        Legacy(bool),
        Named(Preset),
        Other(String),
    }
    Ok(match PresetOrLegacy::deserialize(deserializer)? {
        PresetOrLegacy::Legacy(true) => Preset::MatchExplorer,
        PresetOrLegacy::Legacy(false) => Preset::Custom,
        PresetOrLegacy::Named(preset) => preset,
        PresetOrLegacy::Other(word) => {
            // The word is deliberately unused: it only proves the file held a
            // string this build does not know.
            let _ = word;
            Preset::default()
        }
    })
}

fn radius_or_style<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<u8, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum RadiusOrStyle {
        Radius(i64),
        Style(String),
    }
    Ok(match RadiusOrStyle::deserialize(deserializer)? {
        RadiusOrStyle::Radius(radius) => radius.clamp(0, corner::MAX as i64) as u8,
        RadiusOrStyle::Style(style) => match style.as_str() {
            "square" => corner::SQUARE,
            "small" => corner::SMALL,
            _ => corner::WINDOWS,
        },
    })
}

impl Theme {
    /// The corner radius spaces are drawn with. Blur materials fill the whole
    /// window rectangle and ignore window and blur regions, so only DWM's own
    /// corners (square, small, or Windows) can clip them; other radii showed
    /// square patches of blur outside the corners. Blurred spaces therefore
    /// use the nearest DWM radius at or below the chosen one, and the chosen
    /// radius applies again with Clear or Solid.
    pub fn effective_corner_radius(&self) -> u8 {
        if !self.backdrop.is_blurred() || self.corner_rounding == CornerRounding::TopOnly {
            return self.corner_radius;
        }
        match self.corner_radius {
            0..corner::SMALL => corner::SQUARE,
            corner::SMALL..corner::WINDOWS => corner::SMALL,
            _ => corner::WINDOWS,
        }
    }

    /// Whether scroll bar end arrow buttons should be rendered and clickable.
    pub fn effective_scroll_bar_arrows(&self) -> bool {
        self.scroll_bar_arrows && self.scroll_bar_style != ScrollBarStyle::Floating
    }

    /// Item highlight corner radius in 96-DPI pixels.
    pub fn effective_item_highlight_radius(&self) -> u8 {
        self.item_highlight_radius
            .unwrap_or(match self.control_style {
                ControlStyle::Fluent => 4,
                ControlStyle::Aero => 3,
                ControlStyle::Luna => 2,
                ControlStyle::Flat | ControlStyle::Classic => 0,
            })
    }

    pub fn is_dark(&self, system_dark: bool) -> bool {
        self.mode.resolve(system_dark)
    }

    /// Whether the theme mirrors Explorer's item rendering.
    pub fn match_explorer(&self) -> bool {
        self.preset == Preset::MatchExplorer
    }

    /// The theme with every ranged value inside its bounds. Applied on load so
    /// a hand-edited out-of-range value cannot leave the settings UI showing
    /// no choice selected.
    pub fn clamped(mut self) -> Self {
        self.corner_radius = self.corner_radius.min(corner::MAX);
        self.tint_opacity = self
            .tint_opacity
            .clamp(TINT_OPACITY_RANGE.0, TINT_OPACITY_RANGE.1);
        self.title_shading = self
            .title_shading
            .clamp(TITLE_SHADING_RANGE.0, TITLE_SHADING_RANGE.1);
        self.border_width = self
            .border_width
            .clamp(BORDER_WIDTH_RANGE.0, BORDER_WIDTH_RANGE.1);
        self.border_opacity = self
            .border_opacity
            .clamp(BORDER_OPACITY_RANGE.0, BORDER_OPACITY_RANGE.1);
        self.shadow_size = self
            .shadow_size
            .clamp(SHADOW_SIZE_RANGE.0, SHADOW_SIZE_RANGE.1);
        self.shadow_opacity = self
            .shadow_opacity
            .clamp(SHADOW_OPACITY_RANGE.0, SHADOW_OPACITY_RANGE.1);
        self.label_lines = self.label_lines.clamp(1, 2);
        self.label_size = self
            .label_size
            .clamp(LABEL_SIZE_RANGE.0, LABEL_SIZE_RANGE.1);
        self.icon_size = self.icon_size.clamp(ICON_SIZE_RANGE.0, ICON_SIZE_RANGE.1);
        self.overlay_size = self
            .overlay_size
            .clamp(OVERLAY_SIZE_RANGE.0, OVERLAY_SIZE_RANGE.1);
        self.scroll_bar_opacity = self
            .scroll_bar_opacity
            .clamp(SCROLL_BAR_OPACITY_RANGE.0, SCROLL_BAR_OPACITY_RANGE.1);
        self.surface_sheen = self
            .surface_sheen
            .clamp(SURFACE_SHEEN_RANGE.0, SURFACE_SHEEN_RANGE.1);
        self.item_highlight_radius = self
            .item_highlight_radius
            .map(|r| r.clamp(ITEM_HIGHLIGHT_RADIUS_RANGE.0, ITEM_HIGHLIGHT_RADIUS_RANGE.1));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::palette::{DARK_TEXT, DARK_TINT};
    use super::*;

    #[test]
    fn remember_color_moves_to_front_and_caps_the_list() {
        let mut recent = vec![Color::rgb(1, 1, 1), Color::rgb(2, 2, 2)];
        remember_color(&mut recent, Color::rgb(2, 2, 2));
        assert_eq!(recent, vec![Color::rgb(2, 2, 2), Color::rgb(1, 1, 1)]);
        for shade in 0..RECENT_COLORS_LIMIT as u8 + 3 {
            remember_color(&mut recent, Color::rgb(shade, 0, 0));
        }
        assert_eq!(recent.len(), RECENT_COLORS_LIMIT);
        assert_eq!(recent[0], Color::rgb(RECENT_COLORS_LIMIT as u8 + 2, 0, 0));
    }

    #[test]
    fn hex_round_trips_rgb() {
        let color = Color::rgb(0x12, 0x34, 0x56);
        assert_eq!(
            Color::from_hex(&color.to_hex()),
            Some(color.with_alpha(255))
        );
        assert_eq!(color.to_rgb_hex(), "#123456");
    }

    #[test]
    fn parses_short_and_long_hex() {
        assert_eq!(Color::from_hex("#FF0000"), Some(Color::rgb(255, 0, 0)));
        assert_eq!(
            Color::from_hex("#FF000080"),
            Some(Color::rgba(255, 0, 0, 128))
        );
        assert_eq!(Color::from_hex("nope"), None);
    }

    #[test]
    fn percent_maps_to_full_alpha_range() {
        assert_eq!(percent_to_alpha(0), 0);
        assert_eq!(percent_to_alpha(100), 255);
        assert_eq!(percent_to_alpha(250), 255);
        assert_eq!(percent_to_alpha(50), 128);
    }

    #[test]
    fn fade_scales_alpha() {
        assert_eq!(Color::rgb(1, 2, 3).fade(255).a, 255);
        assert_eq!(Color::rgb(1, 2, 3).fade(0).a, 0);
        assert_eq!(Color::rgba(1, 2, 3, 200).fade(128).a, 100);
    }

    #[test]
    fn preset_mirrors_explorer_only_for_match_explorer() {
        assert!(Theme::default().match_explorer());
        let custom = Theme {
            preset: Preset::Custom,
            ..Theme::default()
        };
        assert!(!custom.match_explorer());
    }

    #[test]
    fn system_mode_follows_the_os() {
        let theme = Theme::default();
        assert!(theme.palette(true).dark);
        assert!(!theme.palette(false).dark);
        let light = Theme {
            mode: ThemeMode::Light,
            ..Theme::default()
        };
        assert!(!light.palette(true).dark);
    }

    #[test]
    fn solid_backdrop_is_opaque() {
        let theme = Theme {
            backdrop: Backdrop::Solid,
            tint_opacity: 10,
            ..Theme::default()
        };
        assert_eq!(theme.palette(true).tint.a, 255);
        assert_eq!(Theme::default().palette(true).tint.a, percent_to_alpha(40));
    }

    #[test]
    fn clear_backdrop_can_be_fully_transparent() {
        let theme = Theme {
            backdrop: Backdrop::Clear,
            tint_opacity: 0,
            ..Theme::default()
        };
        assert_eq!(theme.palette(true).tint.a, 0);
    }

    #[test]
    fn blurred_spaces_use_the_nearest_dwm_radius_below() {
        let radius = |backdrop, corner_radius| {
            Theme {
                backdrop,
                corner_radius,
                ..Theme::default()
            }
            .effective_corner_radius()
        };
        assert_eq!(radius(Backdrop::Acrylic, 24), corner::WINDOWS);
        assert_eq!(radius(Backdrop::Blur, 8), corner::WINDOWS);
        assert_eq!(radius(Backdrop::Acrylic, 6), corner::SMALL);
        assert_eq!(radius(Backdrop::Blur, 3), corner::SQUARE);
        assert_eq!(radius(Backdrop::Clear, 24), 24);
        assert_eq!(radius(Backdrop::Solid, 13), 13);
        assert_eq!(radius(Backdrop::Wallpaper, 24), 24);
    }

    #[test]
    fn wallpaper_backdrop_uses_configured_tint_opacity() {
        let theme = Theme {
            backdrop: Backdrop::Wallpaper,
            tint_opacity: 25,
            ..Theme::default()
        };
        assert_eq!(theme.palette(true).tint.a, percent_to_alpha(25));
        assert_eq!(theme.fold_button, FoldButtonVisibility::OnHover);
    }

    #[test]
    fn edit_field_contrasts_like_explorer_in_both_modes() {
        for dark in [true, false] {
            let edit = Theme::default().palette(dark).edit;
            assert_eq!(edit.fill.a, 255);
            assert_eq!(edit.selection_text.a, 255);
            assert_eq!(edit.fill.luminance() < 0.5, dark);
            assert!((edit.fill.luminance() - edit.text.luminance()).abs() > 0.5);
            assert_eq!(
                (edit.selection.r, edit.selection.g, edit.selection.b),
                (0, 120, 212)
            );
            let outline = if dark { 255 } else { 0 };
            assert_eq!(
                (edit.border.r, edit.border.g, edit.border.b),
                (outline, outline, outline)
            );
            assert_eq!(edit.border.a, 255);
        }
    }

    #[test]
    fn custom_colors_override_the_mode_palette() {
        let theme = Theme {
            custom_colors: true,
            tint: Color::rgb(10, 60, 120),
            text: Color::rgb(250, 240, 200),
            ..Theme::default()
        };
        let palette = theme.palette(false);
        assert_eq!(palette.tint.r, 10);
        assert_eq!(palette.title_text, Color::rgb(250, 240, 200));
        assert_eq!(palette.hover_fill.r, 255);
    }

    #[test]
    fn the_border_is_white_in_dark_mode_and_black_in_light_whatever_the_text() {
        let theme = Theme {
            custom_colors: true,
            text: Color::rgb(20, 20, 20),
            ..Theme::default()
        };
        assert_eq!(theme.palette(true).border, Color::rgba(255, 255, 255, 0x30));
        let light = Theme {
            text: Color::rgb(240, 240, 240),
            ..theme
        };
        assert_eq!(light.palette(false).border, Color::rgba(0, 0, 0, 0x30));
    }

    #[test]
    fn a_custom_border_uses_its_color_and_opacity() {
        let theme = Theme {
            border_source: BorderSource::Custom,
            border_color: Color::rgb(200, 10, 10),
            border_opacity: 100,
            ..Theme::default()
        };
        assert_eq!(theme.palette(true).border, Color::rgb(200, 10, 10));
        let faint = Theme {
            border_opacity: 50,
            ..theme
        };
        assert_eq!(faint.palette(false).border.a, percent_to_alpha(50));
    }

    #[test]
    fn the_default_border_keeps_its_old_opacity() {
        assert_eq!(percent_to_alpha(BORDER_OPACITY_DEFAULT), 0x30);
        assert_eq!(Theme::default().palette(true).border.a, 0x30);
    }

    #[test]
    fn the_accent_fills_check_boxes_and_the_selection_but_not_the_border() {
        let accent = Color::rgb(0x00, 0x78, 0xD4);
        let theme = Theme::default();
        assert_eq!(theme.palette_with_accent(true, None), theme.palette(true));
        let plain = theme.palette_with_accent(true, Some(accent));
        assert_eq!(plain.check_fill, accent);
        assert_eq!(plain.border, theme.palette(true).border);
        let selection = Theme {
            use_accent: true,
            ..Theme::default()
        };
        let palette = selection.palette_with_accent(true, Some(accent));
        assert_eq!(palette.marquee, accent.with_alpha(255));
        assert_eq!(palette.border, theme.palette(true).border);
    }

    #[test]
    fn an_accent_border_is_opt_in() {
        let accent = Color::rgb(0x00, 0x78, 0xD4);
        let theme = Theme {
            border_source: BorderSource::Accent,
            border_opacity: 50,
            ..Theme::default()
        };
        let palette = theme.palette_with_accent(true, Some(accent));
        assert_eq!(palette.border, accent.with_alpha(percent_to_alpha(50)));
        assert_eq!(palette.marquee, theme.palette(true).marquee);
        assert_eq!(
            theme.palette_with_accent(true, None).border,
            Color::rgba(255, 255, 255, percent_to_alpha(50))
        );
    }

    #[test]
    fn accent_replaces_the_selection_keeping_alpha() {
        let palette = Theme::default().palette(true);
        let accent = Color::rgb(0x00, 0x78, 0xD4);
        let accented = palette.with_accent(accent);
        assert_eq!(
            accented.selected_fill,
            accent.with_alpha(palette.selected_fill.a)
        );
        assert_eq!(accented.border, palette.border);
        assert_eq!(accented.tint, palette.tint);
        assert_eq!(accented.hover_fill, palette.hover_fill);
        assert_eq!(accented.marquee, accent.with_alpha(255));
        assert_eq!(accented.check_fill, palette.check_fill);
    }

    #[test]
    fn the_selection_box_defaults_to_windows_blue_with_a_border() {
        let theme = Theme::default();
        assert_eq!(theme.marquee_color, MARQUEE_COLOR_DEFAULT);
        assert_eq!(theme.marquee_color, Color::rgb(0x00, 0x78, 0xD4));
        assert!(theme.show_marquee_border);
        assert_eq!(theme.palette(false).marquee, MARQUEE_COLOR_DEFAULT);
    }

    #[test]
    fn a_checked_check_box_defaults_to_windows_blue() {
        assert_eq!(Theme::default().palette(false).check_fill, CHECK_ACCENT);
        assert_eq!(CHECK_ACCENT.a, 255, "opaque");
    }

    #[test]
    fn hsv_round_trips_rgb() {
        for color in [
            Color::rgb(0x12, 0x34, 0x56),
            Color::rgb(255, 0, 0),
            Color::rgb(0, 255, 0),
            Color::rgb(0, 0, 255),
            Color::rgb(200, 200, 200),
            Color::rgb(0, 0, 0),
            Color::rgb(255, 255, 255),
        ] {
            assert_eq!(color.to_hsv().to_color(color.a), color);
        }
    }

    #[test]
    fn hsv_maps_the_primaries() {
        assert_eq!(
            Color::rgb(255, 0, 0).to_hsv(),
            Hsv {
                h: 0.0,
                s: 1.0,
                v: 1.0
            }
        );
        assert_eq!(
            Color::rgb(0, 255, 0).to_hsv(),
            Hsv {
                h: 120.0,
                s: 1.0,
                v: 1.0
            }
        );
        assert_eq!(
            Color::rgb(0, 0, 255).to_hsv(),
            Hsv {
                h: 240.0,
                s: 1.0,
                v: 1.0
            }
        );
        assert_eq!(
            Color::rgb(0, 0, 0).to_hsv(),
            Hsv {
                h: 0.0,
                s: 0.0,
                v: 0.0
            }
        );
        assert_eq!(
            Color::rgb(255, 255, 255).to_hsv(),
            Hsv {
                h: 0.0,
                s: 0.0,
                v: 1.0
            }
        );
    }

    #[test]
    fn hsv_from_out_of_range_components_is_clamped() {
        let color = Hsv {
            h: 480.0,
            s: 2.0,
            v: 2.0,
        }
        .to_color(255);
        assert_eq!(color, Color::rgb(0, 255, 0));
    }

    #[test]
    fn theme_mode_resolves_against_the_system() {
        assert!(ThemeMode::System.resolve(true));
        assert!(!ThemeMode::System.resolve(false));
        assert!(ThemeMode::Dark.resolve(false));
        assert!(!ThemeMode::Light.resolve(true));
    }

    #[test]
    fn the_scroll_bar_keeps_its_old_look_by_default() {
        let theme = Theme::default();
        for dark in [true, false] {
            let palette = theme.palette(dark);
            assert_eq!(palette.scroll_bar, palette.item_text.with_alpha(110));
            assert_eq!(palette.scroll_bar_track, Color::TRANSPARENT);
        }
        assert_eq!(theme.scroll_bar_width.px(), 4);
        assert_eq!(ScrollBarWidth::Classic.px(), 16);
        assert_eq!(theme.scroll_bar_shape, ScrollBarShape::Rounded);
        assert!(!theme.effective_scroll_bar_arrows());
        assert_eq!(theme.effective_item_highlight_radius(), 4);
    }

    #[test]
    fn a_custom_or_accent_scroll_bar_uses_its_color_at_its_opacity() {
        let custom = Theme {
            scroll_bar_source: ScrollBarColor::Custom,
            scroll_bar_color: Color::rgb(1, 2, 3),
            scroll_bar_opacity: 80,
            ..Theme::default()
        };
        assert_eq!(
            custom.palette(true).scroll_bar,
            Color::rgb(1, 2, 3).with_alpha(percent_to_alpha(80))
        );
        let accent = Color::rgb(0x00, 0x78, 0xD4);
        let accented = Theme {
            scroll_bar_source: ScrollBarColor::Accent,
            ..Theme::default()
        };
        assert_eq!(
            accented.palette_with_accent(true, Some(accent)).scroll_bar,
            accent.with_alpha(110)
        );
        assert_eq!(
            accented.palette_with_accent(true, None).scroll_bar,
            DARK_TEXT.with_alpha(110),
            "without a known accent it keeps the text color"
        );
        assert_eq!(
            Theme::default()
                .palette_with_accent(true, Some(accent))
                .scroll_bar,
            DARK_TEXT.with_alpha(110),
            "the accent is opt-in"
        );
        let _ = DARK_TINT;
    }

    #[test]
    fn clamped_bounds_every_ranged_value() {
        let theme = Theme {
            corner_radius: 200,
            tint_opacity: 250,
            title_shading: 250,
            label_lines: 7,
            label_size: 5,
            icon_size: 5,
            overlay_size: 250,
            border_width: 0,
            border_opacity: 250,
            shadow_size: 0,
            shadow_opacity: 250,
            scroll_bar_opacity: 0,
            surface_sheen: 200,
            item_highlight_radius: Some(99),
            ..Theme::default()
        }
        .clamped();
        assert_eq!(theme.scroll_bar_opacity, SCROLL_BAR_OPACITY_RANGE.0);
        assert_eq!(theme.shadow_size, SHADOW_SIZE_RANGE.0);
        assert_eq!(theme.shadow_opacity, SHADOW_OPACITY_RANGE.1);
        assert_eq!(theme.border_width, BORDER_WIDTH_RANGE.0);
        assert_eq!(theme.border_opacity, BORDER_OPACITY_RANGE.1);
        assert_eq!(theme.corner_radius, corner::MAX);
        assert_eq!(theme.tint_opacity, TINT_OPACITY_RANGE.1);
        assert_eq!(theme.title_shading, TITLE_SHADING_RANGE.1);
        assert_eq!(theme.label_lines, 2);
        assert_eq!(theme.label_size, LABEL_SIZE_RANGE.0);
        assert_eq!(theme.icon_size, ICON_SIZE_RANGE.0);
        assert_eq!(theme.overlay_size, OVERLAY_SIZE_RANGE.1);
        assert_eq!(theme.surface_sheen, SURFACE_SHEEN_RANGE.1);
        assert_eq!(
            theme.item_highlight_radius,
            Some(ITEM_HIGHLIGHT_RADIUS_RANGE.1)
        );
    }

    #[test]
    fn builtin_themes_are_distinct_valid_and_lookup_ignores_case_and_dash() {
        assert_eq!(BUILTIN_THEMES.len(), 15);
        assert_eq!(BUILTIN_THEMES[0].name, "Windows 11");
        assert_eq!(BUILTIN_THEMES[8].name, "Windows 95–98");
        assert_eq!(BUILTIN_THEMES[9].name, "Obsidian Glass");
        assert_eq!(BUILTIN_THEMES[14].name, "Matcha Mist");
        assert_eq!(
            builtin_theme("windows 95-98").unwrap().name,
            "Windows 95–98"
        );
        assert_eq!(builtin_theme("  WINDOWS XP  ").unwrap().name, "Windows XP");
        assert_eq!(
            builtin_theme("Windows XP (Frutiger Aero)").unwrap().name,
            "Windows XP (Frutiger Aero)"
        );
        assert_eq!(
            builtin_theme("catppuccin mocha").unwrap().name,
            "Catppuccin Mocha"
        );
        assert!(builtin_theme("BeOS").is_none());

        for entry in BUILTIN_THEMES {
            let look = entry.look();
            assert_eq!(look.clone().clamped(), look, "{}", entry.name);
        }

        // Windows 8 accent title bar switches text contrast based on accent luminance.
        let win8 = builtin_theme("Windows 8").unwrap().look().theme;
        assert_eq!(
            win8.palette_with_accent(false, Some(Color::rgb(0xFF, 0xEB, 0x3B)))
                .title_text,
            Color::rgb(0x1A, 0x1A, 0x1A)
        );
        assert_eq!(
            win8.palette_with_accent(false, Some(Color::rgb(0x00, 0x33, 0x99)))
                .title_text,
            Color::rgb(0xFF, 0xFF, 0xFF)
        );

        // Non-accent OS variants, Vista, XP Frutiger Aero, and modern themes ignore Windows accent colors.
        let green = Color::rgb(0x00, 0xFF, 0x00);
        for name in [
            "Windows 10 (non-accent)",
            "Windows 8 (non-accent)",
            "Windows Vista",
            "Windows XP (Frutiger Aero)",
            "Obsidian Glass",
            "Nord Frost",
            "Catppuccin Mocha",
            "Adwaita Dark",
            "Paper Light",
            "Matcha Mist",
        ] {
            let theme = builtin_theme(name).unwrap().look().theme;
            assert_eq!(
                theme.palette_with_accent(false, Some(green)),
                theme.palette(false),
                "{name} should ignore the Windows accent color"
            );
        }

        // Windows 95-98 uses opaque classic selection and inverted white text.
        let win9x = builtin_theme("Windows 95-98").unwrap().look().theme;
        let p9x = win9x.palette(false);
        assert_eq!(p9x.selected_fill, Color::rgb(0x00, 0x00, 0x80));
        assert_eq!(p9x.selected_text, Some(Color::rgb(0xFF, 0xFF, 0xFF)));
        assert_eq!(p9x.content_well, Some(Color::rgb(0xFF, 0xFF, 0xFF)));
        assert!(win9x.effective_scroll_bar_arrows());
        assert_eq!(win9x.effective_item_highlight_radius(), 0);

        let defaults = ThemeDefaults::default();
        assert!(defaults.is_empty());
    }

    #[test]
    fn content_well_insets_match_frame_styles() {
        assert_eq!(content_well_insets(FrameStyle::Bevel3D, false), None);
        let bevel = content_well_insets(FrameStyle::Bevel3D, true).unwrap();
        assert_eq!((bevel.outer_x, bevel.outer_y, bevel.border), (4, 2, 2));
        assert_eq!((bevel.inner_x(), bevel.inner_y()), (6, 4));
        let luna = content_well_insets(FrameStyle::Luna, true).unwrap();
        assert_eq!((luna.inner_x(), luna.inner_y()), (4, 3));
        let flat = content_well_insets(FrameStyle::Flat, true).unwrap();
        assert_eq!((flat.inner_x(), flat.inner_y()), (3, 3));
    }
}
