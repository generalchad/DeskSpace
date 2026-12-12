//! `App`'s answer to a scripting verb (ROADMAP D46): each calls the method
//! its menu entry or desktop entry calls, so a verb is never a second way to
//! change the model.

use deskspace_platform::{Ui, Verb, cursor_pos};

use super::App;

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
            Verb::ExportSettings(file) => self.export_settings_to(ui, &file),
            Verb::ImportSettings(file) => self.import_settings_from(ui, &file),
        }
    }
}
