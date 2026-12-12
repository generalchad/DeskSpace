//! `App`'s settings backups (ROADMAP F-99, D50): the General page's Export
//! settings…, Import settings…, and Reset to defaults, the
//! `export-settings` and `import-settings` verbs, and what Apply does first
//! when a backup was staged.

use std::path::Path;

use deskspace_config::{ConfigError, PackKind, SettingsBackup};
use deskspace_platform::Ui;

use crate::settings::{self, Restore, Session};

use super::App;

/// The settings window's file filter for a settings backup.
const SETTINGS_FILTER: &[(&str, &str)] = &[("DeskSpace settings", "*.deskspace-settings.toml")];

impl App {
    /// Writes the settings the window shows to a file the user picks, named
    /// after the file.
    pub(super) fn export_settings(&mut self, ui: &mut Ui) {
        let Some(chosen) = ui.pick_save_path(
            "Export settings",
            "settings.deskspace-settings.toml",
            SETTINGS_FILTER,
        ) else {
            return;
        };
        let path = PackKind::Settings.with_extension(&chosen);
        if path != chosen
            && path.exists()
            && !ui.confirm(
                "Replace settings file",
                &format!("{} already exists.\n\nReplace it?", path.display()),
            )
        {
            return;
        }
        // The dialogs pump messages, so look for the window again afterwards.
        if self.settings_ui.is_open() {
            self.write_settings(ui, &path);
        }
    }

    /// The `export-settings` verb: writes the settings to `file`, replacing
    /// it, with the settings extension added when it is missing. A script
    /// cannot answer "Replace it?", so it is not asked.
    pub(super) fn export_settings_to(&mut self, ui: &mut Ui, file: &Path) {
        self.write_settings(ui, &PackKind::Settings.with_extension(file));
    }

    /// Writes a backup to `path`, named after it: what the window shows
    /// while it is open, hotkeys as typed, else the settings in force.
    fn write_settings(&mut self, ui: &mut Ui, path: &Path) {
        let name = PackKind::Settings.name_from_path(path);
        let backup = match self.settings_ui.session_mut() {
            Some(session) => settings::backup_to_export(&self.config, session, &name),
            None => SettingsBackup::new(name, &self.config),
        };
        match backup.save(path) {
            Ok(()) => tracing::info!(path = %path.display(), "exported the settings"),
            Err(error) => ui.alert(
                "DeskSpace could not export the settings",
                &error.to_string(),
            ),
        }
    }

    /// Opens a settings file and stages it, so the spaces preview it.
    pub(super) fn import_settings(&mut self, ui: &mut Ui) {
        let Some(path) = ui
            .pick_files("Import settings", SETTINGS_FILTER)
            .into_iter()
            .next()
        else {
            return;
        };
        if let Some(backup) = Self::load_settings(ui, &path) {
            self.stage_settings(ui, &backup, Restore::Import);
        }
    }

    /// The `import-settings` verb: applies `file` at once, as Apply after an
    /// import would, but keeping Start with Windows and Take over the
    /// desktop as they are (ROADMAP D50). While the window is open, the
    /// import is staged there instead, as its Import button does, and Apply
    /// or Cancel decide.
    pub(super) fn import_settings_from(&mut self, ui: &mut Ui, file: &Path) {
        let Some(backup) = Self::load_settings(ui, file) else {
            return;
        };
        if self.settings_ui.is_open() {
            self.stage_settings(ui, &backup, Restore::Import);
            return;
        }
        let applied = self.apply_without_window(ui, |app, ui| {
            if let Some(session) = app.settings_ui.session_mut() {
                settings::stage_script_import(&mut app.config, session, &backup);
            }
            app.preview_staged(ui);
        });
        if applied {
            tracing::info!(path = %file.display(), "imported the settings");
        }
    }

    /// Changes the settings as edits in the window and Apply would, for a
    /// verb while the window is closed: `stage` edits a session no window
    /// shows, then Apply keeps them or, when it refuses, Cancel puts back
    /// what was saved and the reason is shown. False when Apply refused.
    fn apply_without_window(
        &mut self,
        ui: &mut Ui,
        stage: impl FnOnce(&mut Self, &mut Ui),
    ) -> bool {
        debug_assert!(!self.settings_ui.is_open(), "the window has a session");
        self.settings_ui
            .set_windowless(Some(Session::new(&self.config)));
        stage(self, ui);
        if self.apply_settings(ui) {
            self.settings_ui.set_windowless(None);
            return true;
        }
        // A failed copy of the configuration has said so already; a hotkey
        // the window would show beside its field is said here.
        let hotkey_error = self
            .settings_ui
            .session_mut()
            .and_then(|session| session.hotkey_errors.iter().flatten().next().cloned());
        self.cancel_settings(ui);
        if let Some(error) = hotkey_error {
            ui.alert(
                "DeskSpace could not apply the settings",
                &format!("{error}\n\nNothing was applied."),
            );
        }
        false
    }

    /// Reads the backup at `path`, saying why when it cannot.
    fn load_settings(ui: &mut Ui, path: &Path) -> Option<SettingsBackup> {
        SettingsBackup::load(path)
            .inspect_err(|error| {
                ui.alert(
                    "DeskSpace could not import the settings",
                    &error.to_string(),
                );
            })
            .ok()
    }

    /// Stages every setting's default, once the user confirms.
    pub(super) fn reset_settings(&mut self, ui: &mut Ui) {
        if ui.confirm(
            "Reset to defaults",
            "Put every DeskSpace setting back to its default?\n\nYour spaces and \
             their items stay as they are, and Cancel still undoes the reset.",
        ) {
            self.stage_settings(ui, &SettingsBackup::default(), Restore::Reset);
        }
    }

    /// Stages `backup` as the window's edits and previews it on every space.
    fn stage_settings(&mut self, ui: &mut Ui, backup: &SettingsBackup, from: Restore) {
        let Some(session) = self.settings_ui.session_mut() else {
            return;
        };
        settings::stage_backup(&mut self.config, session, backup, from);
        self.preview_staged(ui);
    }

    /// Shows staged settings on every space and in the window.
    fn preview_staged(&mut self, ui: &mut Ui) {
        ui.set_ui_dark(self.ui_dark());
        self.sync_typography(ui);
        self.restyle_all(ui);
        self.relayout_all(ui);
        self.refresh_settings(ui);
    }

    /// What Apply does first when an import or reset is staged: asks before
    /// it changes what reaches outside DeskSpace, keeping those settings as
    /// saved when the user declines, then copies the configuration to a
    /// timestamped `.bak`. False when the copy fails, so Apply saves nothing.
    pub(super) fn prepare_restore(&mut self, ui: &mut Ui) -> bool {
        let Some(session) = self.settings_ui.session_mut() else {
            return true;
        };
        let Some(from) = session.restore else {
            return true;
        };
        let changes = settings::restored_system_changes(&self.config, session);
        if !changes.is_empty() {
            let list: String = changes
                .iter()
                .map(|(label, on)| {
                    format!("\n\u{2022} {label}: {}", if *on { "on" } else { "off" })
                })
                .collect();
            let what = match from {
                Restore::Import => "This import",
                Restore::Reset => "This reset",
            };
            let question = format!(
                "{what} also changes what DeskSpace does outside its own windows:\n{list}\n\n\
                 Change these too? No keeps them as they are and applies the rest."
            );
            if !ui.confirm("Apply settings", &question)
                && let Some(session) = self.settings_ui.session_mut()
            {
                settings::keep_system_settings(&mut self.config, session);
            }
        }
        match self.back_up_config(from) {
            Ok(()) => true,
            Err(error) => {
                ui.alert(
                    "DeskSpace could not keep a copy of its settings",
                    &format!("{error}\n\nNothing was applied."),
                );
                false
            }
        }
    }

    /// Copies the configuration as last saved to
    /// `<file>.<reason>-<unix millis>.bak` beside it. A configuration never
    /// saved has nothing to copy.
    fn back_up_config(&self, from: Restore) -> Result<(), ConfigError> {
        if !self.store.exists() {
            return Ok(());
        }
        let path = self.store.backup(from.reason())?;
        tracing::info!(
            backup = %path.display(),
            "kept a copy of the configuration before restoring settings"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use deskspace_config::{Config, ConfigStore};

    use super::*;

    /// A scratch folder of the test's own, emptied first.
    fn scratch(test: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "deskspace-settings-backup-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn backups_in(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".bak"))
            .collect()
    }

    #[test]
    fn a_restore_keeps_a_copy_of_the_saved_configuration() {
        let root = scratch("copy");
        let path = root.join("deskspace.toml");
        std::fs::write(&path, "version = 2\n").unwrap();
        let app = App::new(Config::new(), ConfigStore::with_path(&path), false, false);

        app.back_up_config(Restore::Import).unwrap();
        let copies = backups_in(&root);
        assert_eq!(copies.len(), 1);
        assert!(
            copies[0].starts_with("deskspace.toml.import-"),
            "{copies:?}"
        );
        let copy = std::fs::read_to_string(root.join(&copies[0])).unwrap();
        assert_eq!(copy, "version = 2\n");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_configuration_never_saved_has_nothing_to_copy() {
        let root = scratch("unsaved");
        let store = ConfigStore::with_path(root.join("deskspace.toml"));
        let app = App::new(Config::new(), store, false, false);
        app.back_up_config(Restore::Reset).unwrap();
        assert!(backups_in(&root).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
