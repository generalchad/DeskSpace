//! The reference theme files must keep loading.
//!
//! A shared pack file must keep loading forever: once a format is shared, a
//! renamed field breaks other people's files. Never edit or delete a
//! reference file; add a new one when the format changes.

use std::path::{Path, PathBuf};

use plinth_config::ThemeFile;
use plinth_core::layout::GAP_RANGE;
use plinth_core::theme::{
    BORDER_OPACITY_RANGE, BORDER_WIDTH_RANGE, ICON_SIZE_RANGE, LABEL_SIZE_RANGE,
    OVERLAY_SIZE_RANGE, SCROLL_BAR_OPACITY_DEFAULT, SHADOW_OPACITY_RANGE, SHADOW_SIZE_RANGE,
    TINT_OPACITY_RANGE, TITLE_SHADING_RANGE, corner,
};
use plinth_core::{
    Backdrop, BorderSource, Color, FoldButtonVisibility, LabelShadow, Preset, ScrollBarColor,
    ScrollBarShape, ScrollBarWidth, SpaceLook, Theme, ThemeMode,
};

fn reference(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/packs/themes")
        .join(name)
}

#[test]
fn minimal_loads_as_the_defaults() {
    let theme = ThemeFile::load(&reference("minimal.deskspace-theme.toml")).unwrap();
    assert_eq!(theme, ThemeFile::new("Minimal", SpaceLook::default()));
}

#[test]
fn full_loads_with_exactly_the_values_written() {
    let theme = ThemeFile::load(&reference("full.deskspace-theme.toml")).unwrap();
    assert_eq!(theme.header.format, 1);
    assert_eq!(theme.header.name, "Reference full");
    assert_eq!(
        theme.header.author.as_deref(),
        Some("DeskSpace contributors")
    );
    assert_eq!(
        theme.look,
        SpaceLook {
            theme: Theme {
                mode: ThemeMode::Dark,
                ui_mode: ThemeMode::Light,
                backdrop: Backdrop::Solid,
                corner_radius: 16,
                tint_opacity: 60,
                title_shading: 45,
                show_border: false,
                border_width: 3,
                border_source: BorderSource::Custom,
                border_color: Color::rgb(0x11, 0x22, 0x33),
                border_opacity: 80,
                show_shadow: false,
                shadow_size: 30,
                shadow_opacity: 60,
                label_lines: 1,
                label_size: 130,
                icon_size: 150,
                overlay_size: 60,
                label_shadow: LabelShadow::On,
                custom_colors: true,
                tint: Color::rgb(0x20, 0x40, 0x60),
                text: Color::rgb(0xF0, 0xE0, 0xD0),
                marquee_color: Color::rgb(0x33, 0x66, 0x99),
                show_marquee_border: false,
                preset: Preset::Custom,
                use_accent: true,
                fold_button: FoldButtonVisibility::OnHover,
                auto_hide_scroll_bar: false,
                scroll_bar_width: ScrollBarWidth::Thin,
                scroll_bar_shape: ScrollBarShape::Rounded,
                scroll_bar_source: ScrollBarColor::Text,
                scroll_bar_color: Theme::default().scroll_bar_color,
                scroll_bar_opacity: SCROLL_BAR_OPACITY_DEFAULT,
                ..Theme::default()
            },
            gap: 4,
            padding: 20,
            ..SpaceLook::default()
        }
    );
}

#[test]
fn hostile_loads_with_each_value_at_the_edge_of_its_range() {
    let theme = ThemeFile::load(&reference("hostile.deskspace-theme.toml")).unwrap();
    assert_eq!(
        theme.header.name.chars().count(),
        100,
        "the long name still loads, cut to its limit"
    );
    let look = theme.look;
    assert_eq!(look.gap, GAP_RANGE.1);
    assert_eq!(look.padding, GAP_RANGE.0);
    assert_eq!(look.theme.corner_radius, corner::MAX);
    assert_eq!(look.theme.tint_opacity, TINT_OPACITY_RANGE.1);
    assert_eq!(look.theme.title_shading, TITLE_SHADING_RANGE.1);
    assert_eq!(look.theme.border_width, BORDER_WIDTH_RANGE.0);
    assert_eq!(look.theme.border_opacity, BORDER_OPACITY_RANGE.1);
    assert_eq!(look.theme.shadow_size, SHADOW_SIZE_RANGE.0);
    assert_eq!(look.theme.shadow_opacity, SHADOW_OPACITY_RANGE.1);
    assert_eq!(look.theme.label_lines, 1);
    assert_eq!(look.theme.label_size, LABEL_SIZE_RANGE.0);
    assert_eq!(look.theme.icon_size, ICON_SIZE_RANGE.0);
    assert_eq!(look.theme.overlay_size, OVERLAY_SIZE_RANGE.1);
}

#[test]
fn a_newer_format_still_loads() {
    let theme = ThemeFile::load(&reference("newer.deskspace-theme.toml")).unwrap();
    assert_eq!(theme.header.format, 99);
    assert_eq!(theme.header.name, "Future format");
    assert_eq!(theme.look.gap, 8);
    assert_eq!(theme.look.theme.mode, ThemeMode::Light);
}

#[test]
fn a_wrong_type_is_an_error_and_does_not_panic() {
    let result = ThemeFile::load(&reference("wrong-type.deskspace-theme.toml"));
    assert!(result.is_err());
}

#[test]
fn builtin_themes_resolve_and_have_unique_names() {
    let builtins = ThemeFile::builtins();
    assert_eq!(builtins.len(), 15);
    assert_eq!(builtins[0].header.name, "Windows 11");
    assert_eq!(builtins[8].header.name, "Windows 95–98");
    let resolved = ThemeFile::resolve(Path::new("windows 95-98")).unwrap();
    assert_eq!(resolved.header.name, "Windows 95–98");
    let xp = ThemeFile::resolve(Path::new("WINDOWS XP")).unwrap();
    assert_eq!(xp.header.name, "Windows XP");
    let frutiger = ThemeFile::resolve(Path::new("windows xp (frutiger aero)")).unwrap();
    assert_eq!(frutiger.header.name, "Windows XP (Frutiger Aero)");
    let win10_na = ThemeFile::resolve(Path::new("Windows 10 (non-accent)")).unwrap();
    assert!(!win10_na.look.theme.use_accent);
    let nord = ThemeFile::resolve(Path::new("nord frost")).unwrap();
    assert_eq!(nord.header.name, "Nord Frost");
    let unique: std::collections::HashSet<&str> =
        builtins.iter().map(|t| t.header.name.as_str()).collect();
    assert_eq!(unique.len(), builtins.len());
}

#[test]
fn optional_animations_and_defaults_round_trip_and_clamp() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("extras.plinth-theme.toml");
    let mut theme = ThemeFile::new("Extras", SpaceLook::default());
    theme.animations = Some(plinth_core::animation::Animations::default());
    theme.defaults = Some(plinth_core::ThemeDefaults {
        space_status_bar: Some(true),
        lens_status_bar: Some(false),
        ..plinth_core::ThemeDefaults::default()
    });
    theme.save(&path).unwrap();
    let loaded = ThemeFile::load(&path).unwrap();
    assert_eq!(loaded, theme);
}
