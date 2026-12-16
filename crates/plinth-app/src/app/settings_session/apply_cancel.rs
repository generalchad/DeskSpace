//! Apply and Cancel: committing a settings session, or putting back what it
//! previewed.

use plinth_config::{Config, ConfigStore, IconDownloads, WindowSettings};
use plinth_core::geometry::Rect;
use plinth_core::{Command, SpaceId};
use plinth_platform::Ui;

use crate::settings::{self, HOTKEY_BINDINGS, Restore, SpaceSnapshot};

use super::super::hotkeys::Registrar;
use super::super::persist::{save_failure_text, write_config_to};
use super::super::{App, SpaceIcons, Timer};

/// Host interactions needed by Apply: hotkey registration plus confirmation
/// and error alerts. `Ui` implements it in production; tests use an in-memory
/// double.
pub(in crate::app) trait ApplyHost: Registrar {
    fn confirm(&mut self, title: &str, question: &str) -> bool;
    fn alert(&mut self, title: &str, text: &str);
}

impl ApplyHost for Ui {
    fn confirm(&mut self, title: &str, question: &str) -> bool {
        Ui::confirm(self, title, question)
    }

    fn alert(&mut self, title: &str, text: &str) {
        Ui::alert(self, title, text);
    }
}

/// Externally visible changes committed by Apply, run only after the
/// configuration has been written to disk.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) struct PostApply {
    pub start_with_windows: Option<bool>,
    pub takeover: bool,
    pub desktop_icons_visibility: bool,
    pub update_schedule: bool,
    pub icon_consent: Option<IconDownloads>,
}

impl PostApply {
    fn between(saved: &WindowSettings, current: &WindowSettings) -> Self {
        let start_with_windows = (saved.start_with_windows != current.start_with_windows)
            .then_some(current.start_with_windows);
        let takeover = saved.take_over_desktop != current.take_over_desktop;
        let desktop_icons_visibility =
            !takeover && saved.keep_loose_icons_visible != current.keep_loose_icons_visible;
        let update_schedule = saved.check_for_updates != current.check_for_updates;
        let icon_consent =
            (saved.icon_downloads != current.icon_downloads).then_some(current.icon_downloads);
        Self {
            start_with_windows,
            takeover,
            desktop_icons_visibility,
            update_schedule,
            icon_consent,
        }
    }
}

fn hotkey_texts_in(window: &WindowSettings) -> [String; HOTKEY_BINDINGS.len()] {
    std::array::from_fn(|slot| HOTKEY_BINDINGS[slot].text(window).to_owned())
}

impl App {
    /// Commits pending settings. Returns false (and keeps the window open)
    /// when a backup, hotkey registration, or configuration write fails.
    pub(in crate::app) fn apply_settings(&mut self, ui: &mut Ui) -> bool {
        let Some(post) = self.apply_settings_with(ui, Self::back_up_store, write_config_to) else {
            return false;
        };
        self.run_post_apply(ui, post);
        true
    }

    /// Commits the open session through `backup` and `write`, advancing the
    /// session baseline and returning the external side effects to run only
    /// after `write` succeeds. On failure, hotkeys roll back as one set, the
    /// baseline and draft remain intact, and `None` is returned.
    pub(in crate::app) fn apply_settings_with(
        &mut self,
        host: &mut impl ApplyHost,
        backup: impl FnOnce(&ConfigStore, Restore) -> Result<(), String>,
        write: impl FnOnce(&ConfigStore, &Config) -> Result<(), String>,
    ) -> Option<PostApply> {
        if !self.settings_ui.is_open() {
            return None;
        }
        if !self.prepare_restore_with(host, backup) {
            return None;
        }
        let previous_hotkeys = hotkey_texts_in(&self.config.window);
        if !self.apply_hotkeys(host) {
            return None;
        }
        if let Err(error) = write(&self.store, &self.config) {
            self.autosave.reported_failure = true;
            self.rollback_hotkeys(host, &previous_hotkeys);
            let text = save_failure_text(self.store.path(), &error);
            host.alert("Plinth could not save", &text);
            return None;
        }
        self.autosave.reported_failure = false;
        let session = self.settings_ui.session.as_mut()?;
        let post = PostApply::between(&session.saved_window, &self.config.window);
        session.commit(&self.config);
        Some(post)
    }

    /// Carries out the external side effects computed from a committed Apply.
    pub(in crate::app) fn run_post_apply(&mut self, ui: &mut Ui, post: PostApply) {
        if let Some(enabled) = post.start_with_windows {
            self.sync_start_with_windows(enabled);
        }
        if post.takeover {
            self.apply_takeover(ui);
        } else if post.desktop_icons_visibility {
            self.sync_desktop_icons_visibility(ui);
        }
        if post.update_schedule {
            self.sync_update_schedule(ui);
        }
        if let Some(consent) = post.icon_consent {
            // "Ask first" may show the question again, and "Allowed" fetches
            // what the user just agreed to.
            if consent == IconDownloads::Allowed {
                for spec in SpaceIcons::sets_in_use(self.config.desktop.spaces()) {
                    self.need_icon_set(ui, spec);
                }
            } else {
                self.space_icons.reset_asked();
            }
        }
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
            Ok(()) => {
                session.hotkey_errors = Default::default();
                true
            }
            Err(errors) => {
                session.hotkey_errors = *errors;
                false
            }
        }
    }

    /// Restores `previous` hotkeys as one set after a failed write. If another
    /// app took one of the old keys meanwhile, records the field error and
    /// re-registers the rest so no unpersisted new key stays active.
    fn rollback_hotkeys(
        &mut self,
        registrar: &mut impl Registrar,
        previous: &[String; HOTKEY_BINDINGS.len()],
    ) {
        if let Err(errors) = self
            .hotkeys
            .apply(registrar, &mut self.config.window, previous)
        {
            tracing::warn!("could not restore all hotkeys after save failure");
            if let Some(session) = self.settings_ui.session_mut() {
                session.hotkey_errors = *errors;
            }
            for (binding, text) in HOTKEY_BINDINGS.iter().zip(previous) {
                binding.set_text(&mut self.config.window, text.clone());
            }
            self.hotkeys.register_all(registrar, &self.config.window);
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
            self.arm_fold_timer(ui, std::time::Instant::now());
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
                self.commit(ui, Command::ResumeAutoSize { id: *id }, rect.center());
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
            self.dispatch(snapshot.restore_animations(), at);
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
#[derive(Debug, Default)]
pub(in crate::app) struct FakeApplyHost {
    pub(in crate::app) registrar: super::super::hotkeys::FakeRegistrar,
    pub(in crate::app) confirm: bool,
    pub(in crate::app) confirms: Vec<(String, String)>,
    pub(in crate::app) alerts: Vec<(String, String)>,
}

#[cfg(test)]
impl Registrar for FakeApplyHost {
    type Error = &'static str;

    fn register(
        &mut self,
        index: i32,
        spec: plinth_platform::HotkeySpec,
    ) -> Result<plinth_platform::Hotkey, Self::Error> {
        self.registrar.register(index, spec)
    }

    fn unregister(&mut self, hotkey: plinth_platform::Hotkey) {
        self.registrar.unregister(hotkey);
    }
}

#[cfg(test)]
impl ApplyHost for FakeApplyHost {
    fn confirm(&mut self, title: &str, question: &str) -> bool {
        self.confirms.push((title.to_owned(), question.to_owned()));
        self.confirm
    }

    fn alert(&mut self, title: &str, text: &str) {
        self.alerts.push((title.to_owned(), text.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use plinth_config::{Config, ConfigStore, SettingsBackup};
    use plinth_platform::parse_hotkey;

    use super::super::super::hotkeys::FakeRegistrar;
    use super::*;
    use crate::settings::{HOTKEY_BINDINGS, Session, stage_backup};

    fn scratch(test: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("plinth-apply-cancel-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    /// An app whose first two bindings hold Ctrl+F1 and Ctrl+F2, with a
    /// session no window shows proposing `changes`.
    fn proposing(changes: &[(usize, &str)], registrar: &mut FakeRegistrar) -> App {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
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

    fn keys(text: &str) -> Option<plinth_platform::HotkeySpec> {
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

    #[test]
    fn write_failure_rolls_back_hotkeys_keeps_draft_and_retries() {
        let root = scratch("retry");
        let path = root.join("plinth.toml");
        let mut registrar = FakeRegistrar::default();
        let mut app = proposing(&[(0, "Ctrl+F11"), (1, "Ctrl+F3")], &mut registrar);
        app.store = ConfigStore::with_path(&path);
        let baseline_takeover = app.config.window.take_over_desktop;
        app.config.window.start_with_windows = true;
        app.config.window.take_over_desktop = !baseline_takeover;
        app.config.theme.tint_opacity = 42;
        app.autosave.reported_failure = true;
        app.settings_ui.session_mut().unwrap().dirty = true;
        let baseline_window = app
            .settings_ui
            .session
            .as_ref()
            .unwrap()
            .saved_window
            .clone();
        let baseline_theme = app
            .settings_ui
            .session
            .as_ref()
            .unwrap()
            .saved_theme
            .clone();

        let mut host = FakeApplyHost {
            registrar,
            ..FakeApplyHost::default()
        };
        let attempts = std::cell::Cell::new(0usize);
        let write = |store: &ConfigStore, config: &Config| {
            let attempt = attempts.get() + 1;
            attempts.set(attempt);
            if attempt == 1 {
                Err("Access is denied.".to_owned())
            } else {
                write_config_to(store, config)
            }
        };

        assert_eq!(
            app.apply_settings_with(&mut host, App::back_up_store, write),
            None
        );
        assert_eq!(attempts.get(), 1);
        assert!(!path.exists(), "failed write left no config file");
        assert_eq!(host.alerts.len(), 1, "Apply always reports write failure");
        assert_eq!(host.alerts[0].0, "Plinth could not save");
        assert!(host.alerts[0].1.contains("Access is denied."));
        assert_eq!(host.registrar.keys(0), keys("Ctrl+F1"));
        assert_eq!(host.registrar.keys(1), keys("Ctrl+F2"));
        assert_eq!(texts(&app), ["Ctrl+F1", "Ctrl+F2"]);

        let session = app.settings_ui.session.as_ref().unwrap();
        assert!(session.dirty, "session remains dirty for retry or cancel");
        assert_eq!(session.saved_window, baseline_window);
        assert_eq!(session.saved_theme, baseline_theme);
        assert_eq!(session.hotkey_texts[0], "Ctrl+F11");
        assert_eq!(session.hotkey_texts[1], "Ctrl+F3");
        assert!(app.config.window.start_with_windows);
        assert_eq!(app.config.window.take_over_desktop, !baseline_takeover);
        assert_eq!(app.config.theme.tint_opacity, 42);

        let post = app
            .apply_settings_with(&mut host, App::back_up_store, write)
            .expect("retry commits");
        assert_eq!(attempts.get(), 2);
        assert_eq!(post.start_with_windows, Some(true));
        assert!(post.takeover);
        assert!(!app.autosave.reported_failure);
        assert!(!app.settings_ui.session.as_ref().unwrap().dirty);
        assert_eq!(host.registrar.keys(0), keys("Ctrl+F11"));
        assert_eq!(host.registrar.keys(1), keys("Ctrl+F3"));
        assert_eq!(texts(&app), ["Ctrl+F11", "Ctrl+F3"]);

        let reloaded = app.store.load().unwrap();
        assert_eq!(reloaded.theme.tint_opacity, 42);
        assert!(reloaded.window.start_with_windows);
        assert_eq!(reloaded.window.take_over_desktop, !baseline_takeover);
        assert_eq!(HOTKEY_BINDINGS[0].text(&reloaded.window), "Ctrl+F11");
        assert_eq!(HOTKEY_BINDINGS[1].text(&reloaded.window), "Ctrl+F3");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cancel_after_write_failure_restores_saved_baseline() {
        let mut registrar = FakeRegistrar::default();
        let mut app = proposing(&[(0, "Ctrl+F11"), (1, "Ctrl+F3")], &mut registrar);
        let original = app.config.clone();
        app.config.window.start_with_windows = true;
        app.config.window.take_over_desktop = true;
        app.config.theme.tint_opacity = 42;
        app.settings_ui.session_mut().unwrap().dirty = true;

        let mut host = FakeApplyHost {
            registrar,
            ..FakeApplyHost::default()
        };
        assert_eq!(
            app.apply_settings_with(
                &mut host,
                App::back_up_store,
                |_, _| Err("disk full".into())
            ),
            None
        );

        let session = app.settings_ui.session.take().unwrap();
        session.revert(&mut app.config);
        assert_eq!(app.config, original);
        assert_eq!(host.registrar.keys(0), keys("Ctrl+F1"));
        assert_eq!(host.registrar.keys(1), keys("Ctrl+F2"));
    }

    #[test]
    fn failed_backup_stops_before_hotkeys_and_write() {
        let root = scratch("backup-fail");
        let path = root.join("plinth.toml");
        let mut registrar = FakeRegistrar::default();
        let mut app = proposing(&[], &mut registrar);
        app.store = ConfigStore::with_path(&path);
        write_config_to(&app.store, &app.config).unwrap();

        let mut staged = Config::new();
        staged.window.toggle_hotkey = "Ctrl+F11".to_owned();
        staged.window.take_over_desktop = !app.config.window.take_over_desktop;
        let backup_pack = SettingsBackup::new("Imported", &staged);
        {
            let session = app.settings_ui.session_mut().unwrap();
            stage_backup(&mut app.config, session, &backup_pack, Restore::Import);
        }

        let mut host = FakeApplyHost {
            registrar,
            confirm: true,
            ..FakeApplyHost::default()
        };
        let calls_before = host.registrar.calls;
        let mut write_calls = 0usize;
        let result = app.apply_settings_with(
            &mut host,
            |_, _| Err("path too long".to_owned()),
            |_, _| {
                write_calls += 1;
                Ok(())
            },
        );
        assert_eq!(result, None);
        assert_eq!(write_calls, 0, "write must not run when backup fails");
        assert_eq!(host.registrar.calls, calls_before);
        assert_eq!(host.alerts.len(), 1);
        assert_eq!(
            host.alerts[0].0,
            "Plinth could not keep a copy of its settings"
        );
        assert_eq!(host.registrar.keys(0), keys("Ctrl+F1"));
        let session = app.settings_ui.session.as_ref().unwrap();
        assert!(session.dirty);
        assert_eq!(session.restore, Some(Restore::Import));

        let post = app
            .apply_settings_with(&mut host, App::back_up_store, write_config_to)
            .expect("retry succeeds once backup succeeds");
        assert!(post.takeover);
        assert_eq!(host.registrar.keys(0), keys("Ctrl+F11"));
        assert!(!app.settings_ui.session.as_ref().unwrap().dirty);
        assert_eq!(app.settings_ui.session.as_ref().unwrap().restore, None);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ordinary_saves_keep_global_previews_off_disk_across_import_and_reset() {
        use plinth_core::typography::{Font, Role};
        use plinth_core::{Backdrop, Color, Command, Rect};

        for from in [Restore::Import, Restore::Reset] {
            let root = scratch(match from {
                Restore::Import => "isolate-import",
                Restore::Reset => "isolate-reset",
            });
            let path = root.join("plinth.toml");
            let store = ConfigStore::with_path(&path);

            let mut initial = Config::new();
            initial.theme.backdrop = Backdrop::Solid;
            initial.desktop.layout.gap = 20;
            initial.recent_colors = vec![Color::rgb(1, 1, 1)];
            initial.window.toggle_hotkey = "Ctrl+F1".to_owned();
            initial.window.start_with_windows = false;
            initial.window.take_over_desktop = false;
            initial.window.keep_loose_icons_visible = false;
            initial.window.check_for_updates = false;
            initial.window.install_updates = false;
            initial.window.prerelease_updates = false;
            initial.window.icon_downloads = IconDownloads::Ask;
            let space_id = crate::fixtures::create_space(
                &mut initial.desktop,
                "Work",
                Rect::new(0, 0, 200, 200),
            );
            crate::fixtures::add_item(&mut initial.desktop, space_id, "C:/Temp/first.lnk");
            write_config_to(&store, &initial).unwrap();

            let mut app = App::new(initial.clone(), store, false);
            let mut host = FakeApplyHost {
                confirm: true,
                ..FakeApplyHost::default()
            };
            app.hotkeys
                .register_all(&mut host.registrar, &app.config.window);
            app.settings_ui
                .set_windowless(Some(Session::new(&app.config)));

            let mut draft_pack = SettingsBackup::default();
            if from == Restore::Import {
                let mut imported = Config::new();
                imported.theme.backdrop = Backdrop::Acrylic;
                imported.desktop.layout.gap = 4;
                imported
                    .typography
                    .set(Role::SpaceTitle, Font::new("Arial", 18.0, 700));
                imported.recent_colors = vec![Color::rgb(9, 9, 9)];
                imported.window.toggle_hotkey = "Ctrl+F11".to_owned();
                imported.window.start_with_windows = true;
                imported.window.take_over_desktop = true;
                imported.window.keep_loose_icons_visible = true;
                imported.window.check_for_updates = true;
                imported.window.install_updates = true;
                imported.window.prerelease_updates = true;
                imported.window.icon_downloads = IconDownloads::Allowed;
                draft_pack = SettingsBackup::new("Imported", &imported);
            }
            {
                let session = app.settings_ui.session_mut().unwrap();
                stage_backup(&mut app.config, session, &draft_pack, from);
            }

            // Pending system preferences must not act before Apply.
            assert!(!app.desktop_takeover());
            assert!(!app.layer_active());
            assert!(
                app.desired_watches(Some(PathBuf::from("C:/Users/me/Desktop")))
                    .is_empty()
            );
            assert!(!app.committed_window().keep_loose_icons_visible);
            assert!(!app.committed_window().check_for_updates);
            assert_eq!(app.committed_window().icon_downloads, IconDownloads::Ask);

            // Commit a file drop, a space move, and update bookkeeping during preview.
            let moved_rect = Rect::new(40, 60, 220, 240);
            assert!(
                app.dispatch(
                    Command::SetSpaceRect {
                        id: space_id,
                        rect: moved_rect,
                    },
                    moved_rect.center()
                )
                .is_applied()
            );
            crate::fixtures::add_item(&mut app.config.desktop, space_id, "C:/Temp/dropped.lnk");
            let expected_rect = app.config.desktop.space(space_id).unwrap().rect();
            assert_ne!(expected_rect, Rect::new(0, 0, 200, 200));
            app.update_committed_window(|window| {
                window.last_update_check = Some(1_700_000_000);
                window.skipped_version = Some("9.9.9".to_owned());
            });

            // Trigger both an ordinary save and the shutdown-style write BEFORE Cancel.
            assert!(app.save_with(write_config_to, |_, _| panic!("unexpected save alert")));
            app.write_config().unwrap();

            let on_disk = app.store.load().unwrap();
            let space_on_disk = on_disk.desktop.space(space_id).unwrap();
            assert_eq!(space_on_disk.items().len(), 2, "dropped item saved");
            assert_eq!(
                space_on_disk.items()[1].path,
                PathBuf::from("C:/Temp/dropped.lnk")
            );
            assert_eq!(space_on_disk.rect(), expected_rect, "moved space saved");
            assert_eq!(on_disk.window.last_update_check, Some(1_700_000_000));
            assert_eq!(on_disk.window.skipped_version.as_deref(), Some("9.9.9"));
            assert_eq!(on_disk.theme, initial.theme, "draft theme stayed off disk");
            assert_eq!(on_disk.desktop.layout, initial.desktop.layout);
            assert_eq!(on_disk.typography, initial.typography);
            assert_eq!(on_disk.recent_colors, initial.recent_colors);
            assert!(!on_disk.window.take_over_desktop);
            assert!(!on_disk.window.start_with_windows);
            assert_eq!(on_disk.window.toggle_hotkey, "Ctrl+F1");

            // Explicit export still writes the displayed draft.
            let exported = settings::backup_to_export(
                &app.config,
                app.settings_ui.session().unwrap(),
                "Draft",
            );
            assert_eq!(exported.theme, draft_pack.theme);
            assert_eq!(
                exported.window.toggle_hotkey,
                draft_pack.window.toggle_hotkey
            );

            // Apply writes a pre-Apply backup of the committed config (including the
            // drop and update bookkeeping), then commits the draft on disk.
            let post = app
                .apply_settings_with(&mut host, App::back_up_store, write_config_to)
                .expect("apply commits");
            assert!(post.takeover);
            assert!(app.desktop_takeover());

            let prefix = format!("plinth.toml.{}-", from.reason());
            let backup_path = std::fs::read_dir(&root)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .find(|entry| {
                    entry
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().starts_with(&prefix))
                })
                .expect("pre-apply backup created");
            let backup = ConfigStore::with_path(&backup_path).load().unwrap();
            assert_eq!(backup.theme, initial.theme);
            assert_eq!(backup.desktop.layout, initial.desktop.layout);
            assert_eq!(backup.recent_colors, initial.recent_colors);
            assert!(!backup.window.take_over_desktop);
            assert_eq!(backup.window.toggle_hotkey, "Ctrl+F1");
            assert_eq!(backup.desktop.space(space_id).unwrap().items().len(), 2);
            assert_eq!(backup.window.last_update_check, Some(1_700_000_000));
            assert_eq!(backup.window.skipped_version.as_deref(), Some("9.9.9"));

            let committed = app.store.load().unwrap();
            assert_eq!(committed.theme, draft_pack.theme);
            assert_eq!(committed.desktop.layout, draft_pack.layout);
            assert_eq!(committed.recent_colors, draft_pack.recent_colors);
            assert!(committed.window.take_over_desktop);
            assert_eq!(
                committed.window.toggle_hotkey,
                draft_pack.window.toggle_hotkey
            );
            assert_eq!(committed.desktop.space(space_id).unwrap().items().len(), 2);
            assert_eq!(committed.window.last_update_check, Some(1_700_000_000));
            assert_eq!(committed.window.skipped_version.as_deref(), Some("9.9.9"));

            let _ = std::fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn cancel_and_clean_exit_after_drop_keep_committed_work_and_drop_preview() {
        use plinth_core::{Backdrop, Color, Rect};

        let root = scratch("isolate-cancel");
        let store = ConfigStore::with_path(root.join("plinth.toml"));
        let mut initial = Config::new();
        initial.theme.backdrop = Backdrop::Solid;
        initial.recent_colors = vec![Color::rgb(1, 1, 1)];
        initial.window.take_over_desktop = false;
        let space_id =
            crate::fixtures::create_space(&mut initial.desktop, "Work", Rect::new(0, 0, 200, 200));
        write_config_to(&store, &initial).unwrap();

        let mut app = App::new(initial.clone(), store, false);
        app.settings_ui
            .set_windowless(Some(Session::new(&app.config)));

        let mut imported = Config::new();
        imported.theme.backdrop = Backdrop::Clear;
        imported.recent_colors = vec![Color::rgb(9, 9, 9)];
        imported.window.take_over_desktop = true;
        let pack = SettingsBackup::new("Imported", &imported);
        {
            let session = app.settings_ui.session_mut().unwrap();
            stage_backup(&mut app.config, session, &pack, Restore::Import);
        }

        crate::fixtures::add_item(&mut app.config.desktop, space_id, "C:/Temp/dropped.lnk");
        app.update_committed_window(|window| {
            window.last_update_check = Some(1_700_000_123);
        });
        assert!(app.save_with(write_config_to, |_, _| panic!("unexpected alert")));

        // Cancel discards the preview while preserving the drop and bookkeeping.
        let session = app.settings_ui.session.take().unwrap();
        session.revert(&mut app.config);
        assert_eq!(app.config.theme, initial.theme);
        assert_eq!(app.config.recent_colors, initial.recent_colors);
        assert!(!app.config.window.take_over_desktop);
        assert_eq!(app.config.window.last_update_check, Some(1_700_000_123));
        assert_eq!(app.config.desktop.space(space_id).unwrap().items().len(), 1);

        // Clean exit flush writes the reverted state + drop + bookkeeping.
        app.write_config().unwrap();
        let on_disk = app.store.load().unwrap();
        assert_eq!(on_disk.theme, initial.theme);
        assert!(!on_disk.window.take_over_desktop);
        assert_eq!(on_disk.window.last_update_check, Some(1_700_000_123));
        assert_eq!(on_disk.desktop.space(space_id).unwrap().items().len(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }
}
