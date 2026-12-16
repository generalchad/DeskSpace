//! Compiled-in Windows OS-era and modern themes.

mod modern;

use crate::layout::GridSpec;
use crate::space::DEFAULT_TITLE_HEIGHT;
use crate::space_look::SpaceLook;
use crate::typography::{Font, Role, Typography};

use super::chrome::{
    ControlStyle, CornerRounding, FrameStyle, ScrollBarStyle, ScrollBarWidth, TitleAlignment,
    TitleBarStyle, TitleColorSource, TitleTextEffect, TitleTextSource,
};
use super::color::Color;
use super::{Backdrop, BorderSource, ScrollBarColor, ScrollBarShape, Theme, ThemeMode};

/// One compiled-in theme preset, listed in Settings ahead of user theme files.
#[derive(Debug, Clone, Copy)]
pub struct BuiltinTheme {
    pub name: &'static str,
    build: fn() -> SpaceLook,
}

impl BuiltinTheme {
    pub fn look(self) -> SpaceLook {
        (self.build)().clamped()
    }
}

/// Compiled-in Windows OS-era themes, newest to classic.
pub const BUILTIN_THEMES: &[BuiltinTheme] = &[
    BuiltinTheme {
        name: "Windows 11",
        build: windows_11,
    },
    BuiltinTheme {
        name: "Windows 10",
        build: windows_10,
    },
    BuiltinTheme {
        name: "Windows 10 (non-accent)",
        build: windows_10_non_accent,
    },
    BuiltinTheme {
        name: "Windows 8",
        build: windows_8,
    },
    BuiltinTheme {
        name: "Windows 8 (non-accent)",
        build: windows_8_non_accent,
    },
    BuiltinTheme {
        name: "Windows Vista",
        build: windows_vista,
    },
    BuiltinTheme {
        name: "Windows XP",
        build: windows_xp,
    },
    BuiltinTheme {
        name: "Windows XP (Frutiger Aero)",
        build: windows_xp_frutiger_aero,
    },
    BuiltinTheme {
        name: "Windows 95–98",
        build: windows_95_98,
    },
    BuiltinTheme {
        name: "Obsidian Glass",
        build: modern::obsidian_glass,
    },
    BuiltinTheme {
        name: "Nord Frost",
        build: modern::nord_frost,
    },
    BuiltinTheme {
        name: "Catppuccin Mocha",
        build: modern::catppuccin_mocha,
    },
    BuiltinTheme {
        name: "Adwaita Dark",
        build: modern::adwaita_dark,
    },
    BuiltinTheme {
        name: "Paper Light",
        build: modern::paper_light,
    },
    BuiltinTheme {
        name: "Matcha Mist",
        build: modern::matcha_mist,
    },
];

/// Finds a built-in theme by name (case-insensitive, treating `-` and `–` as
/// equivalent so `"windows 95-98"` matches `"Windows 95–98"`).
pub fn builtin_theme(name: &str) -> Option<&'static BuiltinTheme> {
    let normalize = |text: &str| text.trim().to_ascii_lowercase().replace(['–', '—'], "-");
    let needle = normalize(name);
    BUILTIN_THEMES
        .iter()
        .find(|entry| normalize(entry.name) == needle)
}

fn era_typography(
    title_family: &str,
    title_size: f32,
    title_weight: u16,
    body_family: &str,
    body_size: f32,
    zoom_size: f32,
    zoom_weight: u16,
) -> Typography {
    let mut typo = Typography::new();
    typo.set(
        Role::SpaceTitle,
        Font::new(title_family, title_size, title_weight),
    );
    typo.set(Role::ItemLabel, Font::new(body_family, body_size, 400));
    typo.set(Role::Details, Font::new(body_family, body_size, 400));
    typo.set(Role::Placeholder, Font::new(body_family, body_size, 400));
    typo.set(Role::Zoom, Font::new(body_family, zoom_size, zoom_weight));
    typo
}

fn windows_11() -> SpaceLook {
    SpaceLook {
        theme: Theme::default(),
        gap: GridSpec::default().gap,
        padding: GridSpec::default().padding,
        title_height: DEFAULT_TITLE_HEIGHT,
        typography: Some(Typography::new()),
    }
}

fn windows_10() -> SpaceLook {
    SpaceLook {
        theme: Theme {
            mode: ThemeMode::System,
            backdrop: Backdrop::Acrylic,
            corner_radius: 0,
            tint_opacity: 72,
            title_shading: 22,
            show_border: true,
            border_width: 1,
            border_source: BorderSource::Accent,
            border_opacity: 85,
            show_shadow: true,
            shadow_size: 12,
            shadow_opacity: 28,
            use_accent: true,
            title_bar_style: TitleBarStyle::Solid,
            title_color_source: TitleColorSource::Auto,
            title_divider: true,
            frame_style: FrameStyle::Flat,
            scroll_bar_style: ScrollBarStyle::FlatTracked,
            scroll_bar_width: ScrollBarWidth::Classic,
            scroll_bar_shape: ScrollBarShape::Square,
            scroll_bar_source: ScrollBarColor::Text,
            scroll_bar_opacity: 52,
            scroll_bar_arrows: true,
            control_style: ControlStyle::Flat,
            ..Theme::default()
        },
        gap: 10,
        padding: 10,
        title_height: 28,
        typography: Some(era_typography(
            "Segoe UI", 12.0, 400, "Segoe UI", 12.0, 13.0, 600,
        )),
    }
}

fn windows_10_non_accent() -> SpaceLook {
    let mut look = windows_10();
    look.theme.use_accent = false;
    look.theme.border_source = BorderSource::Custom;
    look.theme.border_color = Color::rgb(0x00, 0x78, 0xD7);
    look.theme.marquee_color = Color::rgb(0x00, 0x78, 0xD7);
    look.theme.selected_fill_color = Some(Color::rgba(0x00, 0x78, 0xD7, 0x48));
    look.theme.check_box_color = Some(Color::rgb(0x00, 0x78, 0xD7));
    look
}

fn windows_8() -> SpaceLook {
    SpaceLook {
        theme: Theme {
            mode: ThemeMode::Light,
            backdrop: Backdrop::Solid,
            corner_radius: 0,
            tint_opacity: 100,
            title_shading: 0,
            show_border: true,
            border_width: 2,
            border_source: BorderSource::Accent,
            border_opacity: 100,
            show_shadow: false,
            custom_colors: true,
            tint: Color::rgb(0xFF, 0xFF, 0xFF),
            text: Color::rgb(0x1A, 0x1A, 0x1A),
            use_accent: true,
            title_bar_style: TitleBarStyle::Solid,
            title_color_source: TitleColorSource::Accent,
            title_fill_color: Color::rgb(0x00, 0x78, 0xD7),
            title_text_source: TitleTextSource::AutoContrast,
            title_alignment: TitleAlignment::Center,
            frame_style: FrameStyle::Flat,
            scroll_bar_style: ScrollBarStyle::FlatTracked,
            scroll_bar_width: ScrollBarWidth::Classic,
            scroll_bar_shape: ScrollBarShape::Square,
            scroll_bar_source: ScrollBarColor::Text,
            scroll_bar_opacity: 45,
            scroll_bar_track_color: Some(Color::rgb(0xF0, 0xF0, 0xF0)),
            scroll_bar_arrows: true,
            control_style: ControlStyle::Flat,
            ..Theme::default()
        },
        gap: 10,
        padding: 10,
        title_height: 30,
        typography: Some(era_typography(
            "Segoe UI", 12.0, 400, "Segoe UI", 12.0, 13.0, 400,
        )),
    }
}

fn windows_8_non_accent() -> SpaceLook {
    let mut look = windows_8();
    look.theme.use_accent = false;
    look.theme.border_source = BorderSource::Custom;
    look.theme.border_color = Color::rgb(0x6A, 0xB0, 0xEB);
    look.theme.title_color_source = TitleColorSource::Custom;
    look.theme.title_fill_color = Color::rgb(0x6A, 0xB0, 0xEB);
    look.theme.marquee_color = Color::rgb(0x33, 0x99, 0xFF);
    look.theme.selected_fill_color = Some(Color::rgba(0x33, 0x99, 0xFF, 0x48));
    look.theme.check_box_color = Some(Color::rgb(0x1B, 0xA1, 0xE2));
    look
}

fn windows_vista() -> SpaceLook {
    SpaceLook {
        theme: Theme {
            mode: ThemeMode::Light,
            backdrop: Backdrop::Blur,
            corner_radius: 8,
            tint_opacity: 48,
            title_shading: 52,
            show_border: true,
            border_width: 1,
            border_source: BorderSource::Custom,
            border_color: Color::rgb(0x38, 0x6B, 0x9E),
            border_opacity: 72,
            show_shadow: true,
            shadow_size: 24,
            shadow_opacity: 42,
            custom_colors: true,
            tint: Color::rgb(0xF0, 0xF8, 0xFF),
            text: Color::rgb(0x0C, 0x16, 0x24),
            marquee_color: Color::rgb(0x33, 0x99, 0xFF),
            use_accent: false,
            title_bar_style: TitleBarStyle::AeroGlass,
            title_color_source: TitleColorSource::Custom,
            title_fill_color: Color::rgb(0x78, 0xBE, 0xF4),
            title_fill_end: Color::rgb(0xA8, 0xDC, 0xFF),
            title_text_source: TitleTextSource::Custom,
            title_text_color: Color::rgb(0x00, 0x00, 0x00),
            title_text_effect: TitleTextEffect::GlassGlow,
            title_divider: true,
            frame_style: FrameStyle::GlassBevel,
            surface_sheen: 78,
            scroll_bar_style: ScrollBarStyle::Aero,
            scroll_bar_width: ScrollBarWidth::Classic,
            scroll_bar_shape: ScrollBarShape::Rounded,
            scroll_bar_source: ScrollBarColor::Custom,
            scroll_bar_color: Color::rgb(0xB8, 0xDA, 0xF8),
            scroll_bar_opacity: 84,
            scroll_bar_track_color: Some(Color::rgba(0xF0, 0xF8, 0xFF, 0x8C)),
            scroll_bar_arrows: true,
            control_style: ControlStyle::Aero,
            hover_fill_color: Some(Color::rgba(0xCE, 0xE9, 0xFF, 0x85)),
            selected_fill_color: Some(Color::rgba(0x8E, 0xCC, 0xFC, 0xA8)),
            check_box_color: Some(Color::rgb(0x28, 0x8F, 0xE6)),
            ..Theme::default()
        },
        gap: 10,
        padding: 10,
        title_height: 30,
        typography: Some(era_typography(
            "Segoe UI", 12.0, 400, "Segoe UI", 12.0, 13.0, 400,
        )),
    }
}

fn windows_xp() -> SpaceLook {
    SpaceLook {
        theme: Theme {
            mode: ThemeMode::Light,
            backdrop: Backdrop::Solid,
            corner_radius: 8,
            tint_opacity: 100,
            title_shading: 0,
            show_border: true,
            border_width: 3,
            border_source: BorderSource::Custom,
            border_color: Color::rgb(0x00, 0x54, 0xE3),
            border_opacity: 100,
            show_shadow: true,
            shadow_size: 10,
            shadow_opacity: 25,
            custom_colors: true,
            tint: Color::rgb(0xEC, 0xE9, 0xD8),
            text: Color::rgb(0x00, 0x00, 0x00),
            marquee_color: Color::rgb(0x31, 0x6A, 0xC5),
            use_accent: false,
            title_bar_style: TitleBarStyle::VerticalGradient,
            title_color_source: TitleColorSource::Custom,
            title_fill_color: Color::rgb(0x09, 0x97, 0xFF),
            title_fill_end: Color::rgb(0x00, 0x53, 0xEE),
            title_text_source: TitleTextSource::Custom,
            title_text_color: Color::rgb(0xFF, 0xFF, 0xFF),
            title_text_effect: TitleTextEffect::DropShadow,
            frame_style: FrameStyle::Luna,
            corner_rounding: CornerRounding::TopOnly,
            content_well_color: Some(Color::rgb(0xFF, 0xFF, 0xFF)),
            scroll_bar_style: ScrollBarStyle::Luna,
            scroll_bar_width: ScrollBarWidth::Classic,
            scroll_bar_shape: ScrollBarShape::Square,
            scroll_bar_source: ScrollBarColor::Custom,
            scroll_bar_color: Color::rgb(0xB9, 0xD1, 0xFA),
            scroll_bar_opacity: 100,
            scroll_bar_track_color: Some(Color::rgb(0xF5, 0xF4, 0xEF)),
            scroll_bar_arrows: true,
            control_style: ControlStyle::Luna,
            check_box_color: Some(Color::rgb(0x21, 0xA1, 0x21)),
            ..Theme::default()
        },
        gap: 8,
        padding: 10,
        title_height: 30,
        typography: Some(era_typography(
            "Trebuchet MS",
            13.0,
            700,
            "Tahoma",
            11.0,
            12.0,
            700,
        )),
    }
}

fn windows_xp_frutiger_aero() -> SpaceLook {
    let mut look = windows_xp();
    look.theme = Theme {
        mode: ThemeMode::Light,
        backdrop: Backdrop::Blur,
        corner_radius: 8,
        tint_opacity: 54,
        title_shading: 78,
        show_border: true,
        border_width: 2,
        border_source: BorderSource::Custom,
        border_color: Color::rgb(0x14, 0x7C, 0xE2),
        border_opacity: 84,
        show_shadow: true,
        shadow_size: 20,
        shadow_opacity: 38,
        custom_colors: true,
        tint: Color::rgb(0xE6, 0xF6, 0xFF),
        text: Color::rgb(0x0B, 0x1D, 0x33),
        marquee_color: Color::rgb(0x18, 0xA0, 0xF0),
        use_accent: false,
        title_bar_style: TitleBarStyle::AeroGlass,
        title_color_source: TitleColorSource::Custom,
        title_fill_color: Color::rgb(0x12, 0x7C, 0xE8),
        title_fill_end: Color::rgb(0x2E, 0xC4, 0xFF),
        title_text_source: TitleTextSource::Custom,
        title_text_color: Color::rgb(0xFF, 0xFF, 0xFF),
        title_text_effect: TitleTextEffect::DropShadow,
        title_divider: true,
        frame_style: FrameStyle::GlassBevel,
        corner_rounding: CornerRounding::TopOnly,
        surface_sheen: 72,
        scroll_bar_style: ScrollBarStyle::Aero,
        scroll_bar_width: ScrollBarWidth::Classic,
        scroll_bar_shape: ScrollBarShape::Rounded,
        scroll_bar_source: ScrollBarColor::Custom,
        scroll_bar_color: Color::rgb(0x96, 0xD8, 0xFF),
        scroll_bar_opacity: 86,
        scroll_bar_track_color: Some(Color::rgba(0xE6, 0xF7, 0xFF, 0x98)),
        scroll_bar_arrows: true,
        control_style: ControlStyle::Aero,
        hover_fill_color: Some(Color::rgba(0xB8, 0xEA, 0xFF, 0x82)),
        selected_fill_color: Some(Color::rgba(0x64, 0xC8, 0xFF, 0xA0)),
        check_box_color: Some(Color::rgb(0x32, 0xB8, 0x28)),
        ..Theme::default()
    };
    look
}

fn windows_95_98() -> SpaceLook {
    SpaceLook {
        theme: Theme {
            mode: ThemeMode::Light,
            backdrop: Backdrop::Solid,
            corner_radius: 0,
            tint_opacity: 100,
            title_shading: 0,
            show_border: true,
            border_width: 3,
            border_source: BorderSource::Custom,
            border_color: Color::rgb(0xC0, 0xC0, 0xC0),
            border_opacity: 100,
            show_shadow: false,
            custom_colors: true,
            tint: Color::rgb(0xC0, 0xC0, 0xC0),
            text: Color::rgb(0x00, 0x00, 0x00),
            marquee_color: Color::rgb(0x00, 0x00, 0x80),
            use_accent: false,
            title_bar_style: TitleBarStyle::HorizontalGradient,
            title_color_source: TitleColorSource::Custom,
            title_fill_color: Color::rgb(0x00, 0x00, 0x80),
            title_fill_end: Color::rgb(0x10, 0x84, 0xD0),
            title_text_source: TitleTextSource::Custom,
            title_text_color: Color::rgb(0xFF, 0xFF, 0xFF),
            frame_style: FrameStyle::Bevel3D,
            content_well_color: Some(Color::rgb(0xFF, 0xFF, 0xFF)),
            scroll_bar_style: ScrollBarStyle::Classic3D,
            scroll_bar_width: ScrollBarWidth::Classic,
            scroll_bar_shape: ScrollBarShape::Square,
            scroll_bar_source: ScrollBarColor::Custom,
            scroll_bar_color: Color::rgb(0xC0, 0xC0, 0xC0),
            scroll_bar_opacity: 100,
            scroll_bar_track_color: Some(Color::rgb(0xDF, 0xDF, 0xDF)),
            scroll_bar_arrows: true,
            control_style: ControlStyle::Classic,
            check_box_color: Some(Color::rgb(0x00, 0x00, 0x00)),
            ..Theme::default()
        },
        gap: 8,
        padding: 10,
        title_height: 24,
        typography: Some(era_typography(
            "Microsoft Sans Serif",
            12.0,
            700,
            "Microsoft Sans Serif",
            11.0,
            12.0,
            700,
        )),
    }
}
