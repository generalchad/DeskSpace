//! Resolved concrete colors for drawing a space and its chrome.

use super::chrome::{
    ControlStyle, ScrollBarStyle, TitleBarStyle, TitleColorSource, TitleTextSource,
};
use super::color::{CHECK_ACCENT, Color, percent_to_alpha};
use super::{BorderSource, ScrollBarColor, Theme};

/// Windows 11 dark and light base colors (Fluent "solid background" and
/// "text primary" tokens).
pub(super) const DARK_TINT: Color = Color::rgb(32, 32, 32);
pub(super) const DARK_TEXT: Color = Color::rgb(255, 255, 255);
pub(super) const LIGHT_TINT: Color = Color::rgb(243, 243, 243);
pub(super) const LIGHT_TEXT: Color = Color::rgb(26, 26, 26);

/// Windows' default text-selection highlight (`COLOR_HIGHLIGHT`).
const HIGHLIGHT: Color = Color::rgb(0x00, 0x78, 0xD4);

/// Colors of an inline rename field, matching the box Explorer puts over the
/// name it is editing: an opaque system-window fill, a border, and the system
/// highlight for the selected text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditColors {
    pub fill: Color,
    pub text: Color,
    pub selection: Color,
    pub selection_text: Color,
    pub border: Color,
}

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
    /// End color of a gradient title bar; equals `title_fill` otherwise.
    pub title_fill_end: Color,
    pub title_text: Color,
    pub item_text: Color,
    pub hover_fill: Color,
    pub selected_fill: Color,
    /// Text color override for selected items (e.g. classic inverted white on
    /// navy); `None` keeps `item_text`.
    pub selected_text: Option<Color>,
    /// The rubber-band selection box's color, opaque; the painter derives the
    /// translucent fill and the border alpha from it.
    pub marquee: Color,
    pub border: Color,
    /// The scroll bar thumb's fill, at its opacity.
    pub scroll_bar: Color,
    /// The scroll bar track's fill (`Color::TRANSPARENT` when floating).
    pub scroll_bar_track: Color,
    /// Optional interior content well fill (used by classic 95–98 / XP frames).
    pub content_well: Option<Color>,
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

fn resolve_title_fills(theme: &Theme, dark: bool, tint: Color, shade: Color) -> (Color, Color) {
    let shaded_alpha = percent_to_alpha(theme.title_shading) / 2;
    let glass_alpha = percent_to_alpha(theme.title_shading);
    match theme.title_color_source {
        TitleColorSource::Auto => match theme.title_bar_style {
            TitleBarStyle::Shaded => {
                let fill = shade.with_alpha(shaded_alpha);
                (fill, fill)
            }
            TitleBarStyle::AeroGlass => {
                let fill = tint.with_alpha(glass_alpha);
                (fill, fill)
            }
            TitleBarStyle::Solid
            | TitleBarStyle::HorizontalGradient
            | TitleBarStyle::VerticalGradient => {
                let weight = percent_to_alpha(theme.title_shading) / 2;
                let base = if dark {
                    tint.mix_rgb(Color::rgb(0, 0, 0), weight)
                } else {
                    tint.mix_rgb(Color::rgb(255, 255, 255), weight)
                };
                (base, base)
            }
        },
        TitleColorSource::Accent | TitleColorSource::Custom => {
            let alpha = match theme.title_bar_style {
                TitleBarStyle::Shaded => shaded_alpha,
                TitleBarStyle::AeroGlass => glass_alpha,
                TitleBarStyle::Solid
                | TitleBarStyle::HorizontalGradient
                | TitleBarStyle::VerticalGradient => 255,
            };
            let start = theme.title_fill_color.with_alpha(alpha);
            let end = match theme.title_bar_style {
                TitleBarStyle::HorizontalGradient
                | TitleBarStyle::VerticalGradient
                | TitleBarStyle::AeroGlass => theme.title_fill_end.with_alpha(alpha),
                _ => start,
            };
            (start, end)
        }
    }
}

fn resolve_title_text(theme: &Theme, title_fill: Color, item_text: Color) -> Color {
    match theme.title_text_source {
        TitleTextSource::Body => item_text,
        TitleTextSource::Custom => theme.title_text_color,
        TitleTextSource::AutoContrast => {
            if title_fill.a < 140 {
                item_text
            } else if title_fill.luminance() < 0.38 {
                Color::rgb(255, 255, 255)
            } else {
                Color::rgb(0x1A, 0x1A, 0x1A)
            }
        }
    }
}

fn resolve_edit_colors(theme: &Theme, system_dark: bool) -> EditColors {
    let classic_light = matches!(
        theme.control_style,
        ControlStyle::Classic | ControlStyle::Luna | ControlStyle::Aero
    );
    let mut edit = EditColors::new(if classic_light { false } else { system_dark });
    if theme.control_style == ControlStyle::Classic {
        edit.selection = Color::rgb(0x00, 0x00, 0x80);
    } else if theme.control_style == ControlStyle::Luna {
        edit.selection = Color::rgb(0x31, 0x6A, 0xC5);
        edit.border = Color::rgb(0x7F, 0x9D, 0xB9);
    }
    if let Some(fill) = theme.edit_fill_color {
        edit.fill = fill.with_alpha(255);
    }
    if let Some(text) = theme.edit_text_color {
        edit.text = text.with_alpha(255);
    }
    if let Some(border) = theme.edit_border_color {
        edit.border = border.with_alpha(255);
    }
    edit
}

impl Theme {
    /// `palette` with Windows' `accent`, when it is known. Explorer always
    /// fills a checked item check box with the accent, whatever the space's
    /// own selection colors are; the selection follows it with `use_accent`,
    /// the border with `BorderSource::Accent`, the scroll bar with
    /// `ScrollBarColor::Accent`, and the title bar with
    /// `TitleColorSource::Accent`.
    pub fn palette_with_accent(&self, system_dark: bool, accent: Option<Color>) -> Palette {
        let mut palette = self.palette(system_dark);
        let Some(accent) = accent else {
            return palette;
        };
        if self.check_box_color.is_none() {
            // The registry accent's alpha is unreliable, so force it opaque.
            palette.check_fill = accent.with_alpha(255);
        }
        if self.use_accent {
            palette = palette.with_accent(accent);
        }
        if self.border_source == BorderSource::Accent {
            palette.border = accent.with_alpha(palette.border.a);
        }
        if self.scroll_bar_source == ScrollBarColor::Accent {
            palette.scroll_bar = accent.with_alpha(palette.scroll_bar.a);
        }
        if self.title_color_source == TitleColorSource::Accent {
            palette.title_fill = accent.with_alpha(palette.title_fill.a);
            palette.title_fill_end = accent.with_alpha(palette.title_fill_end.a);
            palette.title_text = resolve_title_text(self, palette.title_fill, palette.item_text);
        }
        palette
    }

    pub fn palette(&self, system_dark: bool) -> Palette {
        let dark = self.is_dark(system_dark);
        let (tint, text) = match (self.custom_colors, dark) {
            (true, _) => (self.tint, self.text),
            (false, true) => (DARK_TINT, DARK_TEXT),
            (false, false) => (LIGHT_TINT, LIGHT_TEXT),
        };
        let tint_alpha = match self.backdrop {
            super::Backdrop::Solid => 255,
            super::Backdrop::Acrylic
            | super::Backdrop::Blur
            | super::Backdrop::Clear
            | super::Backdrop::Wallpaper => percent_to_alpha(self.tint_opacity),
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
        let scroll_bar_track = if self.scroll_bar_style == ScrollBarStyle::Floating {
            Color::TRANSPARENT
        } else if let Some(track) = self.scroll_bar_track_color {
            track
        } else if dark {
            Color::rgba(0x2B, 0x2B, 0x2B, 0xD8)
        } else {
            Color::rgba(0xF0, 0xF0, 0xF0, 0xE8)
        };
        let (title_fill, title_fill_end) = resolve_title_fills(self, dark, tint, shade);
        let title_text = resolve_title_text(self, title_fill, text);
        let hover_fill = self.hover_fill_color.unwrap_or(match self.control_style {
            ControlStyle::Fluent | ControlStyle::Flat => highlight.with_alpha(0x18),
            ControlStyle::Aero => Color::rgba(0xB8, 0xD8, 0xFA, 0x68),
            ControlStyle::Luna => Color::rgba(0x31, 0x6A, 0xC5, 0x26),
            ControlStyle::Classic => Color::rgba(0x00, 0x00, 0x80, 0x24),
        });
        let selected_fill = self
            .selected_fill_color
            .unwrap_or(match self.control_style {
                ControlStyle::Fluent | ControlStyle::Flat => highlight.with_alpha(0x2C),
                ControlStyle::Aero => Color::rgba(0x8E, 0xC2, 0xF5, 0x90),
                ControlStyle::Luna => Color::rgba(0x31, 0x6A, 0xC5, 0x52),
                ControlStyle::Classic => Color::rgb(0x00, 0x00, 0x80),
            });
        let selected_text = self.selected_text_color.or_else(|| {
            (self.control_style == ControlStyle::Classic).then_some(Color::rgb(0xFF, 0xFF, 0xFF))
        });

        Palette {
            dark,
            tint: tint.with_alpha(tint_alpha),
            title_fill,
            title_fill_end,
            title_text,
            item_text: text,
            hover_fill,
            selected_fill,
            selected_text,
            marquee: self.marquee_color.with_alpha(255),
            border: border.with_alpha(percent_to_alpha(self.border_opacity)),
            scroll_bar: scroll_bar.fade(percent_to_alpha(self.scroll_bar_opacity)),
            scroll_bar_track,
            content_well: self.content_well_color,
            check_fill: self.check_box_color.unwrap_or(CHECK_ACCENT).with_alpha(255),
            edit: resolve_edit_colors(self, system_dark),
        }
    }
}
