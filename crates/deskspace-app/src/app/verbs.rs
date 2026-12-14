//! `App`'s answer to a scripting verb (ROADMAP D46): each calls the method
//! its menu entry or desktop entry calls, so a verb is never a second way to
//! change the model. A verb that changes settings while the window is closed
//! stages them in a session no window shows, then applies them
//! (`apply_without_window`).

use std::path::Path;

use deskspace_config::ThemeFile;
use deskspace_core::SpaceLook;
use deskspace_platform::{Ui, Verb, cursor_pos};

use super::App;
use crate::settings::{self, Session};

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

    /// Gives All spaces the look in the theme file at `file`, as Load theme…
    /// on All spaces does: in the window when it is open, for Apply or
    /// Cancel, else applied and saved at once. A space with a look of its own
    /// keeps it.
    fn apply_theme_from(&mut self, ui: &mut Ui, file: &Path) {
        let look = match ThemeFile::load(file) {
            Ok(theme) => theme.look,
            Err(error) => {
                return ui.alert("DeskSpace could not load the theme", &error.to_string());
            }
        };
        if self.settings_ui.is_open() {
            self.stage_global_theme(ui, &look);
        } else if self.apply_without_window(ui, |app, ui| app.stage_global_theme(ui, &look)) {
            tracing::info!(path = %file.display(), "applied a theme");
        }
    }

    /// Previews `look` on All spaces in the settings session, so Cancel puts
    /// the previous look back.
    pub(super) fn stage_global_theme(&mut self, ui: &mut Ui, look: &SpaceLook) {
        if let Some(session) = self.settings_ui.session_mut() {
            settings::apply_global_theme(&mut self.config, session, look);
        }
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
        debug_assert!(!self.settings_ui.is_open(), "the window has a session");
        self.settings_ui
            .set_windowless(Some(Session::new(&self.config)));
        stage(self, ui);
        if self.apply_settings(ui) {
            self.settings_ui.set_windowless(None);
            return true;
        }
        // A failed copy of the configuration has said so already; what the
        // window would show beside each hotkey's field is said here.
        let hotkey_errors: Vec<String> = self
            .settings_ui
            .session_mut()
            .map(|session| session.hotkey_errors.iter().flatten().cloned().collect())
            .unwrap_or_default();
        self.cancel_settings(ui);
        if !hotkey_errors.is_empty() {
            ui.alert(
                "DeskSpace could not apply the settings",
                &format!("{}\n\nNothing was applied.", hotkey_errors.join("\n")),
            );
        }
        false
    }
}
