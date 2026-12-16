use serde::{Deserialize, Serialize};

use crate::lenient::known_or_default;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// Scales the alpha channel by `factor / 255`.
    pub const fn fade(self, factor: u8) -> Self {
        self.with_alpha(((self.a as u16 * factor as u16 + 127) / 255) as u8)
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
    }

    pub fn to_rgb_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.strip_prefix('#').unwrap_or(hex);
        let parse = |s: &str| u8::from_str_radix(s, 16).ok();
        match hex.len() {
            6 => Some(Self::rgb(
                parse(&hex[0..2])?,
                parse(&hex[2..4])?,
                parse(&hex[4..6])?,
            )),
            8 => Some(Self::rgba(
                parse(&hex[0..2])?,
                parse(&hex[2..4])?,
                parse(&hex[4..6])?,
                parse(&hex[6..8])?,
            )),
            _ => None,
        }
    }

    /// Relative luminance per WCAG 2.x, in `0.0..=1.0`.
    /// https://www.w3.org/TR/WCAG21/#dfn-relative-luminance
    pub fn luminance(self) -> f32 {
        fn channel(value: u8) -> f32 {
            let c = value as f32 / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::TRANSPARENT
    }
}

/// A color in HSV: hue in degrees `0..360`, saturation and value in `0.0..=1.0`.
/// The color picker edits in this space so dragging saturation or value keeps
/// the hue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl Color {
    /// Converts to HSV, dropping alpha.
    /// https://en.wikipedia.org/wiki/HSL_and_HSV#From_RGB
    pub fn to_hsv(self) -> Hsv {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let hue = if delta == 0.0 {
            0.0
        } else if max == r {
            60.0 * (((g - b) / delta) % 6.0)
        } else if max == g {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };
        Hsv {
            h: if hue < 0.0 { hue + 360.0 } else { hue },
            s: if max == 0.0 { 0.0 } else { delta / max },
            v: max,
        }
    }
}

impl Hsv {
    /// Converts back to RGB with the given alpha. Out-of-range components are
    /// clamped so a pointer mapping at the edge of a control is safe.
    /// https://en.wikipedia.org/wiki/HSL_and_HSV#HSV_to_RGB
    pub fn to_color(self, a: u8) -> Color {
        let h = self.h.rem_euclid(360.0);
        let s = self.s.clamp(0.0, 1.0);
        let v = self.v.clamp(0.0, 1.0);
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;
        let (r, g, b) = match h as u32 / 60 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let channel = |value: f32| ((value + m) * 255.0).round().clamp(0.0, 255.0) as u8;
        Color::rgba(channel(r), channel(g), channel(b), a)
    }
}

/// Converts a percentage (clamped to 100) into an alpha byte.
pub const fn percent_to_alpha(percent: u8) -> u8 {
    let percent = if percent > 100 { 100 } else { percent };
    ((percent as u16 * 255 + 50) / 100) as u8
}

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

/// How thick a space's scroll bar is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollBarWidth {
    /// The 4 px bar spaces have always had.
    #[default]
    Thin,
    Medium,
    Wide,
}

impl ScrollBarWidth {
    /// The bar's thickness in pixels.
    pub const fn px(self) -> i32 {
        match self {
            Self::Thin => 4,
            Self::Medium => 6,
            Self::Wide => 8,
        }
    }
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
/// item rendering (icon size, spacing, check boxes, extensions); `Custom` uses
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
            tint: DARK_TINT,
            text: DARK_TEXT,
            marquee_color: MARQUEE_COLOR_DEFAULT,
            show_marquee_border: true,
            preset: Preset::MatchExplorer,
            use_accent: false,
            fold_button: FoldButtonVisibility::OnHover,
            auto_hide_scroll_bar: false,
            scroll_bar_width: ScrollBarWidth::Thin,
            scroll_bar_shape: ScrollBarShape::Rounded,
            scroll_bar_source: ScrollBarColor::Text,
            scroll_bar_color: DARK_TEXT,
            scroll_bar_opacity: SCROLL_BAR_OPACITY_DEFAULT,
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

/// Windows 11 dark and light base colors (Fluent "solid background" and
/// "text primary" tokens).
const DARK_TINT: Color = Color::rgb(32, 32, 32);
const DARK_TEXT: Color = Color::rgb(255, 255, 255);
const LIGHT_TINT: Color = Color::rgb(243, 243, 243);
const LIGHT_TEXT: Color = Color::rgb(26, 26, 26);

/// The accent a checked item check box is filled with when the system accent is
/// unknown. Explorer always fills a checked box with the accent; Windows blue
/// is the fallback.
pub const CHECK_ACCENT: Color = Color::rgb(0x00, 0x78, 0xD4);

/// How many recently picked colors the color picker shows and the config
/// keeps.
pub const RECENT_COLORS_LIMIT: usize = 14;

/// Puts `color` at the front of `recent`, dropping an earlier copy of it and
/// anything past `RECENT_COLORS_LIMIT`.
pub fn remember_color(recent: &mut Vec<Color>, color: Color) {
    recent.retain(|existing| *existing != color);
    recent.insert(0, color);
    recent.truncate(RECENT_COLORS_LIMIT);
}

/// The default rubber-band selection box color. Explorer draws the box in the
/// system highlight color; Windows blue is what it resolves to by default.
pub const MARQUEE_COLOR_DEFAULT: Color = Color::rgb(0x00, 0x78, 0xD4);

/// Colors of an inline rename field, matching the box Explorer puts over the
/// name it is editing: an opaque system-window fill, a border (white on the
/// dark fill and black on the light one, as Explorer's thin outline is), and
/// the system highlight for the selected text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditColors {
    pub fill: Color,
    pub text: Color,
    pub selection: Color,
    pub selection_text: Color,
    pub border: Color,
}

/// Windows' default text-selection highlight (`COLOR_HIGHLIGHT`).
const HIGHLIGHT: Color = Color::rgb(0x00, 0x78, 0xD4);

impl EditColors {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                fill: Color::rgb(0x2B, 0x2B, 0x2B),
                text: Color::rgb(0xFF, 0xFF, 0xFF),
                selection: HIGHLIGHT,
                selection_text: Color::rgb(0xFF, 0xFF, 0xFF),
                border: Color::rgb(0xFF, 0xFF, 0xFF),
            }
        } else {
            Self {
                fill: Color::rgb(0xFF, 0xFF, 0xFF),
                text: Color::rgb(0x00, 0x00, 0x00),
                selection: HIGHLIGHT,
                selection_text: Color::rgb(0xFF, 0xFF, 0xFF),
                border: Color::rgb(0x00, 0x00, 0x00),
            }
        }
    }
}

/// Concrete colors for drawing a space, resolved from a `Theme`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub dark: bool,
    pub tint: Color,
    pub title_fill: Color,
    pub title_text: Color,
    pub item_text: Color,
    pub hover_fill: Color,
    pub selected_fill: Color,
    /// The rubber-band selection box's color, opaque; the painter derives the
    /// translucent fill and the border alpha from it.
    pub marquee: Color,
    pub border: Color,
    /// The scroll bar's fill, at its opacity.
    pub scroll_bar: Color,
    /// The fill of a checked item check box, the way Explorer fills it with the
    /// Windows accent regardless of the space's colors.
    pub check_fill: Color,
    pub edit: EditColors,
}

impl Palette {
    /// Replaces the selection highlight with `accent` at the alpha it
    /// already has, leaving every other color alone. The selection box
    /// follows too, since Explorer draws it in the same highlight color. The
    /// border does not: it takes the accent only by choice
    /// (`BorderSource::Accent`).
    pub fn with_accent(mut self, accent: Color) -> Self {
        self.selected_fill = accent.with_alpha(self.selected_fill.a);
        self.marquee = accent.with_alpha(255);
        self
    }
}

impl Backdrop {
    /// Whether the backdrop is a blur material drawn by DWM.
    pub const fn is_blurred(self) -> bool {
        matches!(self, Self::Acrylic | Self::Blur)
    }
}

impl Theme {
    /// The corner radius spaces are drawn with. Blur materials fill the whole
    /// window rectangle and ignore window and blur regions, so only DWM's own
    /// corners (square, small, or Windows) can clip them; other radii showed
    /// square patches of blur outside the corners. Blurred spaces therefore
    /// use the nearest DWM radius at or below the chosen one, and the chosen
    /// radius applies again with Clear or Solid.
    pub fn effective_corner_radius(&self) -> u8 {
        if !self.backdrop.is_blurred() {
            return self.corner_radius;
        }
        match self.corner_radius {
            0..corner::SMALL => corner::SQUARE,
            corner::SMALL..corner::WINDOWS => corner::SMALL,
            _ => corner::WINDOWS,
        }
    }

    /// `palette` with Windows' `accent`, when it is known. Explorer always
    /// fills a checked item check box with the accent, whatever the space's
    /// own selection colors are; the selection follows it with `use_accent`,
    /// the border with `BorderSource::Accent`, and the scroll bar with
    /// `ScrollBarColor::Accent`. Without a known accent, an accent border
    /// keeps the color mode's and an accent scroll bar the text color.
    pub fn palette_with_accent(&self, system_dark: bool, accent: Option<Color>) -> Palette {
        let mut palette = self.palette(system_dark);
        let Some(accent) = accent else {
            return palette;
        };
        // The registry accent's alpha is unreliable, so force it opaque.
        palette.check_fill = accent.with_alpha(255);
        if self.use_accent {
            palette = palette.with_accent(accent);
        }
        if self.border_source == BorderSource::Accent {
            palette.border = accent.with_alpha(palette.border.a);
        }
        if self.scroll_bar_source == ScrollBarColor::Accent {
            palette.scroll_bar = accent.with_alpha(palette.scroll_bar.a);
        }
        palette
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
        self
    }

    pub fn palette(&self, system_dark: bool) -> Palette {
        let dark = self.is_dark(system_dark);
        let (tint, text) = match (self.custom_colors, dark) {
            (true, _) => (self.tint, self.text),
            (false, true) => (DARK_TINT, DARK_TEXT),
            (false, false) => (LIGHT_TINT, LIGHT_TEXT),
        };
        let tint_alpha = match self.backdrop {
            Backdrop::Solid => 255,
            Backdrop::Acrylic | Backdrop::Blur | Backdrop::Clear | Backdrop::Wallpaper => {
                percent_to_alpha(self.tint_opacity)
            }
        };
        let shade = if dark {
            Color::rgb(0, 0, 0)
        } else {
            Color::rgb(255, 255, 255)
        };
        // Highlights are the text color at low alpha, the way Fluent's subtle
        // fills are defined, so they stay visible on any custom tint.
        let highlight = if text.luminance() > 0.5 {
            Color::rgb(255, 255, 255)
        } else {
            Color::rgb(0, 0, 0)
        };
        let border = match self.border_source {
            BorderSource::Custom => self.border_color,
            // An accent border is filled in by `palette_with_accent`.
            BorderSource::Mode | BorderSource::Accent if dark => Color::rgb(255, 255, 255),
            BorderSource::Mode | BorderSource::Accent => Color::rgb(0, 0, 0),
        };
        let scroll_bar = match self.scroll_bar_source {
            ScrollBarColor::Custom => self.scroll_bar_color,
            // An accent scroll bar is filled in by `palette_with_accent`.
            ScrollBarColor::Text | ScrollBarColor::Accent => text,
        };
        Palette {
            dark,
            tint: tint.with_alpha(tint_alpha),
            title_fill: shade.with_alpha(percent_to_alpha(self.title_shading) / 2),
            title_text: text,
            item_text: text,
            hover_fill: highlight.with_alpha(0x18),
            selected_fill: highlight.with_alpha(0x2C),
            marquee: self.marquee_color.with_alpha(255),
            border: border.with_alpha(percent_to_alpha(self.border_opacity)),
            scroll_bar: scroll_bar.fade(percent_to_alpha(self.scroll_bar_opacity)),
            check_fill: CHECK_ACCENT,
            // The rename field follows Windows' app theme, as Explorer's does,
            // rather than the space's own Color mode override.
            edit: EditColors::new(system_dark),
        }
    }
}

#[cfg(test)]
mod tests {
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
            // The fill is light in light mode and dark in dark mode, with the
            // text always contrasting against it.
            assert_eq!(edit.fill.luminance() < 0.5, dark);
            assert!((edit.fill.luminance() - edit.text.luminance()).abs() > 0.5);
            // The highlight matches Windows' default selection blue.
            assert_eq!(
                (edit.selection.r, edit.selection.g, edit.selection.b),
                (0, 120, 212)
            );
            // Explorer outlines the box in one thin line: white on the dark
            // fill, black on the light one.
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
        // The selection stays as it was without `use_accent`.
        assert_eq!(palette.marquee, theme.palette(true).marquee);
        // Without a known accent, the color mode's border.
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
        // The selection box follows the accent too, opaque.
        assert_eq!(accented.marquee, accent.with_alpha(255));
        // The check box always uses its own accent, not `with_accent`.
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
        }
        assert_eq!(theme.scroll_bar_width.px(), 4);
        assert_eq!(theme.scroll_bar_shape, ScrollBarShape::Rounded);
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
    }
}
