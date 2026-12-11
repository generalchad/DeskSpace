//! The reference settings backups must keep loading.
//!
//! A shared pack file must keep loading forever: once a format is shared, a
//! renamed field breaks other people's files. Never edit or delete a
//! reference file; add a new one when the format changes.

use std::path::PathBuf;

use deskspace_config::{Config, NEW_SPACE_SIZE_RANGE, NewSpaceIcon, SettingsBackup};
use deskspace_core::layout::{
    CELL_SIZE_RANGE, COLUMNS_RANGE, GAP_RANGE, SNAP_RANGE, TITLE_HEIGHT_RANGE,
};
use deskspace_core::theme::{ICON_SIZE_RANGE, TINT_OPACITY_RANGE, corner};
use deskspace_core::typography::{FONT_SIZE_RANGE, Role};
use deskspace_core::{Backdrop, ThemeMode};

fn reference(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/packs/settings")
        .join(name)
}

#[test]
fn minimal_loads_as_the_defaults() {
    let backup = SettingsBackup::load(&reference("minimal.deskspace-settings.toml")).unwrap();
    assert_eq!(backup, SettingsBackup::new("Minimal", &Config::new()));
}

#[test]
fn hostile_loads_with_each_value_at_the_edge_of_its_range() {
    let backup = SettingsBackup::load(&reference("hostile.deskspace-settings.toml")).unwrap();
    assert_eq!(
        backup.header.name.chars().count(),
        100,
        "the long name still loads, cut to its limit"
    );
    assert_eq!(backup.theme.backdrop, Backdrop::default());
    assert_eq!(backup.theme.corner_radius, corner::MAX);
    assert_eq!(backup.theme.tint_opacity, TINT_OPACITY_RANGE.1);
    assert_eq!(backup.theme.icon_size, ICON_SIZE_RANGE.0);

    let layout = backup.layout;
    assert_eq!(layout.cell_width, CELL_SIZE_RANGE.1);
    assert_eq!(layout.cell_height, CELL_SIZE_RANGE.0);
    assert_eq!(layout.title_height, TITLE_HEIGHT_RANGE.0);
    assert_eq!(layout.columns, COLUMNS_RANGE.1);
    assert_eq!(layout.gap, GAP_RANGE.1);
    assert_eq!(layout.padding, GAP_RANGE.0);
    assert_eq!(layout.snap, SNAP_RANGE.1);

    let label = backup.typography.font(Role::ItemLabel);
    assert_eq!(label.size, FONT_SIZE_RANGE.1);
    assert_eq!(label.weight, 400, "the nearest weight a preset names");

    assert_eq!(backup.window.new_space_width, NEW_SPACE_SIZE_RANGE.0);
    assert_eq!(backup.window.new_space_height, NEW_SPACE_SIZE_RANGE.1);
    assert_eq!(backup.window.new_space_icon, NewSpaceIcon::default());
    assert_eq!(backup.window.last_update_check, None);
    assert_eq!(backup.window.skipped_version, None);
}

#[test]
fn a_space_in_a_backup_is_never_restored() {
    let backup = SettingsBackup::load(&reference("hostile.deskspace-settings.toml")).unwrap();
    let mut config = Config::new();
    backup.apply_to(&mut config);
    assert!(config.desktop.spaces().is_empty());
}

#[test]
fn a_newer_format_still_loads() {
    let backup = SettingsBackup::load(&reference("newer.deskspace-settings.toml")).unwrap();
    assert_eq!(backup.header.format, 99);
    assert_eq!(backup.header.name, "Future format");
    assert_eq!(backup.theme.mode, ThemeMode::Light);
    assert_eq!(backup.layout.gap, 8);
    assert_eq!(backup.window.toggle_hotkey, "Ctrl+Alt+F");
}

#[test]
fn a_wrong_type_is_an_error_and_does_not_panic() {
    let result = SettingsBackup::load(&reference("wrong-type.deskspace-settings.toml"));
    assert!(result.is_err());
}
