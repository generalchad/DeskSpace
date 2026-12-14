//! Apply and Cancel: committing a settings session, or putting back what it
//! previewed.

use deskspace_config::IconDownloads;
use deskspace_core::SpaceId;
use deskspace_core::geometry::Rect;
use deskspace_platform::Ui;

use crate::settings::{self, SpaceSnapshot};

use super::super::hotkeys::Registrar;
use super::super::{App, SpaceIcons, Timer};

impl App {
    /// Commits pending settings. Returns false (and keeps the window open)
    /// when a hotkey cannot be used.
    pub(in crate::app) fn apply_settings(&mut self, ui: &mut Ui) -> bool {
        if !self.prepare_restore(ui) || !self.apply_hotkeys(ui) {
            return false;
        }
        let start_changed = self.settings_ui.session.as_ref().is_some_and(|session| {
            session.saved_window.start_with_windows != self.config.window.start_with_windows
        });
        if start_changed {
            self.sync_start_with_windows(self.config.window.start_with_windows);
        }
        let takeover_changed = self.settings_ui.session.as_ref().is_some_and(|session| {
            session.saved_window.take_over_desktop != self.config.window.take_over_desktop
        });
        let keep_loose_changed = self.settings_ui.session.as_ref().is_some_and(|session| {
            session.saved_window.keep_loose_icons_visible
                != self.config.window.keep_loose_icons_visible
        });
        if takeover_changed {
            self.apply_takeover(ui);
        } else if keep_loose_changed {
            self.sync_desktop_icons_visibility(ui);
        }
        let update_check_changed = self.settings_ui.session.as_ref().is_some_and(|session| {
            session.saved_window.check_for_updates != self.config.window.check_for_updates
        });
        if update_check_changed {
            self.sync_update_schedule(ui);
        }
        let icon_consent_changed = self.settings_ui.session.as_ref().is_some_and(|session| {
            session.saved_window.icon_downloads != self.config.window.icon_downloads
        });
        if icon_consent_changed {
            // "Ask first" may show the question again, and "Allowed" fetches
            // what the user just agreed to.
            if self.config.window.icon_downloads == IconDownloads::Allowed {
                for spec in SpaceIcons::sets_in_use(self.config.desktop.spaces()) {
                    self.need_icon_set(ui, spec);
                }
            } else {
                self.space_icons.reset_asked();
            }
        }
        self.save(ui);
        if let Some(session) = self.settings_ui.session.as_mut() {
            session.commit(&self.config);
        }
        true
    }

    /// Registers the hotkeys the session proposes, as one set
    /// (`Hotkeys::apply`). False when the set is refused: each reason is
    /// under its field, and the bindings in force stay in force.
    fn apply_hotkeys(&mut self, registrar: &mut impl Registrar) -> bool {
        let Some(session) = self.settings_ui.session.as_mut() else {
            return false;
        };
        let proposed = &session.hotkey_texts;
        match self
            .hotkeys
            .apply(registrar, &mut self.config.window, proposed)
        {
            Ok(()) => true,
            Err(errors) => {
                session.hotkey_errors = *errors;
                false
            }
        }
    }

    pub(in crate::app) fn cancel_settings(&mut self, ui: &mut Ui) {
        let Some(session) = self.settings_ui.session.take() else {
            return;
        };
        // The revert below restyles and re-flows from the saved settings, which
        // covers any preview still waiting for its timer.
        if std::mem::take(&mut self.settings_ui.pending_preview).is_pending() {
            Self::clear_timer(ui, Timer::Preview);
        }
        self.clear_highlight(ui);
        let keep_loose_changed = session.saved_window.keep_loose_icons_visible
            != self.config.window.keep_loose_icons_visible;
        let restyle = settings::needs_restyle(&session, &self.config);
        // A revert re-flows when the grid changed: the layout itself, the
        // icon size that scales it, or a Match Explorer toggle, which
        // imports Explorer's own icon size and spacing.
        let relayout = settings::needs_relayout(&session, &self.config);
        self.restore_spaces(ui, &session.saved_spaces);
        session.revert(&mut self.config);
        if keep_loose_changed {
            self.sync_desktop_icons_visibility(ui);
        }
        ui.set_ui_dark(self.ui_dark());
        self.sync_typography(ui);
        if restyle {
            self.restyle_all(ui);
        }
        if relayout {
            self.relayout_all(ui);
        }
        self.unpin_spaces(ui, &session.pinned);
    }

    /// Cancel: spaces an icon-size preview pinned fit their items again,
    /// unless they were resized since.
    fn unpin_spaces(&mut self, ui: &mut Ui, pinned: &[(SpaceId, Rect)]) {
        for (id, rect) in pinned {
            let still_pinned = self
                .config
                .desktop
                .space(*id)
                .is_some_and(|space| space.user_sized() && space.rect() == *rect);
            if still_pinned {
                self.commit(ui, self.fit_command(*id), rect.center());
            }
        }
    }

    /// Cancel: puts back every space whose customization changed while the
    /// window was open. Spaces deleted meanwhile are skipped.
    fn restore_spaces(&mut self, ui: &mut Ui, saved: &[SpaceSnapshot]) {
        for snapshot in saved {
            let Some(space) = self.config.desktop.space(snapshot.id) else {
                continue;
            };
            if SpaceSnapshot::of(space) == *snapshot {
                continue;
            }
            let at = space.rect().center();
            // Not `commit`: a restored look needs a restyle and re-flow.
            let look_restored = self.dispatch(snapshot.restore(), at).is_applied();
            let view_restored = self.dispatch(snapshot.restore_view(), at).is_applied();
            let tabs_restored = self.dispatch(snapshot.restore_tabs(), at).is_applied();
            let fold_restored = self.dispatch(snapshot.restore_fold(), at).is_applied();
            let folder_restored = snapshot
                .restore_folder()
                .is_some_and(|command| self.dispatch(command, at).is_applied());
            let title_restored = snapshot
                .restore_title()
                .is_some_and(|command| self.dispatch(command, at).is_applied());
            let privacy_restored = snapshot
                .restore_privacy()
                .map(|command| self.dispatch(command, at).is_applied())
                .contains(&true);
            let never_hide_restored = self
                .dispatch(snapshot.restore_never_hide(), at)
                .is_applied();
            if look_restored
                || view_restored
                || tabs_restored
                || fold_restored
                || folder_restored
                || title_restored
                || privacy_restored
            {
                self.restyle_space(ui, snapshot.id);
                self.reflow_space(ui, snapshot.id);
            }
            if never_hide_restored {
                self.sync_quick_hide_visibility(ui);
            }
            if fold_restored {
                self.arm_fold_timer(ui, std::time::Instant::now());
            }
            if folder_restored || view_restored {
                self.sync_watches(ui);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use deskspace_config::{Config, ConfigStore};
    use deskspace_platform::parse_hotkey;

    use super::super::super::hotkeys::FakeRegistrar;
    use super::*;
    use crate::settings::{HOTKEY_BINDINGS, Session};

    /// An app whose first two bindings hold Ctrl+F1 and Ctrl+F2, with a
    /// session no window shows proposing `changes`.
    fn proposing(changes: &[(usize, &str)], registrar: &mut FakeRegistrar) -> App {
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        let mut app = App::new(Config::new(), store, false);
        for (slot, binding) in HOTKEY_BINDINGS.iter().enumerate() {
            let text = ["Ctrl+F1", "Ctrl+F2"]
                .get(slot)
                .copied()
                .unwrap_or_default();
            binding.set_text(&mut app.config.window, text.to_owned());
        }
        app.hotkeys.register_all(registrar, &app.config.window);
        let mut session = Session::new(&app.config);
        for &(slot, text) in changes {
            session.hotkey_texts[slot] = text.to_owned();
        }
        app.settings_ui.set_windowless(Some(session));
        app
    }

    fn texts(app: &App) -> [&str; 2] {
        [0, 1].map(|slot| HOTKEY_BINDINGS[slot].text(&app.config.window))
    }

    fn keys(text: &str) -> Option<deskspace_platform::HotkeySpec> {
        parse_hotkey(text)
    }

    #[test]
    fn a_refused_set_keeps_the_bindings_in_force_through_cancel() {
        let mut registrar = FakeRegistrar::default();
        registrar.others.push(parse_hotkey("Ctrl+F12").unwrap());
        let mut app = proposing(&[(0, "Ctrl+F11"), (1, "Ctrl+F12")], &mut registrar);

        assert!(!app.apply_hotkeys(&mut registrar));

        let session = app.settings_ui.session.take().unwrap();
        assert_eq!(session.hotkey_errors[0], None);
        assert_eq!(
            session.hotkey_errors[1].as_deref(),
            Some("Ctrl+F12 is already in use by another app.")
        );
        assert_eq!(texts(&app), ["Ctrl+F1", "Ctrl+F2"]);
        session.revert(&mut app.config);
        assert_eq!(texts(&app), ["Ctrl+F1", "Ctrl+F2"]);
        assert_eq!(registrar.keys(0), keys("Ctrl+F1"), "the saved text works");
        assert_eq!(registrar.keys(1), keys("Ctrl+F2"));
    }

    #[test]
    fn a_retry_with_the_field_corrected_applies_the_set() {
        let mut registrar = FakeRegistrar::default();
        registrar.others.push(parse_hotkey("Ctrl+F12").unwrap());
        let mut app = proposing(&[(0, "Ctrl+F11"), (1, "Ctrl+F12")], &mut registrar);
        assert!(!app.apply_hotkeys(&mut registrar));

        app.settings_ui.session_mut().unwrap().hotkey_texts[1] = "Ctrl+F3".to_owned();
        assert!(app.apply_hotkeys(&mut registrar));

        assert_eq!(texts(&app), ["Ctrl+F11", "Ctrl+F3"]);
        assert_eq!(registrar.keys(0), keys("Ctrl+F11"));
        assert_eq!(registrar.keys(1), keys("Ctrl+F3"));
    }

    #[test]
    fn apply_without_a_session_registers_nothing() {
        let mut registrar = FakeRegistrar::default();
        let mut app = proposing(&[(0, "Ctrl+F11")], &mut registrar);
        app.settings_ui.set_windowless(None);
        let calls = registrar.calls;

        assert!(!app.apply_hotkeys(&mut registrar));
        assert_eq!(registrar.calls, calls);
        assert_eq!(texts(&app), ["Ctrl+F1", "Ctrl+F2"]);
    }
}
