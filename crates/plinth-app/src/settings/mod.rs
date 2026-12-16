//! The settings window's content and how edits map onto the configuration.
//! Pure functions over `Config`, so the form logic is testable without Win32.
//!
//! The window has three panes: the scopes (Plinth itself, then All spaces
//! with each space indented under it), the pages of the selected scope, and
//! the page itself. Plinth's and All spaces' edits write the config
//! directly, as a live preview. A space follows All spaces until it is
//! customized; its edits then become `Command`s the app dispatches, so
//! `Desktop` is only changed through them.

mod apply;
mod backup;
mod config_pages;
mod fold_fields;
mod fonts;
mod ids;
mod look_pages;
mod nav_groups;
mod pages;
mod session;
mod setting;
mod tables;
mod view_fields;

#[cfg(test)]
pub use apply::customize_space;
pub use apply::{
    apply_animation_edit, apply_field, apply_shadow_edit, apply_space_theme, apply_theme_file,
    copy_shared_look, look_to_save, reset_appearance, space_edit, toggle_override,
};
pub use backup::{
    Restore, backup_to_export, keep_system_settings, restored_system_changes, stage_backup,
    stage_script_import,
};
pub use fonts::reset_fonts;
pub use ids::field;
pub use nav_groups::{Page, listed_pages};
pub use session::{Session, SpaceSnapshot, needs_relayout, needs_restyle};
pub use tables::{
    AnimationCard, DETAILS_COLUMNS, EDGES, GROUP_NONE, HOTKEY_BINDINGS, HotkeyAction,
    NAME_MIN_WIDTH, SORT_KEYS, STARTUP_ORDERS, STATUS_BUTTONS, VIEW_MODES, shown_details_columns,
    sort_keys, view_for_digit, windows_animation_settings_uri,
};

use std::path::Path;

use plinth_config::{
    Config, IconDownloads, NEW_SPACE_SIZE_RANGE, NewSpaceIcon, ThemeFile, WindowSettings,
};
use plinth_core::animation::{
    Animations, DETAIL_RANGE, DURATION_MS_RANGE, Edge, Effect as AnimationEffect, EffectChoice,
    EffectOption, Kind, STAGGER_MS_RANGE, StartupOrder,
};
use plinth_core::fold::{FoldAnchor, FoldOpenMode};
use plinth_core::layout::{GAP_RANGE, SNAP_RANGE};
use plinth_core::theme::{
    BORDER_OPACITY_RANGE, BORDER_WIDTH_RANGE, ICON_SIZE_RANGE, LABEL_SIZE_RANGE,
    OVERLAY_SIZE_DEFAULT, OVERLAY_SIZE_RANGE, SCROLL_BAR_OPACITY_RANGE, SHADOW_OPACITY_RANGE,
    SHADOW_SIZE_RANGE, TINT_OPACITY_RANGE, TITLE_SHADING_RANGE, corner,
};
use plinth_core::{
    Backdrop, BorderSource, Color, Column, Command, Extensions, FoldButtonVisibility, GridSpec,
    GroupBy, LabelShadow, LensTitle, Paginate, Palette, Preset, ScrollBarColor, ScrollBarShape,
    ScrollBarWidth, SortKey, Space, SpaceId, SpaceLook, SpaceView, TAB_SIZE_RANGE, TabOrientation,
    TabSettings, Theme, ThemeMode, Thumbnails, ViewMode,
};
use plinth_platform::{
    ColumnAlign, Field, FieldValue, HeaderIcon, ScopeIcon, SettingsBanner, SettingsButton,
    SettingsForm, SettingsHeader, SettingsNav, SettingsNavEntry, SettingsNavGroup, SettingsPage,
    SettingsScope, SliderMark, SpacePreview,
};

use config_pages::{
    about_page, animations_page, desktop_page, general_page, hotkeys_page, new_lenses_page,
    new_spaces_page,
};
use look_pages::LookView;
use pages::{folder_page, items_page, tabs_page, view_page};

fn index_of<T: PartialEq + Copy>(table: &[(T, &str)], value: T) -> usize {
    table
        .iter()
        .position(|(entry, _)| *entry == value)
        .unwrap_or(0)
}

fn labels<T>(table: &[(T, &'static str)]) -> Vec<&'static str> {
    table.iter().map(|(_, label)| *label).collect()
}

/// What the settings window edits: a row of its scopes pane.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scope {
    /// Plinth itself.
    App,
    /// What every space that is not customized follows, and what a new one
    /// starts with.
    #[default]
    AllSpaces,
    /// One space or lens.
    Space(SpaceId),
}

impl Scope {
    /// The space it edits, if it edits one.
    pub fn space(self) -> Option<SpaceId> {
        match self {
            Self::App | Self::AllSpaces => None,
            Self::Space(id) => Some(id),
        }
    }

    /// What it is in `config`; a space that is gone counts as All spaces.
    pub fn kind(self, config: &Config) -> ScopeKind {
        match self {
            Self::App => ScopeKind::App,
            Self::AllSpaces => ScopeKind::AllSpaces,
            Self::Space(id) => config
                .desktop
                .space(id)
                .map_or(ScopeKind::AllSpaces, ScopeKind::of),
        }
    }
}

/// The space the session edits, if it edits one that still exists.
fn scope_space<'a>(config: &'a Config, session: &Session) -> Option<&'a Space> {
    session
        .scope
        .space()
        .and_then(|id| config.desktop.space(id))
}

/// The names of the scopes pane's first two rows.
const APP_SCOPE: &str = "Plinth";
const ALL_SPACES_SCOPE: &str = "All spaces";

/// The scopes pane's rows before the spaces: Plinth, then All spaces.
const FIRST_SPACE: usize = 2;

/// The scope index (in the scopes pane) of the session's scope.
pub fn scope_index(config: &Config, session: &Session) -> usize {
    match session.scope {
        Scope::App => 0,
        Scope::AllSpaces => 1,
        Scope::Space(id) => config
            .desktop
            .spaces()
            .iter()
            .position(|space| space.id == id)
            .map_or(1, |index| index + FIRST_SPACE),
    }
}

/// The scope at `index` in the scopes pane; All spaces for an index past the
/// spaces.
pub fn scope_at(config: &Config, index: usize) -> Scope {
    if index == 0 {
        return Scope::App;
    }
    index
        .checked_sub(FIRST_SPACE)
        .and_then(|index| config.desktop.spaces().get(index))
        .map_or(Scope::AllSpaces, |space| Scope::Space(space.id))
}

/// The kind of thing a settings scope edits. The scopes pane draws each
/// kind's glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeKind {
    App,
    AllSpaces,
    Space,
    Lens,
}

impl ScopeKind {
    /// The kind of `space`.
    pub fn of(space: &Space) -> Self {
        if space.is_lens() {
            Self::Lens
        } else {
            Self::Space
        }
    }

    /// The glyph drawn before the scope's label. These code points are in
    /// both Segoe Fluent Icons and Segoe MDL2 Assets.
    pub fn glyph(self) -> char {
        match self {
            // "Settings" (MDL2 calls it "Setting").
            Self::App => '\u{E713}',
            // "MapLayers".
            Self::AllSpaces => '\u{E81E}',
            // "GridView".
            Self::Space => '\u{F0E2}',
            // "Folder".
            Self::Lens => '\u{E8B7}',
        }
    }
}

/// The opaque colors a settings preview draws a space with: the tint over a
/// stand-in for the backdrop (Windows 11's dark or light base), and the title
/// shading over that. The blur cannot be shown, so this is an approximation.
pub fn space_preview_colors(palette: &Palette) -> (Color, Color, Color) {
    let base = if palette.dark {
        Color::rgb(0x20, 0x20, 0x20)
    } else {
        Color::rgb(0xF3, 0xF3, 0xF3)
    };
    let fill = over(base, palette.tint);
    let title = over(fill, palette.title_fill);
    (fill, title, palette.title_text.with_alpha(255))
}

/// `top` composited over the opaque `base` by `top`'s alpha.
fn over(base: Color, top: Color) -> Color {
    let alpha = u32::from(top.a);
    let mix =
        |b: u8, t: u8| ((u32::from(b) * (255 - alpha) + u32::from(t) * alpha + 127) / 255) as u8;
    Color::rgb(mix(base.r, top.r), mix(base.g, top.g), mix(base.b, top.b))
}

/// The header's "Delete space" tooltip.
const DELETE_TIP: &str = "Takes effect right away. Cancel does not bring the space back.";

/// What the banner above `page` says it applies to in a scope of `kind`; on a
/// space's look pages, whether the space follows All spaces, with the button
/// that changes it.
fn banner(page: Page, kind: ScopeKind, space: Option<&Space>) -> SettingsBanner {
    if let Some(space) = space
        && (Page::LOOK.contains(&page) || matches!(page, Page::SpaceFolding | Page::Animations))
    {
        let (custom, own) = match page {
            Page::SpaceFolding => (
                space.fold().is_some(),
                "This space has its own folding settings.",
            ),
            Page::Animations => (
                space.animations().is_some(),
                "This space has its own animation effects.",
            ),
            _ => (space.custom(), "This space has its own look."),
        };
        let (text, label) = if custom {
            (own, "Follow All spaces")
        } else {
            ("This space follows All spaces.", "Customize")
        };
        return SettingsBanner {
            text: text.into(),
            button: Some(SettingsButton {
                label: label.into(),
            }),
        };
    }
    let text = match (kind, page) {
        (_, Page::NewSpaces) => "New spaces start with these. Existing spaces keep theirs.",
        (_, Page::NewLenses) => "New lenses start with these. Existing lenses keep theirs.",
        (_, Page::Fonts) => "Every space uses these fonts.",
        (_, Page::Animations | Page::Folding) => {
            "Applies unless a space or lens has its own settings."
        }
        (_, Page::Moving | Page::Zoom | Page::Privacy | Page::SpaceIcons) => {
            "Applies to all spaces and lenses."
        }
        (ScopeKind::App, _) => "These settings are for Plinth itself.",
        (ScopeKind::AllSpaces, _) => "Spaces follow this look unless you customize them.",
        (ScopeKind::Space, _) => "These settings are for this space only.",
        (ScopeKind::Lens, _) => "These settings are for this lens only.",
    };
    SettingsBanner {
        text: text.into(),
        button: None,
    }
}

/// Builds the settings form. `preview` is what the Items page shows for the
/// selected space and whether its folder is available (every page is built
/// for every scope, so the form keeps its shape; `nav_groups` says which each
/// lists).
pub fn build_form(
    config: &Config,
    session: &Session,
    system_dark: bool,
    system_animations: bool,
    config_path: &Path,
    preview: SpacePreview,
) -> SettingsForm {
    let space = scope_space(config, session);
    let kind = session.scope.kind(config);
    let lens_unavailable = preview.unavailable;
    let shared = &config.theme;
    // A space shows what it is drawn with: its own look while customized,
    // else the shared values, greyed until it is.
    let shown_look = space
        .and_then(Space::active_look)
        .cloned()
        .unwrap_or_else(|| {
            SpaceLook::from_global_with_typography(
                shared,
                &config.desktop.layout,
                &config.typography,
            )
        });
    let env = setting::Env {
        system_dark,
        system_animations,
    };
    let look = LookView {
        look: &shown_look,
        themes: &session.themes,
        env,
        for_space: space.is_some(),
        editable: space.is_none_or(Space::custom),
    };
    let is_onedrive = space.is_some_and(|space| session.onedrive_lenses.contains(&space.id));
    let pages: Vec<SettingsPage> = Page::ALL
        .into_iter()
        .map(|page| match page {
            Page::Theme => look.theme_page(),
            Page::Background => look.background_page(),
            Page::Border => look.border_page(),
            Page::Icons => look.icons_page(),
            Page::Fonts => fonts::font_page(config, &session.fonts),
            Page::NewSpaces => new_spaces_page(config, &env),
            Page::NewLenses => new_lenses_page(config, &env),
            Page::General => general_page(config, &env),
            Page::Backup => config_pages::backup_page(),
            Page::Moving => config_pages::moving_page(config, &env),
            Page::Zoom => config_pages::zoom_page(config, &env),
            Page::SpaceIcons => config_pages::space_icons_page(config, &env),
            Page::Privacy => config_pages::privacy_page(config, session.global_privacy, &env),
            Page::SpacePrivacy => pages::space_privacy_page(space, &env),
            Page::Folding | Page::SpaceFolding => {
                fold_fields::folding_page(config, space, page == Page::SpaceFolding, &env)
            }
            Page::Desktop => desktop_page(config, &env),
            Page::Animations => {
                let own = space.and_then(Space::animations);
                let mut shown = own.unwrap_or(config.window.animations);
                shown.startup = config.window.animations.startup;
                shown.stagger_ms = config.window.animations.stagger_ms;
                let mut page = animations_page(&shown, &env);
                if space.is_some() {
                    for item in &mut page.fields {
                        if item.id != field::ANIMATIONS_OPEN_WINDOWS
                            && (own.is_none()
                                || matches!(
                                    item.id,
                                    field::ANIM_STARTUP_ORDER | field::ANIM_STAGGER
                                ))
                        {
                            item.enabled = false;
                        }
                    }
                }
                page
            }
            Page::Hotkeys => hotkeys_page(session),
            Page::About => about_page(config, config_path, &env),
            Page::Folder => folder_page(space, lens_unavailable, is_onedrive, session, &env),
            Page::View => view_page(space, is_onedrive, &env),
            Page::Tabs => tabs_page(space, &env),
            Page::Items => items_page(preview.clone()),
        })
        .collect();

    let selected = listed_pages(kind)
        .iter()
        .position(|page| *page == session.page)
        .unwrap_or(0);
    let entry = |page: &Page| SettingsNavEntry {
        label: pages[page.index()].title.clone(),
        page: page.index(),
        banner: banner(*page, kind, space),
    };
    // `listed_pages` is the groups flattened, so `selected` indexes their
    // entries.
    let groups = nav_groups::nav_groups(kind)
        .into_iter()
        .map(|group| SettingsNavGroup {
            title: group.title.into(),
            entries: group.pages.iter().map(entry).collect(),
        })
        .collect();

    let shared_scope = |label: &str, kind: ScopeKind| SettingsScope {
        label: label.into(),
        glyph: Some(kind.glyph()),
        icon: None,
        indent: false,
        marked: false,
    };
    let mut scopes = vec![
        shared_scope(APP_SCOPE, ScopeKind::App),
        shared_scope(ALL_SPACES_SCOPE, ScopeKind::AllSpaces),
    ];
    scopes.extend(config.desktop.spaces().iter().map(|space| {
        SettingsScope {
            label: space.title().to_owned(),
            glyph: Some(ScopeKind::of(space).glyph()),
            icon: session
                .lens_icons
                .get(&space.id)
                .cloned()
                .map(ScopeIcon::Image)
                .or_else(|| session.glyphs.get(&space.id).cloned().map(ScopeIcon::Glyph)),
            indent: true,
            marked: space.custom() || space.fold().is_some() || space.animations().is_some(),
        }
    }));
    let header = match space {
        None => SettingsHeader {
            title: match kind {
                ScopeKind::App => APP_SCOPE.into(),
                _ => ALL_SPACES_SCOPE.into(),
            },
            button: None,
            button_tip: String::new(),
            icon: None,
            renamable: false,
        },
        Some(space) => SettingsHeader {
            icon: Some(
                session
                    .lens_icons
                    .get(&space.id)
                    .cloned()
                    .map(HeaderIcon::Image)
                    .or_else(|| {
                        session
                            .glyphs
                            .get(&space.id)
                            .cloned()
                            .map(HeaderIcon::Glyph)
                    })
                    .unwrap_or(HeaderIcon::Placeholder),
            ),
            renamable: true,
            title: space.title().to_owned(),
            button: Some(SettingsButton {
                // The ellipsis promises a confirmation dialog, which only a
                // non-empty space shows (matching the space menu).
                label: if space.items().is_empty() {
                    "Delete space".into()
                } else {
                    "Delete space\u{2026}".into()
                },
            }),
            button_tip: DELETE_TIP.into(),
        },
    };

    SettingsForm {
        title: "Plinth Settings".into(),
        pages,
        apply_enabled: session.dirty,
        nav: SettingsNav {
            search_pages: nav_groups::search_pages(config, scope_index(config, session)),
            scopes,
            selected_scope: scope_index(config, session),
            groups,
            selected,
            header: Some(header),
        },
    }
}

/// What a settings button does. Every `Field::button` id maps to one, so a new
/// button cannot be built without a handler (`button_action` and the app's
/// `on_settings_event` match on it exhaustively).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    /// The theme page's reset: restore the default look (All spaces) or copy
    /// the shared look (a customized space).
    ResetAppearance,
    /// The theme page's "Save theme…": write the current look to a file.
    SaveTheme,
    /// The theme page's "Load theme…": open a file and preview its look.
    LoadTheme,
    /// The View page's "Fit to contents" for the selected space.
    FitToContents,
    /// The Updates & About page's "Check for updates now".
    CheckForUpdates,
    /// The Space icons page's "Suggest icons": give spaces without an icon the
    /// best match for their names.
    SuggestIcons,
    /// The Folder page's "Open folder".
    OpenLensFolder,
    /// The Folder page's "Change folder…".
    ChangeLensFolder,
    /// The Animations page's "Windows settings…", which opens
    /// the page holding Windows' "Animation effects" switch.
    OpenWindowsAnimationSettings,
    /// The Fonts page's "Reset to defaults".
    ResetFonts,
    /// The Backup & reset page's "Export settings…": write the settings to a file.
    ExportSettings,
    /// The Backup & reset page's "Import settings…": open a settings file and
    /// stage it.
    ImportSettings,
    /// The Backup & reset page's "Reset to defaults": stage every setting's default.
    ResetSettings,
}

/// The action of the button with field id `id`, or `None` for any other id.
pub fn button_action(id: u32) -> Option<ButtonAction> {
    match id {
        field::RESET => Some(ButtonAction::ResetAppearance),
        field::SAVE_THEME => Some(ButtonAction::SaveTheme),
        field::LOAD_THEME => Some(ButtonAction::LoadTheme),
        field::FIT_CONTENTS => Some(ButtonAction::FitToContents),
        field::CHECK_UPDATES_NOW => Some(ButtonAction::CheckForUpdates),
        field::SUGGEST_ICONS => Some(ButtonAction::SuggestIcons),
        field::LENS_OPEN => Some(ButtonAction::OpenLensFolder),
        field::LENS_CHANGE => Some(ButtonAction::ChangeLensFolder),
        field::RESET_FONTS => Some(ButtonAction::ResetFonts),
        field::ANIMATIONS_OPEN_WINDOWS => Some(ButtonAction::OpenWindowsAnimationSettings),
        field::EXPORT_SETTINGS => Some(ButtonAction::ExportSettings),
        field::IMPORT_SETTINGS => Some(ButtonAction::ImportSettings),
        field::RESET_SETTINGS => Some(ButtonAction::ResetSettings),
        _ => None,
    }
}

/// What an edit changed, so the caller knows what to refresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldEffect {
    None,
    /// The look changed; restyle and repaint.
    Appearance,
    /// The grid changed; re-flow and repaint.
    Layout,
    /// A whole look changed (a theme file); restyle and re-flow.
    Look,
    /// The lens's rules changed; its worker builds its list again, without
    /// reading the folder.
    Lens,
    /// Only pending (unapplied) settings changed.
    Pending,
    /// The type scale changed; hand it to the platform.
    Fonts,
}

#[cfg(test)]
mod tests {
    use super::tables::HOTKEY_HINT;
    use super::*;
    use crate::fixtures::{apply, create_lens, create_space};
    use plinth_core::{Rect, UnavailableReason};
    use plinth_platform::FieldKind;

    fn setup() -> (Config, Session) {
        let config = Config::new();
        let session = Session::new(&config);
        (config, session)
    }

    fn config_with_space(title: &str) -> (Config, SpaceId) {
        let mut config = Config::new();
        let id = create_space(&mut config.desktop, title, Rect::new(0, 0, 200, 200));
        (config, id)
    }

    fn nav(form: &SettingsForm) -> &SettingsNav {
        &form.nav
    }

    fn slider_value(form: &SettingsForm, id: u32) -> i32 {
        match &form.field(id).unwrap().kind {
            FieldKind::Slider { value, .. } => *value,
            other => panic!("expected a slider, got {other:?}"),
        }
    }

    fn form(config: &Config, session: &Session) -> SettingsForm {
        build_form(
            config,
            session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        )
    }

    /// A value of the kind the control for `kind` reports, or `None` for a
    /// field the user cannot edit (headings, notes, buttons, previews, and
    /// read-only text).
    fn edit_value(kind: &FieldKind) -> Option<FieldValue> {
        match kind {
            // A choice with one option has nothing to edit.
            FieldKind::Choice { options, .. } => {
                (options.len() > 1).then(|| FieldValue::Choice(options.len() - 1))
            }
            FieldKind::Toggle { on } => Some(FieldValue::Toggle(!on)),
            FieldKind::Slider { max, .. } => Some(FieldValue::Slider(*max)),
            FieldKind::Color { .. } => Some(FieldValue::Color(Color::rgb(1, 2, 3))),
            FieldKind::Text {
                read_only: false, ..
            } => Some(FieldValue::Text("Ctrl+Alt+Q".into())),
            FieldKind::Heading
            | FieldKind::Note
            | FieldKind::Button { .. }
            | FieldKind::SpacePreview(_)
            | FieldKind::Text {
                read_only: true, ..
            } => None,
        }
    }

    #[test]
    fn field_ids_are_unique() {
        let (config, session) = setup();
        let mut ids: Vec<u32> = form(&config, &session)
            .pages
            .iter()
            .flat_map(|page| page.fields.iter().map(|field| field.id))
            .collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "two settings fields share an id");
    }

    /// The ids of `table`'s rows.
    fn row_ids<T>(table: &[setting::Setting<T>]) -> impl Iterator<Item = u32> + '_ {
        table.iter().map(|row| row.id)
    }

    /// The fields that are not rows, each with its own handler: they read
    /// the session or which space is selected, send another command than
    /// their page's, or are an animation card's, built per kind from
    /// `ANIMATION_CARDS`.
    fn hand_written(page: Page, id: u32) -> bool {
        page == Page::Fonts
            || tables::is_hotkey_field(id)
            || tables::ANIMATION_CARDS
                .iter()
                .any(|card| [card.effect, card.duration, card.detail, card.direction].contains(&id))
            || [
                field::THEMES,
                field::LENS_SHOW_ONLY,
                field::LENS_HIDE,
                field::LENS_SHOW_SYNC_STATUS,
                field::LENS_TITLE_MODE,
                field::LENS_TITLE_TEXT,
                field::VIEW_SORT_KEY,
                field::VIEW_GROUP,
                field::VIEW_KEEP_SORTED,
                field::GLOBAL_PRIVACY,
            ]
            .contains(&id)
    }

    #[test]
    fn every_editable_field_is_a_row_or_hand_written() {
        let rows: std::collections::HashSet<u32> = row_ids(look_pages::LOOK_SETTINGS)
            .chain(row_ids(config_pages::CONFIG_SETTINGS))
            .chain(row_ids(config_pages::ANIMATION_SETTINGS))
            .chain(row_ids(pages::TAB_SETTINGS))
            .chain(row_ids(pages::FOLDER_SETTINGS))
            .chain(row_ids(view_fields::SPACE_VIEW_SETTINGS))
            .chain(row_ids(view_fields::NEW_SPACE_VIEW_SETTINGS))
            .chain(row_ids(view_fields::NEW_LENS_VIEW_SETTINGS))
            .chain(row_ids(fold_fields::SPACE_FOLD_SETTINGS))
            .chain(row_ids(fold_fields::NEW_SPACE_FOLD_SETTINGS))
            .chain(row_ids(pages::SPACE_PRIVACY_SETTINGS))
            .chain(row_ids(pages::SPACE_QUICK_HIDE_SETTINGS))
            .collect();
        let (config, session) = setup();
        let form = form(&config, &session);
        for page in Page::ALL {
            let built = &form.pages[page.index()];
            for field in &built.fields {
                if edit_value(&field.kind).is_none() {
                    continue;
                }
                let row = rows.contains(&field.id);
                let hand = hand_written(page, field.id);
                assert!(
                    row != hand,
                    "field {} ({:?}) on the {} page is {}",
                    field.id,
                    field.label,
                    built.title,
                    if row {
                        "a row and hand-written"
                    } else {
                        "neither a row nor hand-written"
                    }
                );
            }
        }
    }

    #[test]
    fn every_button_has_an_action() {
        let (config, session) = setup();
        for field in form(&config, &session)
            .pages
            .iter()
            .flat_map(|page| &page.fields)
        {
            if matches!(field.kind, FieldKind::Button { .. }) {
                assert!(
                    button_action(field.id).is_some(),
                    "button {} ({:?}) has no `ButtonAction`",
                    field.id,
                    field.label
                );
            }
        }
    }

    #[test]
    fn form_reflects_the_theme_and_disables_dependent_fields() {
        let (mut config, session) = setup();
        config.theme.backdrop = Backdrop::Solid;
        let built = form(&config, &session);
        let opacity = built.field(field::TINT_OPACITY).unwrap();
        assert!(!opacity.enabled);
        assert!(!built.field(field::TINT).unwrap().enabled);
        assert!(matches!(
            built.field(field::BACKDROP).unwrap().kind,
            FieldKind::Choice { selected: 4, .. }
        ));
        assert!(built.field(field::SHADOW_SIZE).unwrap().enabled);
        assert!(built.field(field::SHADOW_OPACITY).unwrap().enabled);
        assert!(!built.apply_enabled);

        config.theme.backdrop = Backdrop::Wallpaper;
        let built = form(&config, &session);
        assert!(built.field(field::TINT_OPACITY).unwrap().enabled);
        assert!(matches!(
            built.field(field::BACKDROP).unwrap().kind,
            FieldKind::Choice { selected: 2, .. }
        ));

        config.theme.show_shadow = false;
        let built = form(&config, &session);
        assert!(!built.field(field::SHADOW_SIZE).unwrap().enabled);
        assert!(!built.field(field::SHADOW_OPACITY).unwrap().enabled);
    }

    #[test]
    fn a_space_following_all_spaces_can_still_save_and_load_a_theme() {
        let (config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        session
            .themes
            .push(ThemeFile::new("Sunset", SpaceLook::default()));

        let built = form(&config, &session);
        assert!(built.field(field::THEMES).unwrap().enabled);
        assert!(built.field(field::SAVE_THEME).unwrap().enabled);
        assert!(built.field(field::LOAD_THEME).unwrap().enabled);
        assert!(!built.field(field::TINT_OPACITY).unwrap().enabled);
    }

    #[test]
    fn layout_fields_are_disabled_while_matching_explorer() {
        let (mut config, session) = setup();
        // `match_explorer` defaults on, so Explorer owns the icon size and
        // spacing and the Layout controls are inert.
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("C:/cfg.toml"),
            SpacePreview::default(),
        );
        for id in [field::ICON_SIZE, field::GRID_GAP, field::GRID_PADDING] {
            assert!(!form.field(id).unwrap().enabled);
        }
        config.theme.preset = Preset::Custom;
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("C:/cfg.toml"),
            SpacePreview::default(),
        );
        for id in [field::ICON_SIZE, field::GRID_GAP, field::GRID_PADDING] {
            assert!(form.field(id).unwrap().enabled);
        }
    }

    /// `page` of `form`, found by its title.
    fn page_named<'a>(form: &'a SettingsForm, title: &str) -> &'a SettingsPage {
        form.pages
            .iter()
            .find(|page| page.title == title)
            .unwrap_or_else(|| panic!("no {title} page"))
    }

    /// The labels of `page`'s headings, in order.
    fn headings(page: &SettingsPage) -> Vec<&str> {
        page.fields
            .iter()
            .filter(|field| matches!(field.kind, FieldKind::Heading))
            .map(|field| field.label.as_str())
            .collect()
    }

    #[test]
    fn each_page_lists_its_groups_in_order() {
        let (config, session) = setup();
        let built = form(&config, &session);
        for (page, groups) in [
            (
                "Theme & colors",
                vec!["Theme", "Colors", "Title bar", "Selection"],
            ),
            ("Background", vec!["Material", "Scroll bar", "Corners"]),
            ("Border & shadow", vec!["Border", "Shadow"]),
            ("Icons & labels", vec!["Icons", "Labels", "Corner badge"]),
            ("General", vec!["Startup", "Settings and menus"]),
            ("Space icons", vec!["Space icons"]),
            ("Privacy", vec!["Privacy"]),
            ("Backup & reset", vec!["Backup and reset"]),
            ("Desktop integration", vec!["Desktop icons"]),
            ("Moving & resizing", vec!["Moving and resizing spaces"]),
            ("Zoom & filtering", vec!["Zoom", "Filtering"]),
            ("Folding", vec!["Fold"]),
            (
                "New spaces",
                vec!["Defaults for new spaces", "View", "Sort"],
            ),
            ("View", vec!["View", "Sort", "Quick-hide", "Size"]),
        ] {
            assert_eq!(headings(page_named(&built, page)), groups, "{page}");
        }
    }

    #[test]
    fn privacy_shows_the_session_only_privacy_switch() {
        let (config, mut session) = setup();
        for on in [false, true] {
            session.global_privacy = on;
            let built = form(&config, &session);
            let switch = page_named(&built, "Privacy")
                .fields
                .iter()
                .find(|candidate| candidate.id == field::GLOBAL_PRIVACY)
                .expect("Privacy lists the switch");
            assert!(matches!(switch.kind, FieldKind::Toggle { on: shown } if shown == on));
        }
    }

    #[test]
    fn a_note_describes_the_row_above_it() {
        let (config, session) = setup();
        let built = form(&config, &session);
        let after = |page: &SettingsPage, id: u32| {
            let index = page.fields.iter().position(|field| field.id == id).unwrap();
            page.fields[index + 1].id
        };
        assert_eq!(
            after(
                &built.pages[Page::SpacePrivacy.index()],
                field::PRIVACY_EXCLUDE_CAPTURE
            ),
            field::PRIVACY_NOTE
        );
        for (page, row, note) in [
            ("Background", field::BACKDROP, field::COMPATIBILITY_NOTE),
            ("Icons & labels", field::PRESET, field::PRESET_NOTE),
            (
                "New spaces",
                field::NEW_SPACE_LOCKED,
                field::NEW_SPACES_NOTE,
            ),
            ("View", field::VIEW_KEEP_SORTED, field::KEEP_SORTED_NOTE),
            ("View", field::FIT_CONTENTS, field::FIT_NOTE),
            ("Privacy", field::GLOBAL_PRIVACY, field::GLOBAL_PRIVACY_NOTE),
            (
                "Privacy",
                field::PRIVACY_REVEAL_ON_HOVER,
                field::PRIVACY_CHOICES_NOTE,
            ),
            ("Folder", field::LENS_CHANGE, field::LENS_CHANGE_NOTE),
            (
                "Zoom & filtering",
                field::ZOOM_SWITCHES_VIEWS,
                field::ZOOM_SWITCHES_VIEWS_NOTE,
            ),
            (
                "Zoom & filtering",
                field::TYPE_TO_FILTER,
                field::TYPE_TO_FILTER_NOTE,
            ),
        ] {
            assert_eq!(after(page_named(&built, page), row), note, "{page}");
        }
    }

    #[test]
    fn new_spaces_page_shows_the_configured_defaults() {
        let (mut config, session) = setup();
        config.window.new_space_title = "Inbox".into();
        config.window.new_space_width = 300;
        config.window.new_space_view = SpaceView {
            status_bar: true,
            ..SpaceView::default().with_mode(ViewMode::List)
        };
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        assert!(form.field(field::NEW_SPACE_TITLE).unwrap().enabled);
        assert_eq!(slider_value(&form, field::NEW_SPACE_WIDTH), 300);
        assert_eq!(
            form.field(field::NEW_SPACE_TITLE).unwrap().label,
            "Default title"
        );
        let list = VIEW_MODES
            .iter()
            .position(|(mode, ..)| *mode == ViewMode::List)
            .unwrap();
        assert!(matches!(
            form.field(field::NEW_SPACE_VIEW_MODE).unwrap().kind,
            FieldKind::Choice { selected, .. } if selected == list
        ));
        assert!(matches!(
            form.field(field::NEW_SPACE_STATUS_BAR).unwrap().kind,
            FieldKind::Toggle { on: true }
        ));
    }

    #[test]
    fn the_about_page_offers_update_controls() {
        let (mut config, session) = setup();
        config.window.check_for_updates = true;
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        let toggle = form.field(field::CHECK_UPDATES).unwrap();
        assert!(matches!(toggle.kind, FieldKind::Toggle { on: true }));
        let button = form.field(field::CHECK_UPDATES_NOW).unwrap();
        // A build without an update key offers the controls, greyed out.
        let available = plinth_update::is_configured();
        assert_eq!(toggle.enabled, available);
        assert_eq!(button.enabled, available);
        let install = form.field(field::INSTALL_UPDATES).unwrap();
        assert!(matches!(install.kind, FieldKind::Toggle { on: false }));
        assert_eq!(install.enabled, available && plinth_update::is_installed());
        let prerelease = form.field(field::PRERELEASE_UPDATES).unwrap();
        assert!(matches!(prerelease.kind, FieldKind::Toggle { on: false }));
        assert_eq!(prerelease.enabled, available);
    }

    #[test]
    fn suggest_icons_is_greyed_when_downloads_are_off() {
        let (mut config, session) = setup();
        let form = |config: &Config, session: &Session| {
            build_form(
                config,
                session,
                true,
                true,
                Path::new("x"),
                SpacePreview::default(),
            )
        };
        let first = form(&config, &session);
        let button = first
            .field(field::SUGGEST_ICONS)
            .expect("the Suggest icons button");
        assert!(matches!(button.kind, FieldKind::Button { .. }));
        assert!(button.enabled, "Ask first still offers to suggest icons");

        config.window.icon_downloads = IconDownloads::Declined;
        assert!(
            !form(&config, &session)
                .field(field::SUGGEST_ICONS)
                .expect("the Suggest icons button")
                .enabled
        );
    }

    #[test]
    fn automatic_installs_need_the_automatic_check() {
        let (config, session) = setup();
        assert!(!config.window.check_for_updates);
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        assert!(!form.field(field::INSTALL_UPDATES).unwrap().enabled);
    }

    #[test]
    fn overlay_slider_marks_the_default_and_explorer_sizes() {
        let (config, session) = setup();
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        match &form.field(field::OVERLAY_SIZE).unwrap().kind {
            FieldKind::Slider { value, marks, .. } => {
                assert_eq!(*value, i32::from(OVERLAY_SIZE_DEFAULT));
                assert!(marks.iter().any(|mark| {
                    mark.value == i32::from(OVERLAY_SIZE_DEFAULT) && mark.label == "Default"
                }));
                assert!(
                    marks
                        .iter()
                        .any(|mark| mark.value == i32::from(OVERLAY_SIZE_RANGE.1))
                );
            }
            other => panic!("expected a slider, got {other:?}"),
        }
    }

    #[test]
    fn corner_radius_is_a_marked_slider() {
        let (mut config, mut session) = setup();
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        match &form.field(field::CORNERS).unwrap().kind {
            FieldKind::Slider {
                value, max, marks, ..
            } => {
                assert_eq!(*value, 8);
                assert_eq!(*max, 24);
                assert!(marks.iter().any(|mark| mark.value == 8));
            }
            other => panic!("expected a slider, got {other:?}"),
        }
        apply_field(
            &mut config,
            &mut session,
            field::CORNERS,
            FieldValue::Slider(40),
            true,
        );
        assert_eq!(config.theme.corner_radius, corner::MAX);
    }

    #[test]
    fn hotkey_errors_sit_under_their_hotkey_and_the_hint_shows_once() {
        let (config, mut session) = setup();
        session.hotkey_errors[0] = Some("bad".into());
        session.hotkey_errors[2] = Some("worse".into());
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        assert_eq!(form.field(field::HOTKEYS_NOTE).unwrap().label, HOTKEY_HINT);
        assert_eq!(form.field(field::HOTKEY_NOTE).unwrap().label, "bad");
        assert_eq!(form.field(field::HOTKEY_NEW_SPACE_NOTE).unwrap().label, "");
        assert_eq!(
            form.field(field::HOTKEY_SETTINGS_NOTE).unwrap().label,
            "worse"
        );
    }

    #[test]
    fn the_scopes_are_desk_space_all_spaces_and_each_space() {
        let (mut config, _) = config_with_space("Work");
        let games = create_space(&mut config.desktop, "Games", Rect::new(0, 0, 200, 200));
        let _lens = create_lens(
            &mut config.desktop,
            "Downloads",
            Rect::new(400, 0, 200, 200),
            "C:/Temp/lens-test",
        );
        let seed = SpaceLook::from_global(&config.theme, &config.desktop.layout);
        apply(
            &mut config.desktop,
            Command::CustomizeSpace {
                id: games,
                on: true,
                seed,
            },
        );
        let session = Session::new(&config);
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        let nav = nav(&form);
        let scopes: Vec<(&str, Option<char>, bool, bool)> = nav
            .scopes
            .iter()
            .map(|scope| {
                (
                    scope.label.as_str(),
                    scope.glyph,
                    scope.indent,
                    scope.marked,
                )
            })
            .collect();
        assert_eq!(
            scopes,
            [
                ("Plinth", Some('\u{E713}'), false, false),
                ("All spaces", Some('\u{E81E}'), false, false),
                ("Work", Some('\u{F0E2}'), true, false),
                ("Games", Some('\u{F0E2}'), true, true),
                ("Downloads", Some('\u{E8B7}'), true, false),
            ]
        );
        assert_eq!(nav.selected_scope, 1, "All spaces");
        assert_eq!(
            group_labels(nav),
            [
                (
                    "Appearance",
                    vec![
                        "Theme & colors",
                        "Background",
                        "Border & shadow",
                        "Icons & labels",
                        "Fonts",
                        "Space icons"
                    ]
                ),
                (
                    "Behavior",
                    vec![
                        "Animations",
                        "Folding",
                        "Moving & resizing",
                        "Zoom & filtering"
                    ]
                ),
                ("Privacy", vec!["Privacy"]),
                ("Defaults", vec!["New spaces", "New lenses"]),
            ]
        );
        let header = nav.header.as_ref().unwrap();
        assert_eq!(header.title, "All spaces");
        assert!(header.button.is_none(), "All spaces cannot be deleted");
    }

    /// Each group's title and its entries' labels.
    fn group_labels(nav: &SettingsNav) -> Vec<(&str, Vec<&str>)> {
        nav.groups
            .iter()
            .map(|group| {
                let labels = group.entries.iter().map(|entry| entry.label.as_str());
                (group.title.as_str(), labels.collect())
            })
            .collect()
    }

    #[test]
    fn desk_space_lists_its_own_pages() {
        let (config, mut session) = setup();
        session.select_scope(Scope::App, ScopeKind::App);
        assert_eq!(session.page, Page::General);
        let form = form(&config, &session);
        assert_eq!(nav(&form).selected_scope, 0);
        assert_eq!(nav(&form).header.as_ref().unwrap().title, "Plinth");
        assert_eq!(
            group_labels(nav(&form)),
            [(
                "",
                vec![
                    "General",
                    "Desktop integration",
                    "Hotkeys",
                    "Backup & reset",
                    "Updates & About"
                ]
            )]
        );
    }

    #[test]
    fn scope_kinds_have_their_own_glyphs() {
        let (mut config, work) = config_with_space("Work");
        let lens = create_lens(
            &mut config.desktop,
            "Downloads",
            Rect::new(200, 0, 200, 200),
            "C:/Temp/lens-test",
        );
        assert_eq!(Scope::Space(work).kind(&config), ScopeKind::Space);
        assert_eq!(Scope::Space(lens).kind(&config), ScopeKind::Lens);
        let glyphs = [
            ScopeKind::App,
            ScopeKind::AllSpaces,
            ScopeKind::Space,
            ScopeKind::Lens,
        ]
        .map(ScopeKind::glyph);
        assert_eq!(glyphs, ['\u{E713}', '\u{E81E}', '\u{F0E2}', '\u{E8B7}']);
    }

    #[test]
    fn search_reaches_each_page_once_and_prefers_the_current_scope() {
        let (mut config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        let initial = form(&config, &session);
        assert!(
            !initial
                .nav
                .search_pages
                .iter()
                .any(|&(_, page)| page == Page::Folder.index())
        );
        assert!(
            initial
                .nav
                .search_pages
                .contains(&(1, Page::Animations.index()))
        );
        create_lens(
            &mut config.desktop,
            "Downloads",
            Rect::new(300, 0, 200, 200),
            "C:/Temp/lens-test",
        );
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        let routes = form(&config, &session).nav.search_pages;
        for page in Page::ALL {
            assert_eq!(routes.iter().filter(|(_, p)| *p == page.index()).count(), 1);
        }
        for (owner, page) in [
            (0, Page::General),
            (1, Page::Folding),
            (2, Page::Animations),
            (3, Page::Folder),
        ] {
            assert!(routes.contains(&(owner, page.index())));
        }
    }

    #[test]
    fn a_lens_lists_the_folder_page_and_a_space_does_not() {
        let (mut config, space) = config_with_space("Work");
        let lens = create_lens(
            &mut config.desktop,
            "Downloads",
            Rect::new(300, 0, 200, 200),
            "C:/Temp/lens-test",
        );
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(lens), ScopeKind::Lens);
        let lens_form = form(&config, &session);
        let lens_pages: Vec<&str> = lens_form
            .nav
            .entries()
            .map(|entry| entry.label.as_str())
            .collect();
        assert!(lens_pages.contains(&"Items"));
        assert!(lens_pages.contains(&"Folder"));
        assert!(lens_pages.contains(&"View"));
        assert_eq!(lens_form.pages[Page::Folder.index()].title, "Folder");
        let keep_sorted = lens_form.field(field::VIEW_KEEP_SORTED).unwrap();
        assert!(
            matches!(keep_sorted.kind, FieldKind::Toggle { on: true }),
            "a lens always keeps its order"
        );
        assert!(!keep_sorted.enabled, "and cannot turn it off");
        assert!(matches!(
            &lens_form.field(field::LENS_SHOW_HIDDEN).unwrap().kind,
            FieldKind::Toggle { on: false }
        ));
        assert!(matches!(
            &lens_form.field(field::LENS_TITLE_MODE).unwrap().kind,
            FieldKind::Choice { selected: 0, .. }
        ));
        assert!(!lens_form.field(field::LENS_TITLE_TEXT).unwrap().enabled);

        session.select_scope(Scope::Space(space), ScopeKind::Space);
        let space_form = form(&config, &session);
        let space_pages: Vec<&str> = space_form
            .nav
            .entries()
            .map(|entry| entry.label.as_str())
            .collect();
        assert!(space_pages.contains(&"Items"));
        assert!(space_pages.contains(&"View"));
        assert!(!space_pages.contains(&"Folder"));
        assert!(!listed_pages(ScopeKind::Space).contains(&Page::Folder));
        assert!(listed_pages(ScopeKind::Lens).contains(&Page::Folder));
    }

    #[test]
    fn filter_patterns_round_trip_through_their_text() {
        use super::pages::{format_patterns, parse_patterns};
        assert_eq!(parse_patterns(" *.pdf;*.docx ;; "), ["*.pdf", "*.docx"]);
        assert!(parse_patterns("").is_empty());
        assert!(parse_patterns(" ; ").is_empty());
        let patterns = vec!["*.pdf".to_owned(), "report ?.txt".to_owned()];
        assert_eq!(format_patterns(&patterns), "*.pdf; report ?.txt");
        assert_eq!(parse_patterns(&format_patterns(&patterns)), patterns);
    }

    #[test]
    fn the_filter_fields_show_the_lens_lists_or_the_text_as_typed() {
        let (mut config, _) = config_with_space("Work");
        let lens = create_lens(
            &mut config.desktop,
            "Downloads",
            Rect::new(300, 0, 200, 200),
            "C:/Temp/lens-test",
        );
        let mut view = config
            .desktop
            .space(lens)
            .unwrap()
            .folder_view()
            .unwrap()
            .clone();
        view.include = vec!["*.pdf".into(), "*.docx".into()];
        apply(&mut config.desktop, Command::SetLensView { id: lens, view });
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(lens), ScopeKind::Lens);
        let text = |session: &Session, id| match &form(&config, session).field(id).unwrap().kind {
            FieldKind::Text { value, .. } => value.clone(),
            other => panic!("expected a text field, got {other:?}"),
        };
        assert_eq!(text(&session, field::LENS_SHOW_ONLY), "*.pdf; *.docx");
        assert_eq!(text(&session, field::LENS_HIDE), "");
        session
            .filter_texts
            .insert((lens, field::LENS_SHOW_ONLY), "*.pdf;  ".into());
        assert_eq!(
            text(&session, field::LENS_SHOW_ONLY),
            "*.pdf;  ",
            "mid-edit text is never rewritten"
        );
    }

    #[test]
    fn the_folder_page_says_when_the_folder_is_unavailable() {
        let (mut config, _) = config_with_space("Work");
        let lens = create_lens(
            &mut config.desktop,
            "Downloads",
            Rect::new(300, 0, 200, 200),
            "C:/Temp/lens-test",
        );
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(lens), ScopeKind::Lens);

        for (reason, expected) in [
            (UnavailableReason::Missing, "Folder not found"),
            (UnavailableReason::Network, "Network location not available"),
            (UnavailableReason::Other, "Folder not available"),
        ] {
            let preview = SpacePreview {
                unavailable: Some(reason),
                ..SpacePreview::default()
            };
            let unavailable = build_form(&config, &session, true, true, Path::new("x"), preview);
            let FieldKind::Text {
                value: path,
                read_only,
            } = &unavailable.field(field::LENS_PATH).unwrap().kind
            else {
                panic!("expected read-only text for LENS_PATH");
            };
            assert!(*read_only);
            assert!(path.contains("lens-test"));
            assert_eq!(
                unavailable
                    .field(field::LENS_UNAVAILABLE_NOTE)
                    .unwrap()
                    .label,
                expected
            );
        }

        let available = form(&config, &session);
        let FieldKind::Text {
            value: path,
            read_only,
        } = &available.field(field::LENS_PATH).unwrap().kind
        else {
            panic!("expected read-only text for LENS_PATH");
        };
        assert!(*read_only);
        assert!(path.contains("lens-test"));
        assert_eq!(
            available.field(field::LENS_UNAVAILABLE_NOTE).unwrap().label,
            ""
        );
    }

    #[test]
    fn a_space_lists_its_own_pages_then_its_look() {
        let (config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.page = Page::About;
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        assert_eq!(session.page, Page::View, "About is Plinth's");
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        let nav = nav(&form);
        assert_eq!(nav.selected_scope, 2);
        let labels: Vec<&str> = nav.entries().map(|entry| entry.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "View",
                "Folding",
                "Tabs",
                "Items",
                "Privacy",
                "Animations",
                "Theme & colors",
                "Background",
                "Border & shadow",
                "Icons & labels"
            ]
        );
        let button = nav.header.as_ref().unwrap().button.as_ref().unwrap();
        assert_eq!(button.label, "Delete space");
        // The page shape never changes: General and About are still built.
        assert_eq!(form.pages.len(), Page::ALL.len());
    }

    #[test]
    fn a_space_s_look_banner_offers_to_customize_it_or_follow_again() {
        let (mut config, id) = config_with_space("Work");
        let shown = |config: &Config, page: Page| {
            let mut session = Session::new(config);
            session.select_scope(Scope::Space(id), ScopeKind::Space);
            session.page = page;
            let form = form(config, &session);
            let banner = form.nav.selected_entry().unwrap().banner.clone();
            (form.nav.heading(), banner)
        };
        let label = |banner: &SettingsBanner| banner.button.as_ref().map(|b| b.label.clone());

        let (heading, banner) = shown(&config, Page::Border);
        assert_eq!(heading, "Work \u{203A} Border & shadow");
        assert_eq!(banner.text, "This space follows All spaces.");
        assert_eq!(label(&banner).as_deref(), Some("Customize"));
        let (_, banner) = shown(&config, Page::View);
        assert_eq!(banner.button, None, "a view is always the space's own");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        session.page = Page::View;
        let on_view = form(&config, &session);
        assert!(nav(&on_view).header_button().is_some(), "Delete space");
        session.page = Page::Border;
        let on_look = form(&config, &session);
        assert_eq!(nav(&on_look).header_button(), None, "never by Customize");

        let seed = SpaceLook::from_global(&config.theme, &config.desktop.layout);
        apply(
            &mut config.desktop,
            Command::CustomizeSpace { id, on: true, seed },
        );
        let (_, banner) = shown(&config, Page::Border);
        assert_eq!(banner.text, "This space has its own look.");
        assert_eq!(label(&banner).as_deref(), Some("Follow All spaces"));
    }

    #[test]
    fn every_entry_s_banner_says_what_its_page_applies_to() {
        let (config, mut session) = setup();
        for (scope, kind) in [
            (Scope::App, ScopeKind::App),
            (Scope::AllSpaces, ScopeKind::AllSpaces),
        ] {
            session.select_scope(scope, kind);
            for entry in form(&config, &session).nav.entries() {
                assert!(!entry.banner.text.is_empty(), "{}", entry.label);
                assert_eq!(entry.banner.button, None, "{}", entry.label);
            }
        }
    }

    fn animation_form(config: &Config, system_on: bool) -> SettingsForm {
        build_form(
            config,
            &Session::new(config),
            true,
            system_on,
            Path::new("x"),
            SpacePreview::default(),
        )
    }

    fn enabled(form: &SettingsForm, id: u32) -> bool {
        form.field(id).unwrap().enabled
    }

    #[test]
    fn the_animations_page_has_a_card_per_kind_under_one_note_and_button() {
        let form = animation_form(&Config::new(), true);
        let page = &form.pages[Page::Animations.index()];
        assert_eq!(
            headings(page),
            tables::ANIMATION_CARDS.map(|card| card.heading)
        );
        assert_eq!(page.fields[0].id, field::ANIMATIONS_NOTE);
        assert_eq!(page.fields[1].id, field::ANIMATIONS_OPEN_WINDOWS);
        let buttons = page
            .fields
            .iter()
            .filter(|field| matches!(field.kind, FieldKind::Button { .. }))
            .count();
        assert_eq!(buttons, 1);
    }

    #[test]
    fn the_form_shows_each_space_icon_and_a_placeholder_without_one() {
        let (mut config, work) = config_with_space("Work");
        let games = create_space(&mut config.desktop, "Games", Rect::new(300, 0, 200, 200));
        let glyph = plinth_core::Glyph {
            key: "fluent:briefcase".into(),
            body: "<path/>".into(),
            width: 24,
            height: 24,
        };
        let mut session = Session::new(&config);
        session.glyphs.insert(work, glyph.clone());

        let global = form(&config, &session);
        let shown = nav(&global);
        assert_eq!(
            shown.header.as_ref().unwrap().icon,
            None,
            "All spaces has no slot"
        );
        assert_eq!(shown.scopes[1].icon, None);
        assert_eq!(
            shown.scopes[2].icon,
            Some(ScopeIcon::Glyph(glyph.clone())),
            "Work"
        );
        assert_eq!(shown.scopes[3].icon, None, "Games has no icon");

        session.select_scope(Scope::Space(work), ScopeKind::Space);
        let form_work = form(&config, &session);
        assert_eq!(
            nav(&form_work).header.as_ref().unwrap().icon,
            Some(HeaderIcon::Glyph(glyph))
        );
        session.select_scope(Scope::Space(games), ScopeKind::Space);
        let form_games = form(&config, &session);
        assert_eq!(
            nav(&form_games).header.as_ref().unwrap().icon,
            Some(HeaderIcon::Placeholder)
        );
    }

    #[test]
    fn an_unavailable_lens_shows_its_stock_icon_in_scopes_and_header() {
        let mut config = Config::new();
        let lens = create_lens(
            &mut config.desktop,
            "Missing",
            Rect::new(0, 0, 200, 200),
            "C:/Temp/missing",
        );
        let picture = plinth_platform::Icon::new(1, 1, vec![0, 0, 0, 255].into_boxed_slice());
        let glyph = plinth_core::Glyph {
            key: "fluent:folder".into(),
            body: "<path/>".into(),
            width: 24,
            height: 24,
        };
        let mut session = Session::new(&config);
        session.glyphs.insert(lens, glyph);
        session.lens_icons.insert(lens, picture.clone());
        session.select_scope(Scope::Space(lens), ScopeKind::Lens);

        let built = form(&config, &session);
        let shown = nav(&built);
        assert_eq!(
            shown.scopes[2].icon,
            Some(ScopeIcon::Image(picture.clone()))
        );
        assert_eq!(
            shown.header.as_ref().unwrap().icon,
            Some(HeaderIcon::Image(picture))
        );
    }

    #[test]
    fn a_space_groups_its_look_pages_apart_from_its_own() {
        let (config, id) = config_with_space("A");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        let form = form(&config, &session);
        let titles: Vec<&str> = nav(&form)
            .groups
            .iter()
            .map(|group| group.title.as_str())
            .collect();
        assert_eq!(titles, ["This space", "Appearance"]);
    }

    #[test]
    fn an_animation_card_greys_the_options_its_effect_does_not_use() {
        let mut config = Config::new();
        let hide_show = &mut config.window.animations.startup_exit;
        hide_show.effect = EffectChoice::Effect(AnimationEffect::Pixelate);
        let form = animation_form(&config, true);
        assert!(enabled(&form, field::ANIM_STARTUP_EFFECT));
        assert!(enabled(&form, field::ANIM_STARTUP_DURATION));
        assert!(enabled(&form, field::ANIM_STARTUP_DETAIL));
        assert!(!enabled(&form, field::ANIM_STARTUP_DIRECTION));

        config.window.animations.startup_exit.effect = EffectChoice::Effect(AnimationEffect::None);
        let form = animation_form(&config, true);
        assert!(enabled(&form, field::ANIM_STARTUP_EFFECT));
        assert!(!enabled(&form, field::ANIM_STARTUP_DURATION));
        assert!(!enabled(&form, field::ANIM_STARTUP_DETAIL));
    }

    #[test]
    fn following_another_kind_greys_its_options_but_not_the_duration() {
        let config = Config::new();
        let form = animation_form(&config, true);
        assert!(enabled(&form, field::ANIM_DELETE_DURATION));
        assert!(
            !enabled(&form, field::ANIM_DELETE_DIRECTION),
            "edited on Startup"
        );
        assert!(enabled(&form, field::ANIM_STARTUP_DIRECTION));
    }

    #[test]
    fn fold_offers_only_its_duration() {
        let form = animation_form(&Config::new(), true);
        assert!(form.field(field::ANIM_FOLD_DURATION).is_some());
        assert!(form.field(field::ANIM_FOLD_DETAIL).is_none());
        assert!(form.field(field::ANIM_FOLD_DIRECTION).is_none());
    }

    #[test]
    fn windows_switch_off_greys_every_animation_control_and_says_why() {
        let config = Config::new();
        let on = animation_form(&config, true);
        let off = animation_form(&config, false);
        assert!(on.same_shape(&off), "the switch must not change the shape");
        for card in tables::ANIMATION_CARDS {
            for id in [card.effect, card.duration, card.detail, card.direction] {
                if let Some(field) = off.field(id) {
                    assert!(!field.enabled, "field {id} on {}", card.title);
                }
            }
        }
        let note = |form: &SettingsForm| form.field(field::ANIMATIONS_NOTE).unwrap().label.clone();
        assert!(note(&off).contains("is off"));
        assert!(!note(&on).contains("is off"));
        assert!(
            enabled(&off, field::ANIMATIONS_OPEN_WINDOWS),
            "the way out stays open"
        );
        assert!(!enabled(&off, field::ANIM_STARTUP_ORDER));
        assert!(!enabled(&off, field::ANIM_STAGGER));
    }

    #[test]
    fn the_startup_delay_is_grey_when_spaces_appear_all_at_once() {
        let mut config = Config::new();
        assert!(enabled(&animation_form(&config, true), field::ANIM_STAGGER));
        config.window.animations.startup = StartupOrder::AllAtOnce;
        assert!(!enabled(
            &animation_form(&config, true),
            field::ANIM_STAGGER
        ));
    }

    #[test]
    fn only_a_space_lists_its_items_page() {
        let (config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        assert!(!listed_pages(ScopeKind::AllSpaces).contains(&Page::Items));
        assert!(listed_pages(ScopeKind::Space).contains(&Page::Items));
        assert!(!listed_pages(ScopeKind::Space).contains(&Page::Folder));

        // A space's first entry is its View page, then Folding, then Tabs, then Items,
        // which stays selected while the space is, is always enabled,
        // and is left for the theme page when the scope becomes All spaces.
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        session.select_entry(0);
        assert_eq!(session.page, Page::View);
        session.select_entry(1);
        assert_eq!(session.page, Page::SpaceFolding);
        session.select_entry(2);
        assert_eq!(session.page, Page::Tabs);
        session.select_entry(3);
        assert_eq!(session.page, Page::Items);
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        assert_eq!(form.nav.selected, 3);
        assert_eq!(form.nav.page_of(3), Some(Page::Items.index()));
        assert!(form.field(field::SPACE_PREVIEW).unwrap().enabled);
        session.select_scope(Scope::AllSpaces, ScopeKind::AllSpaces);
        assert_eq!(session.page, Page::Theme);
    }

    #[test]
    fn preview_colors_composite_the_tint_over_the_base() {
        let mut palette = Theme::default().palette(true);
        palette.tint = Color::rgba(0xFF, 0xFF, 0xFF, 0);
        palette.title_fill = Color::rgba(0, 0, 0, 255);
        let (fill, title, text) = space_preview_colors(&palette);
        assert_eq!(
            fill,
            Color::rgb(0x20, 0x20, 0x20),
            "a clear tint shows the base"
        );
        assert_eq!(title, Color::rgb(0, 0, 0), "an opaque shade covers it");
        assert_eq!(text.a, 255);
    }

    #[test]
    fn a_space_that_follows_all_spaces_shows_their_values_greyed() {
        let (mut config, id) = config_with_space("Work");
        config.theme.tint_opacity = 70;
        let mut kept = SpaceLook::from_global(&config.theme, &config.desktop.layout);
        kept.theme.tint_opacity = 10;
        apply(
            &mut config.desktop,
            Command::SetSpaceLook {
                id,
                custom: false,
                look: Some(kept),
            },
        );
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);

        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        assert_eq!(slider_value(&form, field::TINT_OPACITY), 70);
        assert!(!form.field(field::TINT_OPACITY).unwrap().enabled);
        assert!(!form.field(field::MODE).unwrap().enabled);

        let seed = SpaceLook::from_global(&config.theme, &config.desktop.layout);
        apply(
            &mut config.desktop,
            Command::CustomizeSpace { id, on: true, seed },
        );
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        assert_eq!(slider_value(&form, field::TINT_OPACITY), 10, "its own look");
        assert!(form.field(field::TINT_OPACITY).unwrap().enabled);
    }

    #[test]
    fn a_space_offers_fit_to_contents_on_its_view_page() {
        let (mut config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);

        // An auto-sized space already fits, so the button is present but grey.
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        assert!(
            form.pages[Page::View.index()]
                .fields
                .iter()
                .any(|field| field.id == field::FIT_CONTENTS)
        );
        assert!(!form.field(field::FIT_CONTENTS).unwrap().enabled);

        apply(&mut config.desktop, Command::KeepSize { id });
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        assert!(form.field(field::FIT_CONTENTS).unwrap().enabled);

        // A locked space cannot be fit, matching the space menu.
        apply(&mut config.desktop, Command::ToggleLock { id });
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        assert!(!form.field(field::FIT_CONTENTS).unwrap().enabled);
    }

    #[test]
    fn all_spaces_fit_to_contents_is_present_but_disabled() {
        let (config, _) = config_with_space("Work");
        let session = Session::new(&config);
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        // Present for All spaces too, so the page shape does not change with the
        // scope, but greyed because no space is being edited.
        let field = form.field(field::FIT_CONTENTS).expect("present");
        assert!(!field.enabled);
    }

    #[test]
    fn a_theme_list_does_not_change_the_form_shape() {
        let (config, _) = config_with_space("Work");
        let without = form(&config, &Session::new(&config));
        let mut themed = Session::new(&config);
        themed
            .themes
            .push(ThemeFile::new("Sunset", SpaceLook::default()));
        let with = form(&config, &themed);

        assert!(without.same_shape(&with));
        assert!(!without.field(field::THEMES).unwrap().enabled);
        assert!(with.field(field::THEMES).unwrap().enabled);
        assert!(matches!(
            with.field(field::THEMES).unwrap().kind,
            FieldKind::Choice { selected: 1, .. }
        ));
    }

    #[test]
    fn the_form_shape_is_stable_across_scopes() {
        // The settings window diffs a new form onto the live controls and
        // panics if the page shape changes, so All spaces, a space, and a lens
        // must build the same pages and fields (selecting a scope must not
        // add a field).
        let (mut config, id) = config_with_space("Work");
        let lens = create_lens(
            &mut config.desktop,
            "Downloads",
            Rect::new(300, 0, 200, 200),
            "C:/Temp/lens-test",
        );
        let shared = build_form(
            &config,
            &Session::new(&config),
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        let space = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        let mut lens_session = Session::new(&config);
        lens_session.select_scope(Scope::Space(lens), ScopeKind::Lens);
        let lens_form = build_form(
            &config,
            &lens_session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        let mut onedrive_session = Session::new(&config);
        onedrive_session.onedrive_lenses.insert(lens);
        onedrive_session.select_scope(Scope::Space(lens), ScopeKind::Lens);
        let onedrive_form = build_form(
            &config,
            &onedrive_session,
            true,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        assert!(shared.same_shape(&space));
        assert!(shared.same_shape(&lens_form));
        assert!(shared.same_shape(&onedrive_form));
    }

    #[test]
    fn show_sync_status_field_is_enabled_only_for_onedrive_lenses() {
        let (mut config, space_id) = config_with_space("Work");
        let lens_id = create_lens(
            &mut config.desktop,
            "OneDrive",
            Rect::new(280, 0, 240, 120),
            "C:/OneDrive/Docs",
        );

        let mut session = Session::new(&config);
        // All spaces: disabled and unchecked.
        let shared = form(&config, &session);
        let shared_field = shared.field(field::LENS_SHOW_SYNC_STATUS).unwrap();
        assert!(!shared_field.enabled);
        assert_eq!(shared_field.kind, FieldKind::Toggle { on: false });

        // Normal space: disabled and unchecked.
        session.select_scope(Scope::Space(space_id), ScopeKind::Space);
        let normal = form(&config, &session);
        let normal_field = normal.field(field::LENS_SHOW_SYNC_STATUS).unwrap();
        assert!(!normal_field.enabled);
        assert_eq!(normal_field.kind, FieldKind::Toggle { on: false });

        // Non-OneDrive lens: disabled and unchecked even when show_sync_status is true.
        session.select_scope(Scope::Space(lens_id), ScopeKind::Lens);
        let local = form(&config, &session);
        let local_field = local.field(field::LENS_SHOW_SYNC_STATUS).unwrap();
        assert!(!local_field.enabled);
        assert_eq!(local_field.kind, FieldKind::Toggle { on: false });

        // OneDrive lens: enabled and tracks FolderView::show_sync_status.
        session.onedrive_lenses.insert(lens_id);
        let od_on = form(&config, &session);
        let od_on_field = od_on.field(field::LENS_SHOW_SYNC_STATUS).unwrap();
        assert!(od_on_field.enabled);
        assert_eq!(od_on_field.kind, FieldKind::Toggle { on: true });

        let mut folder = config
            .desktop
            .space(lens_id)
            .unwrap()
            .folder_view()
            .unwrap()
            .clone();
        folder.show_sync_status = false;
        apply(
            &mut config.desktop,
            Command::SetLensView {
                id: lens_id,
                view: folder,
            },
        );
        let od_off = form(&config, &session);
        let od_off_field = od_off.field(field::LENS_SHOW_SYNC_STATUS).unwrap();
        assert!(od_off_field.enabled);
        assert_eq!(od_off_field.kind, FieldKind::Toggle { on: false });
    }

    #[test]
    fn scope_indices_map_to_spaces() {
        let (config, id) = config_with_space("Work");
        assert_eq!(scope_at(&config, 0), Scope::App);
        assert_eq!(scope_at(&config, 1), Scope::AllSpaces);
        assert_eq!(scope_at(&config, 2), Scope::Space(id));
        assert_eq!(scope_at(&config, 3), Scope::AllSpaces);
        let mut session = Session::new(&config);
        assert_eq!(scope_index(&config, &session), 1);
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        assert_eq!(scope_index(&config, &session), 2);
        session.select_scope(Scope::Space(SpaceId(999)), ScopeKind::Space);
        assert_eq!(scope_index(&config, &session), 1, "a deleted space");
    }

    #[test]
    fn the_about_page_names_every_icon_set() {
        let (config, session) = setup();
        let form = form(&config, &session);
        let note = form.field(field::ABOUT_ICONS).expect("the icons note");
        assert!(matches!(note.kind, FieldKind::Note), "{:?}", note.kind);
        for set in plinth_config::ICON_SETS {
            assert!(
                note.label.contains(set.label),
                "{}: {}",
                set.label,
                note.label
            );
            assert!(note.label.contains(set.author), "{}", set.author);
            assert!(note.label.contains(set.license), "{}", set.license);
        }
    }

    #[test]
    fn the_notice_names_every_icon_set() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../NOTICE");
        let notice = std::fs::read_to_string(&path).expect("NOTICE");
        for set in plinth_config::ICON_SETS {
            assert!(
                notice.contains(set.label),
                "NOTICE is missing {}",
                set.label
            );
        }
    }

    #[test]
    fn status_sort_and_group_only_appear_for_onedrive_lenses() {
        let (mut config, space_id) = config_with_space("Work");
        let lens_id = create_lens(
            &mut config.desktop,
            "OneDrive",
            Rect::new(280, 0, 240, 120),
            "C:/OneDrive/Docs",
        );

        let options = |form: &plinth_platform::SettingsForm, id: u32| -> Vec<String> {
            match &form.field(id).unwrap().kind {
                FieldKind::Choice { options, .. } => options.clone(),
                other => panic!("expected choice, got {other:?}"),
            }
        };

        // Shared defaults (New spaces, New lenses) omit Status.
        let mut session = Session::new(&config);
        session.onedrive_lenses.insert(lens_id);
        let shared = form(&config, &session);
        assert!(
            !options(&shared, field::NEW_SPACE_SORT_KEY)
                .iter()
                .any(|s| s == "Status")
        );
        assert!(
            !options(&shared, field::LENSES_SORT_KEY)
                .iter()
                .any(|s| s == "Status")
        );
        assert!(
            !options(&shared, field::LENSES_GROUP)
                .iter()
                .any(|s| s == "Status")
        );

        // Normal space omits Status.
        session.select_scope(Scope::Space(space_id), ScopeKind::Space);
        let normal = form(&config, &session);
        assert!(
            !options(&normal, field::VIEW_SORT_KEY)
                .iter()
                .any(|s| s == "Status")
        );
        assert!(
            !options(&normal, field::VIEW_GROUP)
                .iter()
                .any(|s| s == "Status")
        );

        // OneDrive lens offers Status in View Sort by & Group by; applying works.
        session.select_scope(Scope::Space(lens_id), ScopeKind::Lens);
        let onedrive = form(&config, &session);
        let sort_opts = options(&onedrive, field::VIEW_SORT_KEY);
        let group_opts = options(&onedrive, field::VIEW_GROUP);
        let sort_status_idx = sort_opts.iter().position(|s| s == "Status").unwrap();
        let group_status_idx = group_opts.iter().position(|s| s == "Status").unwrap();

        let (_, cmd, _) = space_edit(
            &config,
            &mut session,
            field::VIEW_SORT_KEY,
            FieldValue::Choice(sort_status_idx),
            false,
            Path::new("x"),
        )
        .unwrap();
        match cmd {
            Command::SetSpaceView { view, .. } => {
                assert_eq!(view.sort.key, SortKey::Status);
            }
            other => panic!("unexpected {other:?}"),
        }
        let (_, cmd, _) = space_edit(
            &config,
            &mut session,
            field::VIEW_GROUP,
            FieldValue::Choice(group_status_idx),
            false,
            Path::new("x"),
        )
        .unwrap();
        match cmd {
            Command::SetSpaceView { view, .. } => {
                assert_eq!(view.group.map(|g| g.key), Some(SortKey::Status));
            }
            other => panic!("unexpected {other:?}"),
        }

        // Removing from onedrive_lenses drops Status from a lens again.
        session.onedrive_lenses.remove(&lens_id);
        let plain_lens = form(&config, &session);
        assert!(
            !options(&plain_lens, field::VIEW_SORT_KEY)
                .iter()
                .any(|s| s == "Status")
        );
        assert!(
            !options(&plain_lens, field::VIEW_GROUP)
                .iter()
                .any(|s| s == "Status")
        );
        assert!(
            space_edit(
                &config,
                &mut session,
                field::VIEW_SORT_KEY,
                FieldValue::Choice(sort_status_idx),
                false,
                Path::new("x"),
            )
            .is_none()
        );
    }

    #[test]
    fn tabs_page_enables_controls_and_reverts_on_cancel() {
        let (mut config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        session.select_page(Page::Tabs);
        assert_eq!(session.page, Page::Tabs);

        let before = build_form(
            &config,
            &session,
            false,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        assert!(before.field(field::TABS_ENABLED).unwrap().enabled);
        assert!(!before.field(field::TABS_ORIENTATION).unwrap().enabled);
        assert!(!before.field(field::TABS_SIZE).unwrap().enabled);

        let (_, cmd, effect) = space_edit(
            &config,
            &mut session,
            field::TABS_ENABLED,
            FieldValue::Toggle(true),
            false,
            Path::new("x"),
        )
        .unwrap();
        assert_eq!(effect, FieldEffect::Layout);
        crate::fixtures::apply(&mut config.desktop, cmd);

        let (_, cmd, _) = space_edit(
            &config,
            &mut session,
            field::TABS_ORIENTATION,
            FieldValue::Choice(2),
            false,
            Path::new("x"),
        )
        .unwrap();
        crate::fixtures::apply(&mut config.desktop, cmd);

        let (_, cmd, _) = space_edit(
            &config,
            &mut session,
            field::TABS_SIZE,
            FieldValue::Slider(64),
            false,
            Path::new("x"),
        )
        .unwrap();
        crate::fixtures::apply(&mut config.desktop, cmd);

        let after = build_form(
            &config,
            &session,
            false,
            true,
            Path::new("x"),
            SpacePreview::default(),
        );
        assert!(after.field(field::TABS_ORIENTATION).unwrap().enabled);
        assert!(after.field(field::TABS_SIZE).unwrap().enabled);
        assert!(after.field(field::TABS_PAGINATE).unwrap().enabled);

        let (_, cmd, _) = space_edit(
            &config,
            &mut session,
            field::TABS_PAGINATE,
            FieldValue::Choice(1),
            false,
            Path::new("x"),
        )
        .unwrap();
        crate::fixtures::apply(&mut config.desktop, cmd);

        let tabs = config.desktop.space(id).unwrap().tabs();
        assert!(tabs.enabled);
        assert_eq!(tabs.orientation, TabOrientation::Left);
        assert_eq!(tabs.size, 64);
        assert_eq!(tabs.paginate, Paginate::ByGroup);

        let restore = session
            .saved_spaces
            .iter()
            .find(|snap| snap.id == id)
            .unwrap()
            .restore_tabs();
        crate::fixtures::apply(&mut config.desktop, restore);
        assert_eq!(
            config.desktop.space(id).unwrap().tabs(),
            &TabSettings::default()
        );
    }
}
