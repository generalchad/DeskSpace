//! `App` settings session: the settings window, its edits, and previews.

use std::path::PathBuf;

use deskspace_config::{IconDownloads, PackKind, ThemeFile};
use deskspace_core::geometry::{Point, Rect};
use deskspace_core::{Command, ItemKind, Space, SpaceId, SpaceLook, UnavailableReason};
use deskspace_platform::{
    FieldValue, IconUser, PreviewItem, SettingsEvent, SpacePreview, ThumbnailMode, Ui,
    windows_build,
};

use crate::scene::item_label;
use crate::settings::{self, ButtonAction, FieldEffect, Page, Scope, Session, SpaceSnapshot};

use super::{App, Preview, Surface, Timer};

/// How long a settings preview may lag the edit that caused it. `WM_TIMER`
/// is only delivered once the queue is empty, so a burst of slider ticks
/// collapses into one restyle or re-flow.
const PREVIEW_DELAY_MS: u32 = 15;
/// How long the space selected in the settings window stays highlighted.
const HIGHLIGHT_MS: u32 = 1200;

/// The pixel size of an unavailable lens's stock icon in Settings' scopes pane
/// and page header, so it stays crisp at 100 % and 150 %.
const SETTINGS_LENS_ICON_SIZE: i32 = 32;

/// The pixel size of the icons rendered for the Items page preview. The
/// preview draws them at 40 px at 100 % scaling, so 64 px stays sharp up to
/// 150 %.
const PREVIEW_ICON_SIZE: i32 = 64;

/// How many of a preview's items ask the icon worker for their own icon. The
/// rest draw their kind's generic icon: the page is a picture, not a
/// scrollable file list, and a 50,000-item lens must not queue 50,000 loads.
const PREVIEW_ICON_LIMIT: usize = 60;

/// The settings window's file filter for a theme file.
const THEME_FILTER: &[(&str, &str)] = &[("DeskSpace theme", "*.deskspace-theme.toml")];

/// The open settings window's state: its session, the preview it still owes
/// the spaces, and the space it highlights.
#[derive(Debug, Default)]
pub(super) struct SettingsUi {
    session: Option<Session>,
    /// A settings edit is waiting for `Timer::Preview` to restyle or re-flow
    /// every space.
    pending_preview: Preview,
    /// The space highlighted for the settings window, until `Timer::Highlight`.
    highlighted: Option<SpaceId>,
    /// A form refresh was skipped because the page it would fill was hidden
    /// (`refresh_preview`); the next page switch makes it.
    refresh_owed: bool,
}

impl SettingsUi {
    pub(super) fn is_open(&self) -> bool {
        self.session.is_some()
    }

    pub(super) fn session_mut(&mut self) -> Option<&mut Session> {
        self.session.as_mut()
    }

    /// Holds `session` with no window to show it, for the edits a verb
    /// stages and applies, or lets it go with `None`.
    pub(super) fn set_windowless(&mut self, session: Option<Session>) {
        self.session = session;
    }

    pub(super) fn highlighted(&self) -> Option<SpaceId> {
        self.highlighted
    }
}

/// Loads stock icons for every unavailable lens whose reason has a distinct
/// icon (`Missing` or `Network`) at `SETTINGS_LENS_ICON_SIZE`.
fn settings_lens_icons(
    unavailable: &std::collections::HashMap<SpaceId, UnavailableReason>,
    mut load: impl FnMut(UnavailableReason, i32) -> Option<deskspace_platform::Icon>,
) -> std::collections::BTreeMap<SpaceId, deskspace_platform::Icon> {
    unavailable
        .iter()
        .filter(|(_, reason)| {
            matches!(
                reason,
                UnavailableReason::Missing | UnavailableReason::Network
            )
        })
        .filter_map(|(&id, reason)| {
            let icon = load(*reason, SETTINGS_LENS_ICON_SIZE)?;
            Some((id, icon))
        })
        .collect()
}

impl App {
    /// Deletes the space shown in the settings window, from the header's
    /// "Delete space" button. Deletion is immediate and Cancel does not bring
    /// the space back, matching the space menu. The window falls back to
    /// All spaces when the scoped space is gone.
    pub(super) fn delete_space_from_settings(&mut self, ui: &mut Ui, id: SpaceId) {
        self.delete_space(ui, id);
        if self.config.desktop.space(id).is_some() {
            // Not confirmed, or kept because a stored file could not be moved
            // back to the desktop.
            self.refresh_settings(ui);
            return;
        }
        if let Some(session) = self.settings_ui.session.as_mut() {
            session.forget_space(id);
        }
        self.icons.forget_user(IconUser::SettingsPreview(id.0));
        self.clear_highlight(ui);
        self.refresh_settings(ui);
    }

    fn settings_form(&mut self) -> Option<deskspace_platform::SettingsForm> {
        let glyphs = self
            .config
            .desktop
            .spaces()
            .iter()
            .filter_map(|space| Some((space.id, self.space_icons.space_glyph(space)?)))
            .collect();
        let lens_icons = settings_lens_icons(&self.unavailable_lenses, |reason, size| {
            self.icons.unavailable_folder_icon(reason, size)
        });
        let session = self.settings_ui.session.as_mut()?;
        session.glyphs = glyphs;
        session.lens_icons = lens_icons;
        session.onedrive_lenses = self.onedrive_lenses.clone();
        session.global_privacy = self.privacy.is_global();
        let scope = session.scope.space();
        let preview = self.space_preview(scope);
        self.settings_ui.session.as_ref().map(|session| {
            settings::build_form(
                &self.config,
                session,
                self.system.dark(),
                self.system.animations(),
                self.store.path(),
                preview,
            )
        })
    }

    /// What the Items page shows for the space `scope`: its title, its
    /// colors as opaque fills, and its items' labels and icons as the space
    /// draws them. Empty for any other scope, which never lists the page.
    pub(super) fn space_preview(&mut self, scope: Option<SpaceId>) -> SpacePreview {
        let Some(space) = scope.and_then(|id| self.config.desktop.space(id)) else {
            return SpacePreview::default();
        };
        let id = space.id;
        let show_extensions = self.shows_extensions(Surface::Space(id));
        let overlay_size = space.theme(&self.config.theme).overlay_size;
        let title = space.title().to_owned();
        let entries: Vec<(PathBuf, ItemKind, String)> = space
            .items()
            .iter()
            .map(|item| {
                (
                    item.path.clone(),
                    item.kind,
                    item_label(item, show_extensions),
                )
            })
            .collect();
        let (fill, title_fill, text) = settings::space_preview_colors(&self.palette_for(id));
        self.icons.begin_scene(IconUser::SettingsPreview(id.0));
        let items = entries
            .into_iter()
            .enumerate()
            .map(|(index, (path, kind, label))| {
                let icon = if index < PREVIEW_ICON_LIMIT {
                    self.icons.icon_for(
                        &path,
                        kind,
                        PREVIEW_ICON_SIZE,
                        overlay_size,
                        ThumbnailMode::IconOnly,
                    )
                } else {
                    self.icons
                        .icon_ready(&path, kind, PREVIEW_ICON_SIZE, overlay_size)
                };
                PreviewItem { label, icon }
            })
            .collect();
        self.icons.end_scene();
        SpacePreview {
            title,
            fill,
            title_fill,
            text,
            unavailable: self.unavailable_lenses.get(&id).copied(),
            items,
        }
    }

    pub(super) fn open_settings(&mut self, ui: &mut Ui) {
        self.open_settings_with(ui, None);
    }

    /// Opens the settings window, or brings it to the front, on `scope` when
    /// one is given (a space's "Space settings…"); otherwise where it was.
    pub(super) fn open_settings_with(&mut self, ui: &mut Ui, scope: Option<SpaceId>) {
        self.open_settings_at(ui, scope, None);
    }

    /// `open_settings_with`, on `page` when the scope lists it.
    pub(super) fn open_settings_at(
        &mut self,
        ui: &mut Ui,
        scope: Option<SpaceId>,
        page: Option<Page>,
    ) {
        self.load_installed_fonts(ui);
        let config = &self.config;
        let fonts = self.fonts.installed();
        let session = self.settings_ui.session.get_or_insert_with(|| {
            let mut session = Session::new(config);
            session.themes = ThemeFile::list(&self.store.pack_dir(PackKind::Theme));
            session.fonts = fonts.to_vec();
            session
        });
        if let Some(id) = scope {
            let scope = Scope::Space(id);
            session.select_scope(scope, scope.kind(config));
        }
        if let Some(page) = page {
            session.select_page(page);
        }
        if let Some(form) = self.settings_form() {
            ui.open_settings(&form);
        }
        if let Some(id) = scope {
            self.watch_highlight(ui, id);
        }
    }

    /// Highlights a space so it can be found on the desktop, and arms the
    /// timer that clears it. Selecting another space moves the highlight.
    pub(super) fn watch_highlight(&mut self, ui: &mut Ui, id: SpaceId) {
        if self.settings_ui.highlighted != Some(id) {
            self.clear_highlight(ui);
            self.settings_ui.highlighted = Some(id);
            self.refresh_space(ui, id);
        }
        Self::set_timer(ui, Timer::Highlight, HIGHLIGHT_MS);
    }

    /// Removes the settings-window highlight, if any.
    pub(super) fn clear_highlight(&mut self, ui: &mut Ui) {
        if let Some(id) = self.settings_ui.highlighted.take() {
            Self::clear_timer(ui, Timer::Highlight);
            if self.config.desktop.space(id).is_some() {
                self.refresh_space(ui, id);
            }
        }
    }

    /// Takes a committed edit made outside the window (a menu command or an
    /// inline rename) into an open settings window's Cancel snapshot, so
    /// Cancel does not undo it, and shows it.
    pub(super) fn resnapshot_settings(&mut self, ui: &mut Ui, id: SpaceId) {
        if let (Some(session), Some(space)) = (
            self.settings_ui.session_mut(),
            self.config.desktop.space(id),
        ) {
            session.resnapshot(space);
            self.refresh_settings(ui);
        }
    }

    /// Whether the settings window shows space `id`'s pages.
    pub(super) fn settings_shows(&self, id: SpaceId) -> bool {
        self.settings_ui
            .session
            .as_ref()
            .is_some_and(|session| session.scope == Scope::Space(id))
    }

    pub(super) fn refresh_settings(&mut self, ui: &mut Ui) {
        self.settings_ui.refresh_owed = false;
        if let Some(form) = self.settings_form() {
            ui.update_settings(&form);
        }
    }

    /// An Items preview's icons arrived: rebuild the form if the window
    /// still shows that space's Items page, so the picture fills in only
    /// while it is on screen. On another of that space's pages, the next page
    /// switch rebuilds it.
    pub(super) fn refresh_preview(&mut self, ui: &mut Ui, id: SpaceId) {
        let Some(session) = self.settings_ui.session.as_ref() else {
            return;
        };
        if session.scope != Scope::Space(id) {
            return;
        }
        if session.page == Page::Items {
            self.refresh_settings(ui);
        } else {
            self.settings_ui.refresh_owed = true;
        }
    }

    pub(super) fn on_settings_event(&mut self, ui: &mut Ui, event: SettingsEvent) {
        let Some(session) = self.settings_ui.session.as_mut() else {
            return;
        };
        let editing_space = session.scope.space().is_some();
        match event {
            SettingsEvent::Changed { field, value } if editing_space => {
                self.on_space_field(ui, field, value);
            }
            // Session-only and outside the config, so Cancel leaves it (D34).
            SettingsEvent::Changed {
                field: settings::field::GLOBAL_PRIVACY,
                value: FieldValue::Toggle(on),
            } => self.set_global_privacy(ui, on),
            SettingsEvent::Changed { field, value } => {
                let effect = settings::apply_field(
                    &mut self.config,
                    session,
                    field,
                    value,
                    self.system.dark(),
                );
                if effect == FieldEffect::Appearance {
                    ui.set_ui_dark(self.ui_dark());
                    self.schedule_preview(ui, Preview::restyle_all());
                } else if effect == FieldEffect::Layout {
                    self.schedule_preview(ui, Preview::relayout_all());
                } else if effect == FieldEffect::Look {
                    self.schedule_preview(ui, Preview::look_all());
                } else if effect == FieldEffect::Fonts {
                    self.sync_typography(ui);
                }
                self.refresh_settings(ui);
            }
            SettingsEvent::Button { field } => {
                if let Some(action) = settings::button_action(field) {
                    self.on_settings_button(ui, action);
                }
            }
            SettingsEvent::BannerButton => {
                let on = session
                    .scope
                    .space()
                    .and_then(|id| self.config.desktop.space(id))
                    .is_some_and(|space| !space.custom());
                let command = settings::customize_space(&self.config, session, on);
                self.apply_space_setting(ui, command);
            }
            SettingsEvent::HeaderButton => {
                if let Some(id) = session.scope.space() {
                    self.delete_space_from_settings(ui, id);
                }
            }
            // The name and the icon commit at once, as on the desktop, and
            // Cancel keeps them (D16).
            SettingsEvent::HeaderRenamed { title } => {
                if let Some(id) = session.scope.space() {
                    self.rename_space_to(ui, id, &title);
                    self.refresh_settings(ui);
                }
            }
            SettingsEvent::HeaderIconPressed => {
                if let Some(id) = session.scope.space() {
                    self.pick_space_icon(ui, id);
                }
            }
            SettingsEvent::ScopeChanged { scope } => {
                let scope = settings::scope_at(&self.config, scope);
                if let Some(previous) = session.scope.space() {
                    self.icons
                        .forget_user(IconUser::SettingsPreview(previous.0));
                }
                session.select_scope(scope, scope.kind(&self.config));
                self.refresh_settings(ui);
                match scope.space() {
                    Some(id) => self.watch_highlight(ui, id),
                    None => self.clear_highlight(ui),
                }
            }
            // The window has already switched pages and no field changed, so
            // a page switch needs no new form unless one is owed.
            SettingsEvent::NavChanged { entry } => {
                session.select_entry(entry);
                if self.settings_ui.refresh_owed {
                    self.refresh_settings(ui);
                }
            }
            SettingsEvent::PreviewRemove { index, .. } => {
                if let Some(id) = session.scope.space() {
                    self.delete_space_item(ui, id, index);
                }
            }
            SettingsEvent::PreviewAdd { x, y, .. } => {
                if let Some(id) = session.scope.space() {
                    self.offer_new_shortcut(ui, id, Point::new(x, y));
                }
            }
            SettingsEvent::Apply => {
                self.apply_settings(ui);
                self.refresh_settings(ui);
            }
            SettingsEvent::Ok => {
                let scope = session.scope.space();
                if self.apply_settings(ui) {
                    if let Some(scope) = scope {
                        self.icons.forget_user(IconUser::SettingsPreview(scope.0));
                    }
                    self.settings_ui.session = None;
                    self.clear_highlight(ui);
                    ui.close_settings();
                } else {
                    self.refresh_settings(ui);
                }
            }
            SettingsEvent::Cancel => {
                let scope = session.scope.space();
                self.cancel_settings(ui);
                if let Some(scope) = scope {
                    self.icons.forget_user(IconUser::SettingsPreview(scope.0));
                }
                ui.close_settings();
            }
        }
    }

    fn on_settings_button(&mut self, ui: &mut Ui, action: ButtonAction) {
        let Some(session) = self.settings_ui.session.as_mut() else {
            return;
        };
        match (action, session.scope.space()) {
            (ButtonAction::ResetAppearance, Some(_)) => {
                let command = settings::copy_shared_look(&self.config, session);
                self.apply_space_setting(ui, command);
            }
            (ButtonAction::ResetAppearance, None) => {
                settings::reset_appearance(&mut self.config, session);
                self.restyle_all(ui);
                self.relayout_all(ui);
                self.refresh_settings(ui);
            }
            (ButtonAction::SaveTheme, _) => self.save_theme(ui),
            (ButtonAction::LoadTheme, _) => self.load_theme(ui),
            (ButtonAction::FitToContents, Some(id)) => {
                let at = self.space_center(id);
                if self.commit(ui, self.fit_command(id), at).is_applied() {
                    self.view_cache.set_scroll(id, 0);
                    self.view_cache.set_scroll_x(id, 0);
                }
                self.refresh_settings(ui);
            }
            // Only a space lists the button's page.
            (ButtonAction::FitToContents, None) => {}
            (ButtonAction::CheckForUpdates, _) => self.start_update_check(ui, true),
            (ButtonAction::SuggestIcons, _) => self.suggest_icons(ui),
            (ButtonAction::OpenLensFolder, Some(id)) => self.open_lens_folder(ui, id),
            (ButtonAction::ChangeLensFolder, Some(id)) => {
                let at = self.space_center(id);
                self.change_lens_folder(ui, id, at);
            }
            (ButtonAction::OpenLensFolder | ButtonAction::ChangeLensFolder, None) => {}
            (ButtonAction::OpenWindowsAnimationSettings, _) => {
                ui.open_url(settings::windows_animation_settings_uri(windows_build()));
            }
            (ButtonAction::ResetFonts, _) => {
                settings::reset_fonts(&mut self.config);
                self.sync_typography(ui);
                self.refresh_settings(ui);
            }
            (ButtonAction::ExportSettings, _) => self.export_settings(ui),
            (ButtonAction::ImportSettings, _) => self.import_settings(ui),
            (ButtonAction::ResetSettings, _) => self.reset_settings(ui),
        }
    }

    /// Defers the space refresh a settings edit needs. The timer is armed once
    /// and not restarted, so the spaces keep following a slider drag while the
    /// ticks in between collapse into one pass.
    pub(super) fn schedule_preview(&mut self, ui: &mut Ui, preview: Preview) {
        if !self.settings_ui.pending_preview.is_pending() {
            Self::set_timer(ui, Timer::Preview, PREVIEW_DELAY_MS);
        }
        self.settings_ui.pending_preview.merge(preview);
    }

    /// Runs the deferred settings preview.
    pub(super) fn flush_preview(&mut self, ui: &mut Ui) {
        Self::clear_timer(ui, Timer::Preview);
        let preview = std::mem::take(&mut self.settings_ui.pending_preview);
        if preview.restyle_all {
            self.restyle_all(ui);
        } else {
            for id in preview.restyle {
                self.restyle_space(ui, id);
            }
        }
        if preview.relayout_all {
            self.relayout_all(ui);
        } else {
            for id in preview.relayout {
                self.reflow_space(ui, id);
            }
        }
    }

    /// An edit on a space's page: dispatch its command at once, and preview
    /// it on that space alone.
    fn on_space_field(&mut self, ui: &mut Ui, field: u32, value: FieldValue) {
        let Some(session) = self.settings_ui.session.as_mut() else {
            return;
        };
        let edit = settings::space_edit(
            &self.config,
            session,
            field,
            value,
            self.system.dark(),
            &self.profile,
        );
        // Not `commit`: the edit is previewed now and saved by Apply.
        if let Some((id, command, effect)) = edit {
            let view_changed = matches!(&command, Command::SetSpaceView { .. });
            let fold_changed = matches!(&command, Command::SetSpaceFold { .. });
            if self.dispatch(command, self.space_center(id)).is_applied() {
                if view_changed && self.config.desktop.space(id).is_some_and(Space::is_lens) {
                    // A lens's worker sorts its list, so it needs the new
                    // rule.
                    self.sync_watches(ui);
                }
                if fold_changed {
                    self.record_fold_activity(ui, id);
                }
                match effect {
                    FieldEffect::Layout => self.schedule_preview(ui, Preview::relayout(id)),
                    FieldEffect::Look => self.schedule_preview(ui, Preview::look(id)),
                    FieldEffect::Lens => self.sync_watches(ui),
                    _ => self.schedule_preview(ui, Preview::restyle(id)),
                }
            }
        }
        self.refresh_settings(ui);
    }

    /// Writes the selected scope's look to a theme file. The theme's name is
    /// the file's, and the folder defaults to the one Windows offers.
    fn save_theme(&mut self, ui: &mut Ui) {
        let Some(chosen) =
            ui.pick_save_path("Save theme", "theme.deskspace-theme.toml", THEME_FILTER)
        else {
            return;
        };
        let path = PackKind::Theme.with_extension(&chosen);
        if path != chosen
            && path.exists()
            && !ui.confirm(
                "Replace theme",
                &format!("{} already exists.\n\nReplace it?", path.display()),
            )
        {
            return;
        }
        // The dialog and the confirmation pump messages, so read the scope
        // again afterwards.
        let Some(scope) = self
            .settings_ui
            .session
            .as_ref()
            .map(|session| session.scope.space())
        else {
            return;
        };
        let Some(look) = settings::look_to_save(&self.config, scope) else {
            return;
        };
        let theme = ThemeFile::new(PackKind::Theme.name_from_path(&path), look);
        match theme.save(&path) {
            Ok(()) => tracing::info!(path = %path.display(), "saved a theme"),
            Err(error) => ui.alert("DeskSpace could not save the theme", &error.to_string()),
        }
    }

    /// Opens a theme file and previews its look on the selected scope.
    fn load_theme(&mut self, ui: &mut Ui) {
        let Some(path) = ui.pick_files("Load theme", THEME_FILTER).into_iter().next() else {
            return;
        };
        match ThemeFile::load(&path) {
            Ok(theme) => self.use_theme(ui, theme.look),
            Err(error) => ui.alert("DeskSpace could not load the theme", &error.to_string()),
        }
    }

    /// Previews `look` on the selected scope as any other settings edit, so
    /// Cancel puts the previous look back.
    fn use_theme(&mut self, ui: &mut Ui, look: SpaceLook) {
        let Some(scope) = self
            .settings_ui
            .session
            .as_ref()
            .map(|session| session.scope.space())
        else {
            return;
        };
        match scope {
            Some(_) => {
                let command = match self.settings_ui.session.as_mut() {
                    Some(session) => settings::apply_space_theme(&self.config, session, look),
                    None => None,
                };
                self.apply_space_setting(ui, command);
            }
            None => self.stage_global_theme(ui, &look),
        }
    }

    /// Dispatches a space command from the settings window (the banner's
    /// button, "Copy from All spaces") and shows its result.
    fn apply_space_setting(&mut self, ui: &mut Ui, command: Option<Command>) {
        let id = match &command {
            Some(Command::CustomizeSpace { id, .. } | Command::SetSpaceLook { id, .. }) => *id,
            _ => return self.refresh_settings(ui),
        };
        // Not `commit`: a new look needs a restyle and re-flow, not a repaint.
        if let Some(command) = command
            && self.dispatch(command, self.space_center(id)).is_applied()
        {
            self.restyle_space(ui, id);
            self.reflow_space(ui, id);
        }
        self.refresh_settings(ui);
    }

    /// Commits pending settings. Returns false (and keeps the window open)
    /// when the hotkey cannot be used.
    pub(super) fn apply_settings(&mut self, ui: &mut Ui) -> bool {
        if !self.prepare_restore(ui) {
            return false;
        }
        let Some(texts) = self
            .settings_ui
            .session
            .as_ref()
            .map(|session| session.hotkey_texts.clone())
        else {
            return false;
        };
        for (slot, binding) in settings::HOTKEY_BINDINGS.iter().enumerate() {
            let text = texts[slot].trim().to_string();
            let current = binding.text(&self.config.window).to_string();
            if text == current && self.hotkeys.is_registered(slot) {
                continue;
            }
            if let Err(message) = self.hotkeys.register(ui, slot, &text) {
                // Put the previous binding back so the hotkey keeps working.
                let _ = self.hotkeys.register(ui, slot, &current);
                if let Some(session) = self.settings_ui.session.as_mut() {
                    session.hotkey_errors[slot] = Some(message);
                }
                return false;
            }
            binding.set_text(&mut self.config.window, text);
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
        if takeover_changed {
            self.apply_takeover(ui);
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
                for spec in super::SpaceIcons::sets_in_use(self.config.desktop.spaces()) {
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

    pub(super) fn cancel_settings(&mut self, ui: &mut Ui) {
        let Some(session) = self.settings_ui.session.take() else {
            return;
        };
        // The revert below restyles and re-flows from the saved settings, which
        // covers any preview still waiting for its timer.
        if std::mem::take(&mut self.settings_ui.pending_preview).is_pending() {
            Self::clear_timer(ui, Timer::Preview);
        }
        self.clear_highlight(ui);
        let restyle = settings::needs_restyle(&session, &self.config);
        // A revert re-flows when the grid changed: the layout itself, the
        // icon size that scales it, or a Match Explorer toggle, which
        // imports Explorer's own icon size and spacing.
        let relayout = settings::needs_relayout(&session, &self.config);
        self.restore_spaces(ui, &session.saved_spaces);
        session.revert(&mut self.config);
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
    use super::*;

    use deskspace_config::{Config, ConfigStore};

    fn app() -> App {
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        App::new(Config::new(), store, false)
    }

    #[test]
    fn a_header_rename_commits_only_a_new_name() {
        let mut app = app();
        let space = crate::fixtures::create_space(
            &mut app.config.desktop,
            "Work",
            deskspace_core::Rect::new(0, 0, 240, 120),
        );
        assert_eq!(
            app.title_command(space, "  Play  "),
            Some(Command::RenameSpace {
                id: space,
                title: "Play".into()
            }),
            "trimmed"
        );
        assert_eq!(app.title_command(space, "Work"), None, "unchanged");
        assert_eq!(app.title_command(space, "   "), None, "empty");
    }

    #[test]
    fn a_header_rename_of_a_lens_survives_cancel() {
        let mut app = app();
        let lens = crate::fixtures::create_lens(
            &mut app.config.desktop,
            "Downloads",
            deskspace_core::Rect::new(0, 0, 240, 120),
            "C:/Users/me/Downloads",
        );
        let mut session = Session::new(&app.config);
        let command = app.title_command(lens, "Inbox").expect("a new name");
        crate::fixtures::apply(&mut app.config.desktop, command);
        // `rename_space_to` takes the rename into the Cancel snapshot.
        session.resnapshot(app.config.desktop.space(lens).unwrap());
        let saved = session
            .saved_spaces
            .iter()
            .find(|saved| saved.id == lens)
            .unwrap();
        assert!(matches!(
            saved.restore_title(),
            Some(Command::SetLensTitle { text, .. }) if text == "Inbox"
        ));
    }

    #[test]
    fn the_items_preview_asks_for_only_a_page_of_icons() {
        let mut app = app();
        let space = crate::fixtures::create_space(
            &mut app.config.desktop,
            "Space",
            deskspace_core::Rect::new(0, 0, 240, 120),
        );
        for n in 0..(PREVIEW_ICON_LIMIT + 5) {
            crate::fixtures::add_item(
                &mut app.config.desktop,
                space,
                &format!("C:/missing/{n}.txt"),
            );
        }
        let preview = app.space_preview(Some(space));
        assert_eq!(preview.items.len(), PREVIEW_ICON_LIMIT + 5);
        assert_eq!(
            app.icons.wanted_len(),
            PREVIEW_ICON_LIMIT,
            "only the first page asks for its own icon"
        );
    }

    #[test]
    fn settings_form_carries_unavailable_lens_stock_icons() {
        let mut app = app();
        let missing = crate::fixtures::create_lens(
            &mut app.config.desktop,
            "Missing",
            deskspace_core::Rect::new(0, 0, 240, 120),
            "C:/Temp/missing",
        );
        let network = crate::fixtures::create_lens(
            &mut app.config.desktop,
            "Share",
            deskspace_core::Rect::new(300, 0, 240, 120),
            r"\\server\share",
        );
        let other = crate::fixtures::create_lens(
            &mut app.config.desktop,
            "Other",
            deskspace_core::Rect::new(600, 0, 240, 120),
            "C:/Temp/other",
        );
        app.unavailable_lenses
            .insert(missing, UnavailableReason::Missing);
        app.unavailable_lenses
            .insert(network, UnavailableReason::Network);
        app.unavailable_lenses
            .insert(other, UnavailableReason::Other);

        let mut requested = Vec::new();
        let lens_icons = settings_lens_icons(&app.unavailable_lenses, |reason, size| {
            requested.push((reason, size));
            let alpha = match reason {
                UnavailableReason::Missing => 255,
                UnavailableReason::Network => 128,
                UnavailableReason::Other => 0,
            };
            Some(deskspace_platform::Icon::new(
                1,
                1,
                vec![0, 0, 0, alpha].into_boxed_slice(),
            ))
        });
        assert!(requested.contains(&(UnavailableReason::Missing, SETTINGS_LENS_ICON_SIZE)));
        assert!(requested.contains(&(UnavailableReason::Network, SETTINGS_LENS_ICON_SIZE)));
        assert_eq!(requested.len(), 2, "Other does not request a stock icon");

        let mut session = Session::new(&app.config);
        session.lens_icons = lens_icons;
        session.select_scope(Scope::Space(network), settings::ScopeKind::Lens);

        let preview = app.space_preview(Some(network));
        let form = settings::build_form(
            &app.config,
            &session,
            app.system.dark(),
            app.system.animations(),
            app.store.path(),
            preview,
        );
        assert!(matches!(
            form.nav.scopes[2].icon,
            Some(deskspace_platform::ScopeIcon::Image(_))
        ));
        assert!(matches!(
            form.nav.scopes[3].icon,
            Some(deskspace_platform::ScopeIcon::Image(_))
        ));
        assert_eq!(form.nav.scopes[4].icon, None, "Other keeps kind symbol");
        assert!(matches!(
            form.nav.header.as_ref().and_then(|h| h.icon.as_ref()),
            Some(deskspace_platform::HeaderIcon::Image(_))
        ));
    }
}
