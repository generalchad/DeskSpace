//! `App`'s settings backups (ROADMAP F-99, D50): the Backup & reset page's Export
//! settings…, Import settings…, and Reset to defaults, the
//! `export-settings` and `import-settings` verbs (applied through
//! `apply_without_window`), and what Apply does first when a backup was
//! staged.

use std::path::Path;

use plinth_config::{ConfigStore, PackKind, SettingsBackup};
use plinth_platform::Ui;

use crate::settings::{self, Restore};

use super::App;
use super::settings_session::ApplyHost;

/// The settings window's file filters for exporting and importing a settings backup.
const SETTINGS_SAVE_FILTER: &[(&str, &str)] = &[("Plinth settings", "*.plinth-settings.toml")];
const SETTINGS_OPEN_FILTER: &[(&str, &str)] = &[(
    "Plinth settings",
    "*.plinth-settings.toml;*.deskspace-settings.toml",
)];

impl App {
    /// Writes the settings the window shows to a file the user picks, named
    /// after the file.
    pub(super) fn export_settings(&mut self, ui: &mut Ui) {
        let dir = self.pack_dialog_dir(PackKind::Settings);
        let Some(chosen) = ui.pick_save_path(
            "Export settings",
            "settings.plinth-settings.toml",
            SETTINGS_SAVE_FILTER,
            dir.as_deref(),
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
            Err(error) => ui.alert("Plinth could not export the settings", &error.to_string()),
        }
    }

    /// Opens a settings file and stages it, so the spaces preview it.
    pub(super) fn import_settings(&mut self, ui: &mut Ui) {
        let dir = self.pack_dialog_dir(PackKind::Settings);
        let Some(path) = ui.pick_file("Import settings", SETTINGS_OPEN_FILTER, dir.as_deref())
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

    /// Reads the backup at `path`, saying why when it cannot.
    fn load_settings(ui: &mut Ui, path: &Path) -> Option<SettingsBackup> {
        SettingsBackup::load(path)
            .inspect_err(|error| {
                ui.alert("Plinth could not import the settings", &error.to_string());
            })
            .ok()
    }

    /// Stages every setting's default, once the user confirms.
    pub(super) fn reset_settings(&mut self, ui: &mut Ui) {
        if ui.confirm(
            "Reset to defaults",
            "Put every Plinth setting back to its default?\n\nYour spaces and \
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
    /// it changes what reaches outside Plinth, keeping those settings as
    /// saved when the user declines, then copies the configuration to a
    /// timestamped `.bak`. False when the copy fails, so Apply saves nothing.
    pub(super) fn prepare_restore_with(
        &mut self,
        host: &mut impl ApplyHost,
        backup: impl FnOnce(&ConfigStore, Restore) -> Result<(), String>,
    ) -> bool {
        let Some(session) = self.settings_ui.session_mut() else {
            return true;
        };
        let Some(from) = session.restore else {
            return true;
        };
        let changes = settings::restored_system_changes(&self.config, session);
        let from = if !changes.is_empty() {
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
                "{what} also changes what Plinth does outside its own windows:\n{list}\n\n\
                 Change these too? No keeps them as they are and applies the rest."
            );
            if !host.confirm("Apply settings", &question)
                && let Some(session) = self.settings_ui.session_mut()
            {
                settings::keep_system_settings(&mut self.config, session);
            }
            // Confirmation may pump messages on a real UI, so re-check that the
            // session still exists and still has a staged restore.
            let Some(from) = self
                .settings_ui
                .session_mut()
                .and_then(|session| session.restore)
            else {
                return false;
            };
            from
        } else {
            from
        };
        match backup(&self.store, from) {
            Ok(()) => true,
            Err(error) => {
                host.alert(
                    "Plinth could not keep a copy of its settings",
                    &format!("{error}\n\nNothing was applied."),
                );
                false
            }
        }
    }

    /// Copies the configuration as last saved to
    /// `<file>.<reason>-<unix millis>.bak` beside it. A configuration never
    /// saved has nothing to copy.
    pub(super) fn back_up_store(store: &ConfigStore, from: Restore) -> Result<(), String> {
        if !store.exists() {
            return Ok(());
        }
        let path = store.backup(from.reason()).map_err(|e| e.to_string())?;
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

    use plinth_config::ConfigStore;

    use super::*;

    /// A scratch folder of the test's own, emptied first.
    fn scratch(test: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "plinth-settings-backup-{test}-{}",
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
        let path = root.join("plinth.toml");
        std::fs::write(&path, "version = 2\n").unwrap();
        let store = ConfigStore::with_path(&path);

        App::back_up_store(&store, Restore::Import).unwrap();
        let copies = backups_in(&root);
        assert_eq!(copies.len(), 1);
        assert!(copies[0].starts_with("plinth.toml.import-"), "{copies:?}");
        let copy = std::fs::read_to_string(root.join(&copies[0])).unwrap();
        assert_eq!(copy, "version = 2\n");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_configuration_never_saved_has_nothing_to_copy() {
        let root = scratch("unsaved");
        let store = ConfigStore::with_path(root.join("plinth.toml"));
        App::back_up_store(&store, Restore::Reset).unwrap();
        assert!(backups_in(&root).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
