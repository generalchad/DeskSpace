//! `App`'s type scale: which `Typography` is in force, and handing it to the
//! platform. The saved one comes from the settings window's Fonts page; the
//! Debug window's typography box can override it for the session.

use plinth_core::SpaceId;
use plinth_core::typography::{Role, Typography};
use plinth_platform::Ui;

use super::App;

/// The type scale last handed to the platform, and the installed families.
#[derive(Debug, Default)]
pub(super) struct Fonts {
    /// Each hand-off rebuilds every DirectWrite format and repaints every
    /// space, so an unchanged scale is not sent again.
    shown: Option<Typography>,
    /// Every installed family, sorted, read once when a font choice is first
    /// shown: listing them asks DirectWrite for every family's name.
    installed: Option<Vec<String>>,
}

impl Fonts {
    pub(super) fn installed(&self) -> &[String] {
        self.installed.as_deref().unwrap_or_default()
    }
}

impl App {
    /// Reads the installed families the first time a font choice needs them.
    pub(super) fn load_installed_fonts(&mut self, ui: &Ui) {
        self.fonts
            .installed
            .get_or_insert_with(|| ui.font_families());
    }

    /// Every installed family, sorted; empty until `load_installed_fonts`.
    pub(super) fn installed_fonts(&self) -> &[String] {
        self.fonts.installed()
    }

    /// The type scale in force: the Debug window's session override when it
    /// has one, else the saved one.
    pub(super) fn typography(&self) -> &Typography {
        in_force(
            &self.config.typography,
            self.debug
                .as_ref()
                .and_then(|tools| tools.typography.as_ref()),
        )
    }

    /// The type scale in force for `id`: the space's own typography when set,
    /// else the global type scale in force.
    pub(super) fn typography_for(&self, id: SpaceId) -> &Typography {
        self.config
            .desktop
            .space(id)
            .and_then(|space| space.look())
            .and_then(|look| look.typography.as_ref())
            .unwrap_or_else(|| self.typography())
    }

    /// The 96-DPI font size of `Role::ItemLabel` in force for `id`.
    pub(super) fn item_label_font_size_for(&self, id: SpaceId) -> f32 {
        self.typography_for(id).font(Role::ItemLabel).size
    }

    /// The 96-DPI font size of `Role::ItemLabel` in force.
    pub(super) fn item_label_font_size(&self) -> f32 {
        self.typography().font(Role::ItemLabel).size
    }

    /// Hands the type scale in force to the platform when it changed since
    /// the last hand-off, and reflows spaces when item labels changed.
    pub(super) fn sync_typography(&mut self, ui: &mut Ui) {
        if self.fonts.shown.as_ref() == Some(self.typography()) {
            return;
        }
        let previous = self.fonts.shown.clone();
        let typography = self.typography().clone();
        ui.set_typography(&typography);
        self.fonts.shown = Some(typography.clone());
        if let Some(previous) = previous
            && previous.font(Role::ItemLabel) != typography.font(Role::ItemLabel)
        {
            self.relayout_all(ui);
        }
    }
}

fn in_force<'a>(saved: &'a Typography, session: Option<&'a Typography>) -> &'a Typography {
    session.unwrap_or(saved)
}

#[cfg(test)]
mod tests {
    use plinth_core::typography::{Font, Role};

    use super::*;

    #[test]
    fn a_session_override_wins_over_the_saved_scale() {
        let mut saved = Typography::new();
        saved.set(Role::Body, Font::new("Georgia", 13.0, 400));
        let mut session = Typography::new();
        session.set(Role::Body, Font::new("Consolas", 12.0, 400));
        assert_eq!(in_force(&saved, None), &saved);
        assert_eq!(in_force(&saved, Some(&session)), &session);
    }

    #[test]
    fn per_space_typography_wins_for_customized_spaces() {
        let store = plinth_config::ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(plinth_config::Config::new(), store, false);
        let id = crate::fixtures::create_space(
            &mut app.config.desktop,
            "Retro",
            plinth_core::Rect::new(0, 0, 300, 300),
        );
        assert_eq!(app.typography_for(id), app.typography());

        let mut custom_typo = Typography::new();
        custom_typo.set(Role::ItemLabel, Font::new("Tahoma", 11.0, 400));
        crate::fixtures::apply(
            &mut app.config.desktop,
            plinth_core::Command::SetSpaceLook {
                id,
                custom: true,
                look: Some(plinth_core::SpaceLook {
                    typography: Some(custom_typo.clone()),
                    ..plinth_core::SpaceLook::default()
                }),
            },
        );
        assert_eq!(app.typography_for(id), &custom_typo);
        assert_eq!(app.item_label_font_size_for(id), 11.0);
    }
}
