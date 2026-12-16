//! `App` settings session: the settings window, its edits, and previews.

mod apply_cancel;

#[cfg(test)]
pub(super) use apply_cancel::FakeApplyHost;
pub(super) use apply_cancel::{ApplyHost, PostApply};

use std::path::PathBuf;

use plinth_config::{ConfigStore, PackKind, ThemeFile, WindowSettings};
use plinth_core::geometry::Point;
use plinth_core::{Command, ItemKind, Space, SpaceId, UnavailableReason};
use plinth_platform::{
    FieldValue, IconUser, PreviewItem, SettingsEvent, SpacePreview, ThumbnailMode, Ui,
    windows_build,
};

use crate::scene::item_label;
use crate::settings::{self, ButtonAction, FieldEffect, Page, Scope, Session};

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

/// The settings window's file filters for saving and loading a theme file.
const THEME_SAVE_FILTER: &[(&str, &str)] = &[("Plinth theme", "*.plinth-theme.toml")];
const THEME_OPEN_FILTER: &[(&str, &str)] =
    &[("Plinth theme", "*.plinth-theme.toml;*.deskspace-theme.toml")];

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

    pub(super) fn session(&self) -> Option<&Session> {
        self.session.as_ref()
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
    mut load: impl FnMut(UnavailableReason, i32) -> Option<plinth_platform::Icon>,
) -> std::collections::BTreeMap<SpaceId, plinth_platform::Icon> {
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
    /// The committed `WindowSettings` in force: the session's saved baseline
    /// while Settings is open, otherwise `self.config.window`. Use this for
    /// pending preferences and background callbacks or timers so an unapplied
    /// draft never takes effect before Apply.
    pub(super) fn committed_window(&self) -> &WindowSettings {
        self.settings_ui
            .session()
            .map_or(&self.config.window, |session| &session.saved_window)
    }

    /// Updates a committed `WindowSettings` field (such as update bookkeeping
    /// or icon-download consent) in both the live config and an open session's
    /// saved baseline so ordinary saves, Cancel, and Apply all preserve it.
    pub(super) fn update_committed_window(&mut self, mut edit: impl FnMut(&mut WindowSettings)) {
        edit(&mut self.config.window);
        if let Some(session) = self.settings_ui.session_mut() {
            edit(&mut session.saved_window);
        }
    }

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

    fn settings_form(&mut self) -> Option<plinth_platform::SettingsForm> {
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
            session.themes = Self::theme_list(&self.store);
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
                let old_fold = self.config.window.new_space_fold;
                let effect = settings::apply_field(
                    &mut self.config,
                    session,
                    field,
                    value,
                    self.system.dark(),
                );
                if old_fold != self.config.window.new_space_fold {
                    self.arm_fold_timer(ui, std::time::Instant::now());
                }
                if effect == FieldEffect::Appearance {
                    ui.set_ui_dark(self.ui_dark());
                    self.schedule_preview(ui, Preview::restyle_all());
                } else if effect == FieldEffect::Layout {
                    self.schedule_preview(ui, Preview::relayout_all());
                } else if effect == FieldEffect::Look {
                    self.sync_typography(ui);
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
                let command = settings::toggle_override(&self.config, session);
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
            SettingsEvent::ScopeChanged { scope, target } => {
                let scope = settings::scope_at(&self.config, scope);
                if let Some(previous) = session.scope.space() {
                    self.icons
                        .forget_user(IconUser::SettingsPreview(previous.0));
                }
                session.select_scope(scope, scope.kind(&self.config));
                if let Some((page, _)) = target
                    && let Some(page) = Page::ALL.get(page)
                {
                    session.select_page(*page);
                }
                self.refresh_settings(ui);
                if let Some((_, field)) = target {
                    ui.focus_settings_field(field);
                }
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
                self.sync_typography(ui);
                self.restyle_all(ui);
                self.relayout_all(ui);
                self.refresh_settings(ui);
            }
            (ButtonAction::SaveTheme, _) => self.save_theme(ui),
            (ButtonAction::LoadTheme, _) => self.load_theme(ui),
            (ButtonAction::FitToContents, Some(id)) => {
                self.fit_space_to_contents(ui, id);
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
            let never_hide_changed = matches!(&command, Command::SetSpaceNeverHide { .. });
            if self.dispatch(command, self.space_center(id)).is_applied() {
                if view_changed && self.config.desktop.space(id).is_some_and(Space::is_lens) {
                    // A lens's worker sorts its list, so it needs the new
                    // rule.
                    self.sync_watches(ui);
                }
                if fold_changed {
                    self.record_fold_activity(ui, id);
                }
                if never_hide_changed {
                    self.sync_quick_hide_visibility(ui);
                }
                match effect {
                    FieldEffect::Layout => self.schedule_preview(ui, Preview::relayout(id)),
                    FieldEffect::Look => self.schedule_preview(ui, Preview::look(id)),
                    FieldEffect::Lens => self.sync_watches(ui),
                    FieldEffect::Pending => {}
                    _ => self.schedule_preview(ui, Preview::restyle(id)),
                }
            }
        }
        self.refresh_settings(ui);
    }

    fn theme_list(store: &ConfigStore) -> Vec<ThemeFile> {
        let mut themes = ThemeFile::builtins();
        themes.extend(ThemeFile::list(&store.pack_dir(PackKind::Theme)));
        themes
    }

    pub(super) fn pack_dialog_dir(&self, kind: PackKind) -> Option<PathBuf> {
        match self.store.ensure_pack_dir(kind) {
            Ok(dir) => Some(dir),
            Err(error) => {
                tracing::warn!(%error, kind = kind.noun(), "could not prepare pack folder");
                let dir = self.store.pack_dir(kind);
                dir.is_dir().then_some(dir)
            }
        }
    }

    fn reload_session_themes(&mut self) {
        if let Some(session) = self.settings_ui.session.as_mut() {
            session.themes = Self::theme_list(&self.store);
        }
    }

    /// Writes the selected scope's look to a theme file. The theme's name is
    /// the file's, and the folder defaults to `PackKind::Theme`'s pack folder
    /// (`themes` beside the configuration).
    fn save_theme(&mut self, ui: &mut Ui) {
        let dir = self.pack_dialog_dir(PackKind::Theme);
        let Some(chosen) = ui.pick_save_path(
            "Save theme",
            "theme.plinth-theme.toml",
            THEME_SAVE_FILTER,
            dir.as_deref(),
        ) else {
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
            Ok(()) => {
                tracing::info!(path = %path.display(), "saved a theme");
                self.reload_session_themes();
                self.refresh_settings(ui);
            }
            Err(error) => ui.alert("Plinth could not save the theme", &error.to_string()),
        }
    }

    /// Opens a theme file and previews its look on the selected scope.
    fn load_theme(&mut self, ui: &mut Ui) {
        let dir = self.pack_dialog_dir(PackKind::Theme);
        let Some(path) = ui.pick_file("Load theme", THEME_OPEN_FILTER, dir.as_deref()) else {
            return;
        };
        match ThemeFile::load(&path) {
            Ok(theme) => {
                self.reload_session_themes();
                self.use_theme_file(ui, theme);
            }
            Err(error) => ui.alert("Plinth could not load the theme", &error.to_string()),
        }
    }

    /// Previews `theme` on the selected scope as any other settings edit, so
    /// Cancel puts the previous look, fonts, animations, and defaults back.
    fn use_theme_file(&mut self, ui: &mut Ui, theme: ThemeFile) {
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
                    Some(session) => settings::apply_space_theme(&self.config, session, theme.look),
                    None => None,
                };
                self.apply_space_setting(ui, command);
            }
            None => self.stage_theme_file(ui, &theme),
        }
    }

    /// Dispatches a space command from the settings window (the banner's
    /// button, "Copy from All spaces") and shows its result.
    fn apply_space_setting(&mut self, ui: &mut Ui, command: Option<Command>) {
        let id = match &command {
            Some(
                Command::CustomizeSpace { id, .. }
                | Command::SetSpaceLook { id, .. }
                | Command::SetSpaceFold { id, .. }
                | Command::SetSpaceAnimations { id, .. },
            ) => *id,
            _ => return self.refresh_settings(ui),
        };
        // Not `commit`: a new look needs a restyle and re-flow, not a repaint.
        if let Some(command) = command
            && self.dispatch(command, self.space_center(id)).is_applied()
        {
            self.restyle_space(ui, id);
            self.reflow_space(ui, id);
            self.arm_fold_timer(ui, std::time::Instant::now());
        }
        self.refresh_settings(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use plinth_config::{Config, ConfigStore};

    fn app() -> App {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        App::new(Config::new(), store, false)
    }

    #[test]
    fn a_header_rename_commits_only_a_new_name() {
        let mut app = app();
        let space = crate::fixtures::create_space(
            &mut app.config.desktop,
            "Work",
            plinth_core::Rect::new(0, 0, 240, 120),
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
            plinth_core::Rect::new(0, 0, 240, 120),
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
            plinth_core::Rect::new(0, 0, 240, 120),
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
            plinth_core::Rect::new(0, 0, 240, 120),
            "C:/Temp/missing",
        );
        let network = crate::fixtures::create_lens(
            &mut app.config.desktop,
            "Share",
            plinth_core::Rect::new(300, 0, 240, 120),
            r"\\server\share",
        );
        let other = crate::fixtures::create_lens(
            &mut app.config.desktop,
            "Other",
            plinth_core::Rect::new(600, 0, 240, 120),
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
            Some(plinth_platform::Icon::new(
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
            Some(plinth_platform::ScopeIcon::Image(_))
        ));
        assert!(matches!(
            form.nav.scopes[3].icon,
            Some(plinth_platform::ScopeIcon::Image(_))
        ));
        assert_eq!(form.nav.scopes[4].icon, None, "Other keeps kind symbol");
        assert!(matches!(
            form.nav.header.as_ref().and_then(|h| h.icon.as_ref()),
            Some(plinth_platform::HeaderIcon::Image(_))
        ));
    }

    fn scratch(test: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "plinth-settings-session-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn pack_dialog_dir_creates_theme_and_backup_folders_beside_config() {
        let root = scratch("pack-dir");
        let store = ConfigStore::with_path(root.join("plinth.toml"));
        let app = App::new(Config::new(), store, false);

        let themes = app.pack_dialog_dir(PackKind::Theme).unwrap();
        let backups = app.pack_dialog_dir(PackKind::Settings).unwrap();
        assert_eq!(themes, root.join("themes"));
        assert_eq!(backups, root.join("backups"));
        assert!(themes.is_dir());
        assert!(backups.is_dir());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn saving_a_theme_refreshes_session_themes_and_the_settings_dropdown() {
        let root = scratch("refresh-themes");
        let store = ConfigStore::with_path(root.join("plinth.toml"));
        let mut app = App::new(Config::new(), store, false);
        let mut session = Session::new(&app.config);
        session.themes = App::theme_list(&app.store);
        app.settings_ui.set_windowless(Some(session));

        let themes_dir = app.pack_dialog_dir(PackKind::Theme).unwrap();
        let mut look = settings::look_to_save(&app.config, None).unwrap();
        look.gap = 19;
        app.config.desktop.layout.gap = 19;
        ThemeFile::new("Saved Sunset", look)
            .save(&themes_dir.join("saved-sunset.plinth-theme.toml"))
            .unwrap();

        app.reload_session_themes();

        let preview = app.space_preview(None);
        let session = app.settings_ui.session().unwrap();
        assert!(
            session
                .themes
                .iter()
                .any(|theme| theme.header.name == "Saved Sunset")
        );
        let form = settings::build_form(
            &app.config,
            session,
            app.system.dark(),
            app.system.animations(),
            app.store.path(),
            preview,
        );
        let theme_page = form
            .pages
            .iter()
            .find(|page| page.title == "Theme & colors")
            .expect("Theme & colors page");
        let theme_field = theme_page
            .fields
            .iter()
            .find(|field| field.id == settings::field::THEMES)
            .expect("Theme field");
        assert!(matches!(
            &theme_field.kind,
            plinth_platform::FieldKind::Choice { options, selected }
                if options.iter().any(|opt| opt == "Saved Sunset")
                    && options[*selected] == "Saved Sunset"
        ));
        let _ = std::fs::remove_dir_all(&root);
    }
}
