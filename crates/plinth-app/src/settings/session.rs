//! The settings session: Cancel snapshots, staged hotkey text, and what
//! a revert needs to reflow or restyle.

use std::collections::{BTreeMap, HashMap, HashSet};

use plinth_core::source::FolderView;
use plinth_core::typography::Typography;
use plinth_core::{Glyph, Rect};

use super::backup::Restore;
use super::tables::HOTKEY_BINDINGS;
use super::*;

/// A space's customization, its view, and a lens's folder view, snapshotted
/// so Cancel can restore them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceSnapshot {
    pub id: SpaceId,
    pub title: String,
    pub custom: bool,
    pub look: Option<SpaceLook>,
    /// The space's view settings.
    pub view: SpaceView,
    /// The space's tab strip chrome settings.
    pub tabs: TabSettings,
    /// The space's fold open mode and compact folded bar settings.
    pub fold: Option<plinth_core::fold::FoldSettings>,
    pub animations: Option<Animations>,
    /// A lens's folder view; `None` for a normal space.
    pub folder: Option<FolderView>,
    /// The space's own Privacy mode (D34).
    pub privacy: bool,
    /// Whether the space is kept out of screen captures (D34).
    pub exclude_capture: bool,
    /// Whether Quick-hide leaves the space visible (D35).
    pub never_hide: bool,
}

impl SpaceSnapshot {
    pub fn of(space: &Space) -> Self {
        Self {
            id: space.id,
            title: space.title().to_owned(),
            custom: space.custom(),
            look: space.look().cloned(),
            view: space.view().clone(),
            tabs: space.tabs().clone(),
            fold: space.fold(),
            animations: space.animations(),
            folder: space.folder_view().cloned(),
            privacy: space.privacy(),
            exclude_capture: space.exclude_capture(),
            never_hide: space.never_hide(),
        }
    }

    /// The command that puts the space's look back.
    pub fn restore(&self) -> Command {
        Command::SetSpaceLook {
            id: self.id,
            custom: self.custom,
            look: self.look.clone(),
        }
    }

    /// The command that puts the space's view settings back.
    pub fn restore_view(&self) -> Command {
        Command::SetSpaceView {
            id: self.id,
            view: self.view.clone(),
        }
    }

    /// The command that puts the space's tab chrome settings back.
    pub fn restore_tabs(&self) -> Command {
        Command::SetSpaceTabs {
            id: self.id,
            tabs: self.tabs.clone(),
        }
    }

    pub fn restore_animations(&self) -> Command {
        Command::SetSpaceAnimations {
            id: self.id,
            animations: self.animations,
        }
    }

    /// The command that puts the space's fold settings back.
    pub fn restore_fold(&self) -> Command {
        Command::SetSpaceFold {
            id: self.id,
            fold: self.fold,
        }
    }

    /// The commands that put the space's Privacy mode and capture exclusion
    /// back.
    pub fn restore_privacy(&self) -> [Command; 2] {
        [
            Command::SetSpacePrivacy {
                id: self.id,
                on: self.privacy,
            },
            Command::SetSpaceExcludeCapture {
                id: self.id,
                on: self.exclude_capture,
            },
        ]
    }

    /// The command that puts the space's Quick-hide "Never hide" flag back.
    pub fn restore_never_hide(&self) -> Command {
        Command::SetSpaceNeverHide {
            id: self.id,
            on: self.never_hide,
        }
    }

    /// The command that puts a lens's folder view back, if it had one.
    pub fn restore_folder(&self) -> Option<Command> {
        self.folder
            .clone()
            .map(|view| Command::SetLensView { id: self.id, view })
    }

    /// The command that puts a lens's title mode and text back.
    pub fn restore_title(&self) -> Option<Command> {
        let view = self.folder.as_ref()?;
        Some(Command::SetLensTitle {
            id: self.id,
            title: view.title,
            text: self.title.clone(),
        })
    }
}

/// Edits in progress while the settings window is open. Plinth's and All
/// spaces' edits are applied to the live config immediately for preview, and
/// space edits are dispatched at once; `saved_*` is what Cancel restores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub saved_theme: Theme,
    pub saved_window: WindowSettings,
    pub saved_layout: GridSpec,
    pub saved_typography: Typography,
    /// The binding text as typed, per `HOTKEY_BINDINGS`, committed on Apply.
    pub hotkey_texts: [String; HOTKEY_BINDINGS.len()],
    pub hotkey_errors: [Option<String>; HOTKEY_BINDINGS.len()],
    /// A lens filter field's text as typed, by space and field id, so the
    /// form shows it back unchanged; the lens holds the parsed list.
    pub filter_texts: HashMap<(SpaceId, u32), String>,
    /// The theme files found in the themes folder when the window opened,
    /// for the theme page's list.
    pub themes: Vec<ThemeFile>,
    /// Every installed font family, sorted, read when the window opened, for
    /// the Fonts page's family lists.
    pub fonts: Vec<String>,
    /// Each space's icon, as its title bar shows it, filled in before every
    /// form is built; a space whose icon or set is not ready has none.
    pub glyphs: BTreeMap<SpaceId, Glyph>,
    /// Pre-rendered pictures for unavailable lenses (missing folder or
    /// disconnected network location), shown in the scopes pane and header.
    pub lens_icons: BTreeMap<SpaceId, plinth_platform::Icon>,
    /// Lenses whose folder lies under a OneDrive root, synced before each form
    /// build so `Status` appears in Sort by / Group by and `Show sync status`
    /// is enabled on the Folder page only for them.
    pub onedrive_lenses: HashSet<SpaceId>,
    /// Privacy mode for every space, the app's session-only switch (D34),
    /// synced before each form build for All spaces → Privacy.
    pub global_privacy: bool,
    pub dirty: bool,
    /// The scope being edited.
    pub scope: Scope,
    /// The kind of the selected scope, so its page list is known without
    /// looking the space up again.
    pub scope_kind: ScopeKind,
    /// The selected page.
    pub page: Page,
    /// Every space's customization when the window opened or was last
    /// applied, which Cancel restores.
    pub saved_spaces: Vec<SpaceSnapshot>,
    /// Spaces an icon-size preview pinned at the size they had (`TASKS.md`
    /// F15). Cancel lets those still at that size fit their items again.
    pub pinned: Vec<(SpaceId, Rect)>,
    /// The color picker's recent colors as the window opened with them, kept
    /// once an import or reset replaces them, which Cancel then puts back.
    /// A color picked by hand stays in the list after Cancel.
    pub saved_recent_colors: Option<Vec<Color>>,
    /// The settings backup or reset staged since the window opened or was
    /// last applied, if any.
    pub restore: Option<Restore>,
}

/// Every binding's saved text, in `HOTKEY_BINDINGS` order.
fn saved_hotkey_texts(window: &WindowSettings) -> [String; HOTKEY_BINDINGS.len()] {
    std::array::from_fn(|slot| HOTKEY_BINDINGS[slot].text(window).to_string())
}

impl Session {
    /// The theme entry at `choice` in the theme page's list, where 0 is the
    /// prompt.
    pub fn theme_file(&self, choice: usize) -> Option<&ThemeFile> {
        choice
            .checked_sub(1)
            .and_then(|index| self.themes.get(index))
    }

    /// The look of the theme at `choice` in the theme page's list, where 0 is
    /// the prompt.
    pub fn theme_look(&self, choice: usize) -> Option<SpaceLook> {
        self.theme_file(choice).map(|theme| theme.look.clone())
    }

    pub fn new(config: &Config) -> Self {
        Self {
            saved_theme: config.theme.clone(),
            saved_window: config.window.clone(),
            saved_layout: config.desktop.layout,
            saved_typography: config.typography.clone(),
            hotkey_texts: saved_hotkey_texts(&config.window),
            hotkey_errors: Default::default(),
            filter_texts: HashMap::new(),
            themes: Vec::new(),
            fonts: Vec::new(),
            glyphs: BTreeMap::new(),
            lens_icons: BTreeMap::new(),
            onedrive_lenses: HashSet::new(),
            global_privacy: false,
            dirty: false,
            scope: Scope::AllSpaces,
            scope_kind: ScopeKind::AllSpaces,
            page: Page::Theme,
            saved_spaces: snapshot_spaces(config),
            pinned: Vec::new(),
            saved_recent_colors: None,
            restore: None,
        }
    }

    /// Marks the current config as the new baseline after a successful save.
    pub fn commit(&mut self, config: &Config) {
        self.saved_theme = config.theme.clone();
        self.saved_window = config.window.clone();
        self.saved_layout = config.desktop.layout;
        self.saved_typography = config.typography.clone();
        self.saved_spaces = snapshot_spaces(config);
        self.pinned.clear();
        self.hotkey_texts = saved_hotkey_texts(&config.window);
        self.hotkey_errors = Default::default();
        self.saved_recent_colors = None;
        self.restore = None;
        self.dirty = false;
    }

    /// Restores the global settings. Spaces are restored by the app, through
    /// the commands from `SpaceSnapshot::restore`.
    pub fn revert(&self, config: &mut Config) {
        config.theme = self.saved_theme.clone();
        config.window = self.saved_window.clone();
        config.desktop.layout = self.saved_layout;
        config.typography = self.saved_typography.clone();
        if let Some(colors) = &self.saved_recent_colors {
            config.recent_colors = colors.clone();
        }
    }

    /// Swaps the global settings between `config` (the live preview) and
    /// `self` (the committed baseline) in place, without copying `Desktop`'s
    /// spaces or items. Calling it twice restores both sides identically.
    pub fn swap_global(&mut self, config: &mut Config) {
        // A normal save may run during preview. Swap only these overrides,
        // leaving live geometry, items and independently committed edits alone.
        for saved in &mut self.saved_spaces {
            let Some(space) = config.desktop.space(saved.id) else {
                continue;
            };
            let fold = space.fold();
            let animations = space.animations();
            if fold != saved.fold {
                config.desktop.apply(saved.restore_fold(), Rect::default());
                saved.fold = fold;
            }
            if animations != saved.animations {
                config
                    .desktop
                    .apply(saved.restore_animations(), Rect::default());
                saved.animations = animations;
            }
        }
        std::mem::swap(&mut self.saved_theme, &mut config.theme);
        std::mem::swap(&mut self.saved_window, &mut config.window);
        std::mem::swap(&mut self.saved_layout, &mut config.desktop.layout);
        std::mem::swap(&mut self.saved_typography, &mut config.typography);
        if let Some(colors) = self.saved_recent_colors.as_mut() {
            std::mem::swap(colors, &mut config.recent_colors);
        }
    }

    /// Fit takes effect immediately. Cancel must still roll back unrelated
    /// previews, including changes to which columns are shown.
    pub(crate) fn keep_column_widths(&mut self, space: &Space) {
        let Some(saved) = self
            .saved_spaces
            .iter_mut()
            .find(|saved| saved.id == space.id)
        else {
            return;
        };
        saved.view.fitted_name_width = space.view().fitted_name_width;
        for spec in &mut saved.view.columns {
            if let Some(fitted) = space
                .view()
                .columns
                .iter()
                .find(|fitted| fitted.id == spec.id)
            {
                spec.width = fitted.width;
            }
        }
    }

    /// Takes a change made outside the window (the space's context menu,
    /// which commits at once) into the space's Cancel snapshot, so Cancel
    /// does not undo it.
    pub fn resnapshot(&mut self, space: &Space) {
        let snapshot = SpaceSnapshot::of(space);
        match self
            .saved_spaces
            .iter_mut()
            .find(|saved| saved.id == space.id)
        {
            Some(saved) => {
                // Neither behavior is a menu edit. Keep both Cancel baselines.
                *saved = SpaceSnapshot {
                    fold: saved.fold,
                    animations: saved.animations,
                    ..snapshot
                };
            }
            None => self.saved_spaces.push(snapshot),
        }
    }

    /// Switches to `scope` of `kind`. A page the new scope does not list (a
    /// page of Plinth's for a space, a lens's for a normal space) moves
    /// to the first one it lists.
    pub fn select_scope(&mut self, scope: Scope, kind: ScopeKind) {
        self.scope = scope;
        self.scope_kind = kind;
        let listed = listed_pages(kind);
        if !listed.contains(&self.page) {
            self.page = listed.first().copied().unwrap_or(Page::Theme);
        }
    }

    /// Selects `page`, when the scope lists it.
    pub fn select_page(&mut self, page: Page) {
        if listed_pages(self.scope_kind).contains(&page) {
            self.page = page;
        }
    }

    /// Selects the `entry`-th page the categories pane lists for the scope.
    pub fn select_entry(&mut self, entry: usize) {
        if let Some(page) = listed_pages(self.scope_kind).get(entry) {
            self.page = *page;
        }
    }

    /// Forgets a space that no longer exists: its Cancel snapshot is dropped,
    /// and if it was the selected scope, selection moves to All spaces. Called
    /// after a space is deleted from the window, so Cancel cannot resurrect it.
    pub fn forget_space(&mut self, id: SpaceId) {
        if self.scope == Scope::Space(id) {
            self.select_scope(Scope::AllSpaces, ScopeKind::AllSpaces);
        }
        self.onedrive_lenses.remove(&id);
        self.saved_spaces.retain(|snapshot| snapshot.id != id);
    }
}

fn snapshot_spaces(config: &Config) -> Vec<SpaceSnapshot> {
    config
        .desktop
        .spaces()
        .iter()
        .map(SpaceSnapshot::of)
        .collect()
}

/// Whether reverting to `saved` needs the spaces re-flowed rather than just
/// restyled: the grid, the icon size that scales it, or Explorer matching,
/// which imports the desktop's own icon size and item spacing.
pub fn needs_relayout(saved: &Session, config: &Config) -> bool {
    saved.saved_layout != config.desktop.layout
        || saved.saved_theme.icon_size != config.theme.icon_size
        || saved.saved_theme.preset != config.theme.preset
}

/// Whether reverting to `saved` needs the spaces restyled: their theme, or
/// what Privacy mode hides in them. `ui_mode` is excluded: it only affects
/// Plinth's own chrome (the settings window and menus), which the app
/// updates separately, so a change to it alone must not repaint the spaces.
pub fn needs_restyle(saved: &Session, config: &Config) -> bool {
    let mut saved_theme = saved.saved_theme.clone();
    saved_theme.ui_mode = config.theme.ui_mode;
    saved_theme != config.theme
        || saved.saved_window.privacy != config.window.privacy
        || saved.saved_window.new_space_fold != config.window.new_space_fold
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{apply, create_lens, create_space};
    use plinth_core::Rect;
    use std::path::Path;

    fn setup() -> (Config, Session) {
        let config = Config::new();
        let session = Session::new(&config);
        (config, session)
    }

    #[test]
    fn cancel_puts_the_fonts_back_and_apply_keeps_them() {
        use plinth_core::typography::{Font, Role};

        let (mut config, mut session) = setup();
        config
            .typography
            .set(Role::SpaceTitle, Font::new("Arial", 18.0, 700));
        let edited = config.typography.clone();
        session.revert(&mut config);
        assert_eq!(config.typography, Typography::default(), "Cancel");

        config.typography = edited.clone();
        session.commit(&config);
        session.revert(&mut config);
        assert_eq!(config.typography, edited, "Cancel after Apply");
    }

    fn config_with_space(title: &str) -> (Config, SpaceId) {
        let mut config = Config::new();
        let id = create_space(&mut config.desktop, title, Rect::new(0, 0, 200, 200));
        (config, id)
    }

    #[test]
    fn needs_relayout_tracks_grid_affecting_settings() {
        let (config, session) = setup();
        assert!(!needs_relayout(&session, &config));

        let mut preset = config.clone();
        preset.theme.preset = Preset::Custom;
        assert!(needs_relayout(&session, &preset));

        let mut icon_size = config.clone();
        icon_size.theme.icon_size = icon_size.theme.icon_size.wrapping_add(10);
        assert!(needs_relayout(&session, &icon_size));

        let mut gap = config.clone();
        gap.desktop.layout.gap = gap.desktop.layout.gap.wrapping_add(1);
        assert!(needs_relayout(&session, &gap));

        let mut restyled = config.clone();
        restyled.theme.tint_opacity = restyled.theme.tint_opacity.wrapping_add(1);
        assert!(!needs_relayout(&session, &restyled));
    }

    #[test]
    fn needs_restyle_ignores_ui_mode() {
        let (config, session) = setup();

        let mut ui_mode = config.clone();
        ui_mode.theme.ui_mode = ThemeMode::Dark;
        assert!(
            !needs_restyle(&session, &ui_mode),
            "a chrome-only change must not repaint the spaces"
        );

        let mut restyled = config.clone();
        restyled.theme.tint_opacity = restyled.theme.tint_opacity.wrapping_add(1);
        assert!(needs_restyle(&session, &restyled));
    }

    #[test]
    fn needs_restyle_when_privacy_mode_would_hide_something_else() {
        let (config, session) = setup();
        let mut titles = config.clone();
        titles.window.privacy.hide_titles = true;
        assert!(needs_restyle(&session, &titles), "the titles mask again");
    }

    #[test]
    fn cancel_restores_the_saved_grid() {
        let (mut config, mut session) = setup();
        apply_field(
            &mut config,
            &mut session,
            field::GRID_GAP,
            FieldValue::Slider(0),
            true,
        );
        assert_ne!(config.desktop.layout, Config::new().desktop.layout);
        session.revert(&mut config);
        assert_eq!(config.desktop.layout, Config::new().desktop.layout);
    }

    #[test]
    fn apply_forgets_the_spaces_a_preview_pinned() {
        let (config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.pinned.push((id, Rect::new(0, 0, 200, 150)));
        session.commit(&config);
        assert!(session.pinned.is_empty());
    }

    #[test]
    fn snapshots_restore_and_follow_menu_changes() {
        let (mut config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        assert_eq!(
            session.saved_spaces[0].restore(),
            Command::SetSpaceLook {
                id,
                custom: false,
                look: None
            }
        );
        apply(
            &mut config.desktop,
            Command::SetSpaceLook {
                id,
                custom: true,
                look: Some(SpaceLook::default()),
            },
        );
        session.resnapshot(config.desktop.space(id).unwrap());
        assert!(session.saved_spaces[0].custom);
        assert_eq!(session.saved_spaces.len(), 1);
    }

    #[test]
    fn a_snapshot_restores_the_view() {
        let (mut config, id) = config_with_space("Work");
        let session = Session::new(&config);
        let snapshot = session.saved_spaces[0].clone();
        assert_eq!(snapshot.view, SpaceView::default());
        let view = SpaceView {
            mode: ViewMode::LargeIcons,
            status_bar: true,
            ..SpaceView::default()
        };
        apply(
            &mut config.desktop,
            Command::SetSpaceView {
                id,
                view: view.clone(),
            },
        );
        assert_eq!(*config.desktop.space(id).unwrap().view(), view);
        apply(&mut config.desktop, snapshot.restore_view());
        assert_eq!(
            *config.desktop.space(id).unwrap().view(),
            SpaceView::default()
        );
    }

    #[test]
    fn a_lens_snapshot_restores_its_view() {
        let mut config = Config::new();
        let lens = create_lens(
            &mut config.desktop,
            "Downloads",
            Rect::new(0, 0, 200, 200),
            "C:/Temp/lens-test",
        );
        let session = Session::new(&config);
        let snapshot = session
            .saved_spaces
            .iter()
            .find(|snapshot| snapshot.id == lens)
            .unwrap()
            .clone();
        assert!(!snapshot.folder.as_ref().unwrap().show_hidden);

        let mut view = snapshot.folder.clone().unwrap();
        view.show_hidden = true;
        apply(&mut config.desktop, Command::SetLensView { id: lens, view });
        assert!(
            config
                .desktop
                .space(lens)
                .unwrap()
                .folder_view()
                .unwrap()
                .show_hidden
        );

        apply(&mut config.desktop, snapshot.restore_folder().unwrap());
        assert!(
            !config
                .desktop
                .space(lens)
                .unwrap()
                .folder_view()
                .unwrap()
                .show_hidden
        );
    }

    #[test]
    fn a_lens_snapshot_restores_its_title() {
        let mut config = Config::new();
        let lens = create_lens(
            &mut config.desktop,
            "Downloads",
            Rect::new(0, 0, 200, 200),
            "C:/Temp/lens-test",
        );
        let session = Session::new(&config);
        let snapshot = session
            .saved_spaces
            .iter()
            .find(|snapshot| snapshot.id == lens)
            .unwrap()
            .clone();
        assert_eq!(snapshot.title, "Downloads");

        apply(
            &mut config.desktop,
            Command::SetLensTitle {
                id: lens,
                title: LensTitle::Custom,
                text: "Mine".into(),
            },
        );
        assert_eq!(config.desktop.space(lens).unwrap().title(), "Mine");

        apply(&mut config.desktop, snapshot.restore_title().unwrap());
        let space = config.desktop.space(lens).unwrap();
        assert_eq!(space.title(), "Downloads");
        assert_eq!(space.folder_view().unwrap().title, LensTitle::FolderName);
    }

    #[test]
    fn a_menu_folder_change_is_kept_in_the_snapshot() {
        let mut config = Config::new();
        let lens = create_lens(
            &mut config.desktop,
            "Downloads",
            Rect::new(0, 0, 200, 200),
            "C:/Temp/lens-old",
        );
        let mut session = Session::new(&config);
        let old = session
            .saved_spaces
            .iter()
            .find(|snapshot| snapshot.id == lens)
            .unwrap()
            .clone();

        apply(
            &mut config.desktop,
            Command::SetLensFolder {
                id: lens,
                path: "C:/Temp/lens-new".into(),
                title: "Downloads".into(),
            },
        );
        session.resnapshot(config.desktop.space(lens).unwrap());
        let kept = session
            .saved_spaces
            .iter()
            .find(|snapshot| snapshot.id == lens)
            .unwrap();
        assert_eq!(
            kept.folder.as_ref().unwrap().path.as_path(),
            Path::new("C:/Temp/lens-new")
        );
        assert_eq!(
            old.folder.as_ref().unwrap().path.as_path(),
            Path::new("C:/Temp/lens-old"),
            "the snapshot taken at open had the old path"
        );
    }

    #[test]
    fn forgetting_a_deleted_space_moves_to_all_spaces() {
        let (config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        assert_eq!(session.saved_spaces.len(), 1);
        session.forget_space(id);
        assert_eq!(session.scope, Scope::AllSpaces);
        assert_eq!(session.page, Page::Theme, "View is a space's");
        assert!(session.saved_spaces.is_empty());
    }

    #[test]
    fn a_page_is_selected_only_where_the_scope_lists_it() {
        let (mut config, mut session) = setup();
        let lens = create_lens(
            &mut config.desktop,
            "Lens",
            Rect::new(0, 0, 200, 200),
            r"C:\Temp",
        );
        let space = create_space(&mut config.desktop, "Space", Rect::new(300, 0, 200, 200));
        let scope = Scope::Space(space);
        session.select_scope(scope, scope.kind(&config));
        let before = session.page;
        session.select_page(Page::Folder);
        assert_eq!(session.page, before, "a normal space has no Folder page");
        let scope = Scope::Space(lens);
        session.select_scope(scope, scope.kind(&config));
        session.select_page(Page::Folder);
        assert_eq!(session.page, Page::Folder);
    }

    #[test]
    fn swap_global_swaps_committed_fields_and_round_trips() {
        use plinth_core::Backdrop;
        use plinth_core::typography::{Font, Role};

        let (mut config, space_id) = config_with_space("Work");
        config.recent_colors = vec![Color::rgb(1, 1, 1)];
        let original_spaces = config.desktop.spaces().to_vec();
        let original_config = config.clone();

        let mut session = Session::new(&config);
        config.theme.backdrop = Backdrop::Solid;
        config.window.take_over_desktop = !original_config.window.take_over_desktop;
        config.desktop.layout.gap = 20;
        config
            .typography
            .set(Role::SpaceTitle, Font::new("Arial", 18.0, 700));
        config.recent_colors = vec![Color::rgb(2, 2, 2)];

        let preview_theme = config.theme.clone();
        let preview_window = config.window.clone();
        let preview_layout = config.desktop.layout;
        let preview_typography = config.typography.clone();

        // With `saved_recent_colors` unset (manual color pick), recent_colors
        // stays untouched on `config`.
        session.swap_global(&mut config);
        assert_eq!(config.theme, original_config.theme);
        assert_eq!(config.window, original_config.window);
        assert_eq!(config.desktop.layout, original_config.desktop.layout);
        assert_eq!(config.typography, original_config.typography);
        assert_eq!(config.recent_colors, [Color::rgb(2, 2, 2)]);
        assert_eq!(config.desktop.spaces(), original_spaces.as_slice());
        assert_eq!(session.saved_theme, preview_theme);
        assert_eq!(session.saved_window, preview_window);
        assert_eq!(session.saved_layout, preview_layout);
        assert_eq!(session.saved_typography, preview_typography);

        session.swap_global(&mut config);
        assert_eq!(config.theme, preview_theme);
        assert_eq!(config.window, preview_window);
        assert_eq!(config.desktop.layout, preview_layout);
        assert_eq!(config.typography, preview_typography);
        assert_eq!(session.saved_theme, original_config.theme);
        assert_eq!(session.saved_window, original_config.window);

        // With `saved_recent_colors` set (staged import/reset), recent_colors
        // swaps too.
        session.saved_recent_colors = Some(vec![Color::rgb(1, 1, 1)]);
        config.recent_colors = vec![Color::rgb(9, 9, 9)];
        session.swap_global(&mut config);
        assert_eq!(config.recent_colors, [Color::rgb(1, 1, 1)]);
        assert_eq!(
            session.saved_recent_colors.as_deref(),
            Some(&[Color::rgb(9, 9, 9)][..])
        );
        session.swap_global(&mut config);
        assert_eq!(config.recent_colors, [Color::rgb(9, 9, 9)]);
        assert_eq!(config.desktop.space(space_id).unwrap().title(), "Work");
    }
}
