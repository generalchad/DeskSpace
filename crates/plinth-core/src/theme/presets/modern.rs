//! Original modern built-in themes tailored for Windows 11 and Linux desktops.

use crate::space::DEFAULT_TITLE_HEIGHT;
use crate::space_look::SpaceLook;
use crate::theme::chrome::{
    ControlStyle, FrameStyle, ScrollBarStyle, ScrollBarWidth, TitleAlignment, TitleBarStyle,
    TitleColorSource,
};
use crate::theme::color::Color;
use crate::theme::{Backdrop, BorderSource, ScrollBarColor, ScrollBarShape, Theme, ThemeMode};

use super::era_typography;

fn modern_look(theme: Theme) -> SpaceLook {
    SpaceLook {
        theme,
        gap: 10,
        padding: 10,
        title_height: DEFAULT_TITLE_HEIGHT,
        typography: Some(era_typography(
            "Segoe UI", 12.0, 600, "Segoe UI", 12.0, 13.0, 600,
        )),
    }
}

pub(super) fn obsidian_glass() -> SpaceLook {
    modern_look(Theme {
        mode: ThemeMode::Dark,
        backdrop: Backdrop::Blur,
        corner_radius: 10,
        tint_opacity: 56,
        title_shading: 34,
        show_border: true,
        border_width: 1,
        border_source: BorderSource::Custom,
        border_color: Color::rgb(0xFF, 0xFF, 0xFF),
        border_opacity: 22,
        show_shadow: true,
        shadow_size: 24,
        shadow_opacity: 50,
        custom_colors: true,
        tint: Color::rgb(0x0E, 0x11, 0x17),
        text: Color::rgb(0xF0, 0xF4, 0xFA),
        marquee_color: Color::rgb(0x60, 0xB2, 0xFF),
        use_accent: false,
        title_bar_style: TitleBarStyle::Shaded,
        frame_style: FrameStyle::GlassBevel,
        surface_sheen: 16,
        scroll_bar_style: ScrollBarStyle::Floating,
        scroll_bar_width: ScrollBarWidth::Thin,
        scroll_bar_shape: ScrollBarShape::Rounded,
        scroll_bar_source: ScrollBarColor::Custom,
        scroll_bar_color: Color::rgb(0xDC, 0xE6, 0xF5),
        scroll_bar_opacity: 42,
        control_style: ControlStyle::Fluent,
        hover_fill_color: Some(Color::rgba(0xFF, 0xFF, 0xFF, 0x16)),
        selected_fill_color: Some(Color::rgba(0x60, 0xB2, 0xFF, 0x38)),
        check_box_color: Some(Color::rgb(0x60, 0xB2, 0xFF)),
        ..Theme::default()
    })
}

pub(super) fn nord_frost() -> SpaceLook {
    modern_look(Theme {
        mode: ThemeMode::Dark,
        backdrop: Backdrop::Acrylic,
        corner_radius: 10,
        tint_opacity: 78,
        title_shading: 28,
        show_border: true,
        border_width: 1,
        border_source: BorderSource::Custom,
        border_color: Color::rgb(0x88, 0xC0, 0xD0),
        border_opacity: 30,
        show_shadow: true,
        shadow_size: 18,
        shadow_opacity: 40,
        custom_colors: true,
        tint: Color::rgb(0x2E, 0x34, 0x40),
        text: Color::rgb(0xEC, 0xEF, 0xF4),
        marquee_color: Color::rgb(0x88, 0xC0, 0xD0),
        use_accent: false,
        title_bar_style: TitleBarStyle::Shaded,
        title_divider: true,
        frame_style: FrameStyle::Flat,
        scroll_bar_style: ScrollBarStyle::Floating,
        scroll_bar_width: ScrollBarWidth::Thin,
        scroll_bar_shape: ScrollBarShape::Rounded,
        scroll_bar_source: ScrollBarColor::Custom,
        scroll_bar_color: Color::rgb(0x88, 0xC0, 0xD0),
        scroll_bar_opacity: 54,
        control_style: ControlStyle::Fluent,
        hover_fill_color: Some(Color::rgba(0xD8, 0xDE, 0xE9, 0x18)),
        selected_fill_color: Some(Color::rgba(0x88, 0xC0, 0xD0, 0x3A)),
        check_box_color: Some(Color::rgb(0x88, 0xC0, 0xD0)),
        ..Theme::default()
    })
}

pub(super) fn catppuccin_mocha() -> SpaceLook {
    modern_look(Theme {
        mode: ThemeMode::Dark,
        backdrop: Backdrop::Acrylic,
        corner_radius: 12,
        tint_opacity: 82,
        title_shading: 60,
        show_border: true,
        border_width: 1,
        border_source: BorderSource::Custom,
        border_color: Color::rgb(0xCB, 0xA6, 0xF7),
        border_opacity: 32,
        show_shadow: true,
        shadow_size: 20,
        shadow_opacity: 44,
        custom_colors: true,
        tint: Color::rgb(0x1E, 0x1E, 0x2E),
        text: Color::rgb(0xCD, 0xD6, 0xF4),
        marquee_color: Color::rgb(0xCB, 0xA6, 0xF7),
        use_accent: false,
        title_bar_style: TitleBarStyle::Shaded,
        title_color_source: TitleColorSource::Custom,
        title_fill_color: Color::rgb(0x11, 0x11, 0x1B),
        title_divider: true,
        frame_style: FrameStyle::Flat,
        scroll_bar_style: ScrollBarStyle::Floating,
        scroll_bar_width: ScrollBarWidth::Thin,
        scroll_bar_shape: ScrollBarShape::Rounded,
        scroll_bar_source: ScrollBarColor::Custom,
        scroll_bar_color: Color::rgb(0xB4, 0xBE, 0xFE),
        scroll_bar_opacity: 52,
        control_style: ControlStyle::Fluent,
        hover_fill_color: Some(Color::rgba(0xB4, 0xBE, 0xFE, 0x18)),
        selected_fill_color: Some(Color::rgba(0xCB, 0xA6, 0xF7, 0x3A)),
        check_box_color: Some(Color::rgb(0xB4, 0xBE, 0xFE)),
        ..Theme::default()
    })
}

pub(super) fn adwaita_dark() -> SpaceLook {
    modern_look(Theme {
        mode: ThemeMode::Dark,
        backdrop: Backdrop::Wallpaper,
        corner_radius: 12,
        tint_opacity: 86,
        title_shading: 72,
        show_border: true,
        border_width: 1,
        border_source: BorderSource::Custom,
        border_color: Color::rgb(0xFF, 0xFF, 0xFF),
        border_opacity: 16,
        show_shadow: true,
        shadow_size: 20,
        shadow_opacity: 46,
        custom_colors: true,
        tint: Color::rgb(0x24, 0x24, 0x24),
        text: Color::rgb(0xFF, 0xFF, 0xFF),
        marquee_color: Color::rgb(0x35, 0x84, 0xE4),
        use_accent: false,
        title_bar_style: TitleBarStyle::Shaded,
        title_color_source: TitleColorSource::Custom,
        title_fill_color: Color::rgb(0x30, 0x30, 0x30),
        title_alignment: TitleAlignment::Center,
        title_divider: true,
        frame_style: FrameStyle::Flat,
        scroll_bar_style: ScrollBarStyle::Floating,
        scroll_bar_width: ScrollBarWidth::Thin,
        scroll_bar_shape: ScrollBarShape::Rounded,
        scroll_bar_source: ScrollBarColor::Custom,
        scroll_bar_color: Color::rgb(0xDE, 0xDD, 0xDA),
        scroll_bar_opacity: 45,
        control_style: ControlStyle::Fluent,
        hover_fill_color: Some(Color::rgba(0xFF, 0xFF, 0xFF, 0x14)),
        selected_fill_color: Some(Color::rgba(0x35, 0x84, 0xE4, 0x48)),
        check_box_color: Some(Color::rgb(0x35, 0x84, 0xE4)),
        ..Theme::default()
    })
}

pub(super) fn paper_light() -> SpaceLook {
    modern_look(Theme {
        mode: ThemeMode::Light,
        backdrop: Backdrop::Wallpaper,
        corner_radius: 10,
        tint_opacity: 80,
        title_shading: 56,
        show_border: true,
        border_width: 1,
        border_source: BorderSource::Custom,
        border_color: Color::rgb(0x8A, 0x7C, 0x6D),
        border_opacity: 28,
        show_shadow: true,
        shadow_size: 16,
        shadow_opacity: 22,
        custom_colors: true,
        tint: Color::rgb(0xF7, 0xF4, 0xEE),
        text: Color::rgb(0x20, 0x1E, 0x1C),
        marquee_color: Color::rgb(0xC6, 0x72, 0x3B),
        use_accent: false,
        title_bar_style: TitleBarStyle::Shaded,
        title_color_source: TitleColorSource::Custom,
        title_fill_color: Color::rgb(0xEA, 0xE4, 0xD9),
        title_divider: true,
        frame_style: FrameStyle::Flat,
        scroll_bar_style: ScrollBarStyle::Floating,
        scroll_bar_width: ScrollBarWidth::Thin,
        scroll_bar_shape: ScrollBarShape::Rounded,
        scroll_bar_source: ScrollBarColor::Custom,
        scroll_bar_color: Color::rgb(0x7A, 0x72, 0x68),
        scroll_bar_opacity: 48,
        control_style: ControlStyle::Fluent,
        hover_fill_color: Some(Color::rgba(0x20, 0x1E, 0x1C, 0x12)),
        selected_fill_color: Some(Color::rgba(0xC6, 0x72, 0x3B, 0x32)),
        check_box_color: Some(Color::rgb(0xC6, 0x72, 0x3B)),
        ..Theme::default()
    })
}

pub(super) fn matcha_mist() -> SpaceLook {
    modern_look(Theme {
        mode: ThemeMode::Light,
        backdrop: Backdrop::Acrylic,
        corner_radius: 10,
        tint_opacity: 72,
        title_shading: 22,
        show_border: true,
        border_width: 1,
        border_source: BorderSource::Custom,
        border_color: Color::rgb(0x3A, 0x8D, 0x6A),
        border_opacity: 28,
        show_shadow: true,
        shadow_size: 16,
        shadow_opacity: 22,
        custom_colors: true,
        tint: Color::rgb(0xEE, 0xF5, 0xF0),
        text: Color::rgb(0x1A, 0x2B, 0x22),
        marquee_color: Color::rgb(0x3A, 0x8D, 0x6A),
        use_accent: false,
        title_bar_style: TitleBarStyle::Shaded,
        title_divider: true,
        frame_style: FrameStyle::Flat,
        scroll_bar_style: ScrollBarStyle::Floating,
        scroll_bar_width: ScrollBarWidth::Thin,
        scroll_bar_shape: ScrollBarShape::Rounded,
        scroll_bar_source: ScrollBarColor::Custom,
        scroll_bar_color: Color::rgb(0x3A, 0x8D, 0x6A),
        scroll_bar_opacity: 50,
        control_style: ControlStyle::Fluent,
        hover_fill_color: Some(Color::rgba(0x1A, 0x2B, 0x22, 0x12)),
        selected_fill_color: Some(Color::rgba(0x3A, 0x8D, 0x6A, 0x34)),
        check_box_color: Some(Color::rgb(0x3A, 0x8D, 0x6A)),
        ..Theme::default()
    })
}
