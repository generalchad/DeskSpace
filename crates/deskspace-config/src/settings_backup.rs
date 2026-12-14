//! Settings backups (ROADMAP F-99, D50): DeskSpace's own settings in one
//! TOML file, without the spaces, so they can be exported, imported on
//! another machine, and shared.
//!
//! The format is the pack header (`format = 1`, a `name`, an optional
//! `author`) and the configuration's own tables: `[theme]`, `[layout]` (the
//! configuration's `desktop.layout`), `[typography]`, `[[recent_colors]]`,
//! and `[window]`. A backup leaves out the state one machine keeps for
//! itself, the last update check and the skipped version. Missing fields
//! default, unknown keys are ignored, an unknown word in a choice reads as
//! its default, and every value clamps on load as the configuration's does.
//! A wrong type fails the load. A newer `format` still loads, with a warning.

use std::path::Path;

use deskspace_core::typography::Typography;
use deskspace_core::{Color, GridSpec, Theme};
use serde::{Deserialize, Serialize};

use crate::error::ConfigError;
use crate::pack::{self, PackHeader, PackKind};
use crate::schema::{Config, WindowSettings};

/// The settings-backup format this build writes.
pub const FORMAT: u32 = 1;

/// The settings of a configuration that a backup carries. Restoring one
/// changes these and nothing else: every space, lens, and stored item stays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsBackup {
    #[serde(flatten)]
    pub header: PackHeader,
    pub theme: Theme,
    pub layout: GridSpec,
    pub typography: Typography,
    pub recent_colors: Vec<Color>,
    /// The preferences, with `last_update_check` and `skipped_version`
    /// always empty.
    pub window: WindowSettings,
}

impl Default for SettingsBackup {
    fn default() -> Self {
        Self::new("", &Config::default())
    }
}

impl SettingsBackup {
    /// A backup named `name` of `config`'s settings, in this build's format.
    pub fn new(name: impl Into<String>, config: &Config) -> Self {
        Self {
            header: PackHeader {
                format: FORMAT,
                name: name.into(),
                author: None,
            },
            theme: config.theme.clone(),
            layout: config.desktop.layout,
            typography: config.typography.clone(),
            recent_colors: config.recent_colors.clone(),
            window: WindowSettings {
                last_update_check: None,
                skipped_version: None,
                ..config.window.clone()
            },
        }
    }

    /// Puts these settings into `config`. Its spaces, and the state its
    /// machine keeps for itself, stay as they were.
    pub fn apply_to(&self, config: &mut Config) {
        config.theme = self.theme.clone();
        config.desktop.layout = self.layout;
        config.typography = self.typography.clone();
        config.recent_colors = self.recent_colors.clone();
        config.window = WindowSettings {
            last_update_check: config.window.last_update_check,
            skipped_version: config.window.skipped_version.take(),
            ..self.window.clone()
        };
    }

    /// Reads and clamps the backup at `path`. A file over the settings kind's
    /// limit is refused before it is parsed, and a long `name` or `author`
    /// is cut rather than rejected.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let backup: Self = pack::parse(path, PackKind::Settings)?;
        backup.header.warn_if_newer(path, FORMAT);
        Ok(backup.clamped())
    }

    /// Writes the backup at `path`, creating its folder.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        pack::save(self, path, PackKind::Settings)
    }

    /// The backup as a configuration would load it: put into a new one and
    /// passed through `Config::migrate`, so a backup clamps exactly as the
    /// configuration does, and taken back out.
    fn clamped(self) -> Self {
        let mut config = Config::new();
        self.apply_to(&mut config);
        config.migrate();
        Self {
            header: self.header.clamped(),
            ..Self::new("", &config)
        }
    }
}

#[cfg(test)]
mod tests {
    use deskspace_core::layout::{CELL_SIZE_RANGE, GAP_RANGE};
    use deskspace_core::theme::{RECENT_COLORS_LIMIT, TINT_OPACITY_RANGE};
    use deskspace_core::typography::{FONT_SIZE_RANGE, Font, Role};
    use deskspace_core::{Backdrop, Command, Point, Rect, Size, SpaceIcon, SpaceView};

    use super::*;
    use crate::schema::{NEW_SPACE_SIZE_RANGE, NewSpaceIcon};

    fn backup_path(dir: &tempfile::TempDir) -> std::path::PathBuf {
        dir.path().join("home.deskspace-settings.toml")
    }

    fn write(path: &Path, text: &str) {
        std::fs::write(path, text).unwrap();
    }

    /// A configuration with every part a backup carries off its default, a
    /// space, and the state a machine keeps for itself.
    fn changed_config() -> Config {
        let mut config = Config::new();
        config.theme.backdrop = Backdrop::Solid;
        config.theme.tint_opacity = 40;
        config.desktop.layout.gap = 4;
        config.desktop.layout.fit_to_grid = false;
        config
            .typography
            .set(Role::ItemLabel, Font::new("Consolas", 11.0, 400));
        config.recent_colors = vec![Color::rgb(1, 2, 3)];
        config.window.toggle_hotkey = "Ctrl+Alt+F".to_owned();
        config.window.new_space_icon = NewSpaceIcon::None;
        config.window.take_over_desktop = false;
        config.window.last_update_check = Some(42);
        config.window.skipped_version = Some("0.3.0".to_owned());
        let create = Command::CreateSpace {
            title: "Work".to_owned(),
            at: Point::new(10, 20),
            size: Size::new(300, 200),
            locked: false,
            icon: SpaceIcon::None,
            view: SpaceView::default(),
        };
        assert!(
            config
                .desktop
                .apply(create, Rect::new(0, 0, 1920, 1040))
                .is_applied()
        );
        config
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = backup_path(&dir);
        let mut backup = SettingsBackup::new("Home", &changed_config());
        backup.header.author = Some("me".to_owned());
        backup.save(&path).unwrap();
        assert_eq!(SettingsBackup::load(&path).unwrap(), backup);
    }

    #[test]
    fn the_header_is_written_at_the_top_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = backup_path(&dir);
        SettingsBackup::new("Home", &Config::new())
            .save(&path)
            .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with("format = 1\nname = \"Home\"\n"),
            "the pack header comes first:\n{text}"
        );
    }

    #[test]
    fn a_backup_restores_the_settings_it_carries() {
        let source = changed_config();
        let mut target = Config::new();
        SettingsBackup::new("Home", &source).apply_to(&mut target);
        assert_eq!(target.theme, source.theme);
        assert_eq!(target.desktop.layout, source.desktop.layout);
        assert_eq!(target.typography, source.typography);
        assert_eq!(target.recent_colors, source.recent_colors);
        assert_eq!(target.window.toggle_hotkey, "Ctrl+Alt+F");
        assert_eq!(target.window.new_space_icon, NewSpaceIcon::None);
        assert!(!target.window.take_over_desktop);
    }

    #[test]
    fn the_machine_s_own_state_is_neither_written_nor_restored() {
        let dir = tempfile::tempdir().unwrap();
        let path = backup_path(&dir);
        let backup = SettingsBackup::new("Home", &changed_config());
        assert_eq!(backup.window.last_update_check, None);
        assert_eq!(backup.window.skipped_version, None);
        backup.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("last_update_check"), "{text}");
        assert!(!text.contains("skipped_version"), "{text}");

        let mut target = Config::new();
        target.window.last_update_check = Some(7);
        target.window.skipped_version = Some("0.4.0".to_owned());
        SettingsBackup::load(&path).unwrap().apply_to(&mut target);
        assert_eq!(target.window.last_update_check, Some(7));
        assert_eq!(target.window.skipped_version.as_deref(), Some("0.4.0"));
    }

    #[test]
    fn a_hand_written_machine_state_is_dropped_on_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = backup_path(&dir);
        write(
            &path,
            "[window]\nlast_update_check = 5\nskipped_version = \"9.9.9\"\n",
        );
        let backup = SettingsBackup::load(&path).unwrap();
        assert_eq!(backup.window.last_update_check, None);
        assert_eq!(backup.window.skipped_version, None);
    }

    #[test]
    fn restoring_a_backup_keeps_every_space() {
        let source = Config::new();
        let mut target = changed_config();
        let desktop = target.desktop.clone();
        SettingsBackup::new("Defaults", &source).apply_to(&mut target);
        assert_eq!(target.desktop.spaces(), desktop.spaces());
        assert_eq!(target.desktop.layout, source.desktop.layout);
    }

    #[test]
    fn missing_fields_default_and_unknown_keys_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = backup_path(&dir);
        write(
            &path,
            "name = \"Bare\"\nextra = 3\n[window]\nextra = true\n[desktop]\nspaces = []\n",
        );
        let backup = SettingsBackup::load(&path).unwrap();
        assert_eq!(backup, SettingsBackup::new("Bare", &Config::new()));
    }

    #[test]
    fn an_unknown_word_reads_as_its_choice_s_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = backup_path(&dir);
        write(
            &path,
            "[theme]\nbackdrop = \"hologram\"\n[window]\nnew_space_icon = \"sparkles\"\n",
        );
        let backup = SettingsBackup::load(&path).unwrap();
        assert_eq!(backup.theme.backdrop, Backdrop::default());
        assert_eq!(backup.window.new_space_icon, NewSpaceIcon::default());
    }

    #[test]
    fn out_of_range_values_clamp_as_the_configuration_s_do() {
        let dir = tempfile::tempdir().unwrap();
        let path = backup_path(&dir);
        let mut text = String::from(
            "[theme]\ntint_opacity = 250\n\
             [layout]\ngap = 100000\ncell_width = 2147483647\n\
             [typography.item_label]\nsize = 999.0\n\
             [window]\nnew_space_width = 5\n",
        );
        for shade in 0..RECENT_COLORS_LIMIT + 2 {
            text.push_str(&format!(
                "[[recent_colors]]\nr = {shade}\ng = 0\nb = 0\na = 255\n"
            ));
        }
        write(&path, &text);
        let backup = SettingsBackup::load(&path).unwrap();
        assert_eq!(backup.theme.tint_opacity, TINT_OPACITY_RANGE.1);
        assert_eq!(backup.layout.gap, GAP_RANGE.1);
        assert_eq!(backup.layout.cell_width, CELL_SIZE_RANGE.1);
        assert_eq!(
            backup.typography.font(Role::ItemLabel).size,
            FONT_SIZE_RANGE.1
        );
        assert_eq!(backup.window.new_space_width, NEW_SPACE_SIZE_RANGE.0);
        assert_eq!(backup.recent_colors.len(), RECENT_COLORS_LIMIT);
    }

    #[test]
    fn a_wrong_type_fails_the_load_and_names_the_kind() {
        let dir = tempfile::tempdir().unwrap();
        let path = backup_path(&dir);
        write(&path, "[window]\nstart_hidden = \"yes\"\n");
        let message = SettingsBackup::load(&path).unwrap_err().to_string();
        assert!(
            message.starts_with("settings backup file ") && message.contains("is not usable"),
            "{message}"
        );
    }

    #[test]
    fn a_newer_format_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let path = backup_path(&dir);
        write(
            &path,
            "format = 99\nname = \"Future\"\n[window]\ntoggle_hotkey = \"Ctrl+Alt+F\"\n",
        );
        let backup = SettingsBackup::load(&path).unwrap();
        assert_eq!(backup.header.format, 99);
        assert_eq!(backup.window.toggle_hotkey, "Ctrl+Alt+F");
    }

    #[test]
    fn an_oversized_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = backup_path(&dir);
        let limit = PackKind::Settings.max_bytes();
        let padding = " ".repeat(limit as usize);
        write(&path, &format!("name = \"Huge\"\n{padding}"));
        match SettingsBackup::load(&path).unwrap_err() {
            ConfigError::TooLarge { limit: refused, .. } => assert_eq!(refused, limit),
            other => panic!("expected TooLarge, got {other:?}"),
        }
    }

    #[test]
    fn a_backup_of_the_defaults_is_the_default_backup() {
        assert_eq!(
            SettingsBackup::new("", &Config::default()),
            SettingsBackup::default()
        );
        assert_eq!(SettingsBackup::default().header.format, FORMAT);
    }

    #[test]
    fn save_creates_missing_folders_and_lists_under_its_kind() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join(PackKind::Settings.folder());
        let path = PackKind::Settings.with_extension(&folder.join("Home"));
        SettingsBackup::new("Home", &Config::new())
            .save(&path)
            .unwrap();
        let listed = pack::list(&folder, PackKind::Settings);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].header.name, "Home");
        assert!(pack::list(&folder, PackKind::Theme).is_empty());
    }
}
