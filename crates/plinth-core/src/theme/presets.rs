//! Compiled-in Windows OS-era themes (`Windows 11` through `Windows 95–98`).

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

/// The six bespoke Windows OS themes, newest to classic.
pub const BUILTIN_THEMES: [BuiltinTheme; 6] = [
    BuiltinTheme {
        name: "Windows 11",
        build: windows_11,
    },
    BuiltinTheme {
        name: "Windows 10",
        build: windows_10,
    },
    BuiltinTheme {
        name: "Windows 8",
        build: windows_8,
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
        name: "Windows 95–98",
        build: windows_95_98,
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

fn windows_vista() -> SpaceLook {
    SpaceLook {
        theme: Theme {
            mode: ThemeMode::Light,
            backdrop: Backdrop::Blur,
            corner_radius: 8,
            tint_opacity: 42,
            title_shading: 38,
            show_border: true,
            border_width: 1,
            border_source: BorderSource::Custom,
            border_color: Color::rgb(0x1E, 0x39, 0x5B),
            border_opacity: 80,
            show_shadow: true,
            shadow_size: 22,
            shadow_opacity: 45,
            custom_colors: true,
            tint: Color::rgb(0xD8, 0xE8, 0xF5),
            text: Color::rgb(0x10, 0x10, 0x10),
            use_accent: true,
            title_bar_style: TitleBarStyle::AeroGlass,
            title_color_source: TitleColorSource::Accent,
            title_fill_color: Color::rgb(0x45, 0x80, 0xC4),
            title_text_source: TitleTextSource::Custom,
            title_text_color: Color::rgb(0x00, 0x00, 0x00),
            title_text_effect: TitleTextEffect::GlassGlow,
            frame_style: FrameStyle::GlassBevel,
            surface_sheen: 45,
            scroll_bar_style: ScrollBarStyle::Aero,
            scroll_bar_width: ScrollBarWidth::Classic,
            scroll_bar_shape: ScrollBarShape::Rounded,
            scroll_bar_source: ScrollBarColor::Custom,
            scroll_bar_color: Color::rgb(0xC2, 0xD6, 0xEB),
            scroll_bar_opacity: 92,
            scroll_bar_track_color: Some(Color::rgba(0xEC, 0xF2, 0xF8, 0xDC)),
            scroll_bar_arrows: true,
            control_style: ControlStyle::Aero,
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
