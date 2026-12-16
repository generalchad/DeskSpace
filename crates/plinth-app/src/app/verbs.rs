//! `App`'s answer to a scripting verb (ROADMAP D46): each calls the method
//! its menu entry or desktop entry calls, so a verb is never a second way to
//! change the model. A verb that changes settings while the window is closed
//! stages them in a session no window shows, then applies them
//! (`apply_without_window`).

use std::path::Path;

use plinth_config::{Config, ConfigStore, PackKind, ThemeFile};
use plinth_platform::{Ui, Verb, cursor_pos};

use super::App;
use super::persist::write_config_to;
use super::settings_session::{ApplyHost, PostApply};
use crate::settings::{self, Restore, Session};

impl App {
    pub(super) fn on_verb(&mut self, ui: &mut Ui, verb: Verb) {
        tracing::info!(verb = ?verb.to_args(), "verb");
        match verb {
            Verb::Show => self.set_visible(ui, true),
            Verb::Hide => self.set_visible(ui, false),
            Verb::NewSpace => {
                self.create_space(ui, cursor_pos());
            }
            Verb::Settings => self.open_settings(ui),
            Verb::ApplyTheme(file) => self.apply_theme_from(ui, &file),
            Verb::ExportSettings(file) => self.export_settings_to(ui, &file),
            Verb::ImportSettings(file) => self.import_settings_from(ui, &file),
        }
    }

    /// Gives All spaces the look, space fonts, animations, and defaults in
    /// `file` (a file path, built-in theme name, or user theme name/stem in
    /// the themes folder), as selecting a theme on All spaces does. A space
    /// with a look of its own keeps it.
    fn apply_theme_from(&mut self, ui: &mut Ui, file: &Path) {
        let theme = match ThemeFile::resolve_in(file, &self.store.pack_dir(PackKind::Theme)) {
            Ok(theme) => theme,
            Err(error) => {
                return ui.alert("Plinth could not load the theme", &error.to_string());
            }
        };
        if self.settings_ui.is_open() {
            self.stage_theme_file(ui, &theme);
        } else if self.apply_without_window(ui, |app, ui| app.stage_theme_file(ui, &theme)) {
            tracing::info!(theme = %file.display(), "applied a theme");
        }
    }

    /// Previews `theme` on All spaces in the settings session, so Cancel puts
    /// the previous look back.
    pub(super) fn stage_theme_file(&mut self, ui: &mut Ui, theme: &ThemeFile) {
        if let Some(session) = self.settings_ui.session_mut() {
            settings::apply_theme_file(&mut self.config, session, theme);
        }
        self.sync_typography(ui);
        self.restyle_all(ui);
        self.relayout_all(ui);
        self.refresh_settings(ui);
    }

    /// Changes the settings as edits in the window and Apply would, for a
    /// verb while the window is closed: `stage` edits a session no window
    /// shows, then Apply keeps them or, when it refuses, Cancel puts back
    /// what was saved and the reason is shown. False when Apply refused.
    pub(super) fn apply_without_window(
        &mut self,
        ui: &mut Ui,
        stage: impl FnOnce(&mut Self, &mut Ui),
    ) -> bool {
        self.apply_without_window_with(
            ui,
            stage,
            Self::back_up_store,
            write_config_to,
            Self::run_post_apply,
            Self::cancel_settings,
        )
    }

    pub(super) fn apply_without_window_with<H: ApplyHost>(
        &mut self,
        host: &mut H,
        stage: impl FnOnce(&mut Self, &mut H),
        backup: impl FnOnce(&ConfigStore, Restore) -> Result<(), String>,
        write: impl FnOnce(&ConfigStore, &Config) -> Result<(), String>,
        on_applied: impl FnOnce(&mut Self, &mut H, PostApply),
        on_cancel: impl FnOnce(&mut Self, &mut H),
    ) -> bool {
        debug_assert!(!self.settings_ui.is_open(), "the window has a session");
        self.settings_ui
            .set_windowless(Some(Session::new(&self.config)));
        stage(self, host);
        if let Some(post) = self.apply_settings_with(host, backup, write) {
            self.settings_ui.set_windowless(None);
            on_applied(self, host, post);
            return true;
        }
        // A failed backup or save has already alerted; what the window would
        // show beside each hotkey's field is said here.
        let hotkey_errors: Vec<String> = self
            .settings_ui
            .session_mut()
            .map(|session| session.hotkey_errors.iter().flatten().cloned().collect())
            .unwrap_or_default();
        on_cancel(self, host);
        if !hotkey_errors.is_empty() {
            host.alert(
                "Plinth could not apply the settings",
                &format!("{}\n\nNothing was applied.", hotkey_errors.join("\n")),
            );
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use plinth_config::{Config, ConfigStore, SettingsBackup};
    use plinth_core::Backdrop;
    use plinth_platform::parse_hotkey;

    use super::*;
    use crate::app::settings_session::FakeApplyHost;
    use crate::settings::{HOTKEY_BINDINGS, stage_script_import};

    fn scratch(test: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("plinth-verbs-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn backup_pack() -> SettingsBackup {
        let mut imported = Config::new();
        imported.theme.backdrop = Backdrop::Solid;
        imported.window.toggle_hotkey = "Ctrl+F11".to_owned();
        imported.window.start_with_windows = true;
        imported.window.take_over_desktop = false;
        SettingsBackup::new("Imported", &imported)
    }

    fn app_with_saved_config(root: &Path) -> (App, FakeApplyHost) {
        let store = ConfigStore::with_path(root.join("plinth.toml"));
        let mut config = Config::new();
        config.window.toggle_hotkey = "Ctrl+F1".to_owned();
        config.window.start_with_windows = false;
        config.window.take_over_desktop = true;
        write_config_to(&store, &config).unwrap();

        let mut app = App::new(config, store, false);
        let mut host = FakeApplyHost::default();
        app.hotkeys
            .register_all(&mut host.registrar, &app.config.window);
        (app, host)
    }

    fn revert_windowless(app: &mut App, _host: &mut FakeApplyHost) {
        if let Some(session) = app.settings_ui.session_mut() {
            let reverted = session.clone();
            reverted.revert(&mut app.config);
        }
        app.settings_ui.set_windowless(None);
    }

    #[test]
    fn windowless_import_reverts_when_backup_or_write_fails_and_commits_on_success() {
        let root = scratch("import");
        let (mut app, mut host) = app_with_saved_config(&root);
        let original = app.config.clone();
        let pack = backup_pack();

        // 1. Failed backup stops before writing and reverts staged changes.
        let mut applied_calls = 0usize;
        let mut write_calls = 0usize;
        let ok = app.apply_without_window_with(
            &mut host,
            |app, _| {
                let session = app.settings_ui.session_mut().unwrap();
                stage_script_import(&mut app.config, session, &pack);
            },
            |_, _| Err("backup refused".to_owned()),
            |_, _| {
                write_calls += 1;
                Ok(())
            },
            |_, _, _| applied_calls += 1,
            revert_windowless,
        );
        assert!(!ok);
        assert_eq!(applied_calls, 0);
        assert_eq!(write_calls, 0);
        assert!(!app.settings_ui.is_open());
        assert_eq!(app.config, original);
        assert_eq!(host.registrar.keys(0), parse_hotkey("Ctrl+F1"));
        assert_eq!(host.alerts.len(), 1);
        assert_eq!(
            host.alerts[0].0,
            "Plinth could not keep a copy of its settings"
        );

        // 2. Failed write rolls back hotkeys, reverts staged changes, and alerts.
        let ok = app.apply_without_window_with(
            &mut host,
            |app, _| {
                let session = app.settings_ui.session_mut().unwrap();
                stage_script_import(&mut app.config, session, &pack);
            },
            App::back_up_store,
            |_, _| Err("disk full".to_owned()),
            |_, _, _| applied_calls += 1,
            revert_windowless,
        );
        assert!(!ok);
        assert_eq!(applied_calls, 0);
        assert!(!app.settings_ui.is_open());
        assert_eq!(app.config, original);
        assert_eq!(host.registrar.keys(0), parse_hotkey("Ctrl+F1"));
        assert_eq!(host.alerts.len(), 2);
        assert_eq!(host.alerts[1].0, "Plinth could not save");

        // 3. Successful import writes backup, saves config, registers hotkeys, and keeps system flags.
        let mut seen_post = None;
        let ok = app.apply_without_window_with(
            &mut host,
            |app, _| {
                let session = app.settings_ui.session_mut().unwrap();
                stage_script_import(&mut app.config, session, &pack);
            },
            App::back_up_store,
            write_config_to,
            |_, _, post| {
                applied_calls += 1;
                seen_post = Some(post);
            },
            revert_windowless,
        );
        assert!(ok);
        assert_eq!(applied_calls, 1);
        assert_eq!(seen_post, Some(PostApply::default()));
        assert!(!app.settings_ui.is_open());
        assert_eq!(app.config.theme.backdrop, Backdrop::Solid);
        assert!(!app.config.window.start_with_windows);
        assert!(app.config.window.take_over_desktop);
        assert_eq!(host.registrar.keys(0), parse_hotkey("Ctrl+F11"));
        assert_eq!(HOTKEY_BINDINGS[0].text(&app.config.window), "Ctrl+F11");

        let reloaded = app.store.load().unwrap();
        assert_eq!(reloaded.theme.backdrop, Backdrop::Solid);
        assert_eq!(HOTKEY_BINDINGS[0].text(&reloaded.window), "Ctrl+F11");

        let _ = std::fs::remove_dir_all(&root);
    }
}
