//! Applying form edits to the configuration: global edits write it
//! directly, and a space's edits become Commands.

use super::config_pages::{ANIMATION_SETTINGS, CONFIG_SETTINGS};
use super::fold_fields::{NEW_SPACE_FOLD_SETTINGS, fold_edit};
use super::ids::field;
use super::look_pages::{LOOK_SETTINGS, SHADOW_SETTINGS};
use super::pages::{FOLDER_SETTINGS, TAB_SETTINGS, never_hide_edit, parse_patterns, privacy_edit};
use super::session::Session;
use super::setting;
use super::tables::{
    ANIMATION_CARDS, AnimationCard, EDGES, HOTKEY_BINDINGS, LENS_TITLES, is_hotkey_field,
};
use super::view_fields::{NEW_LENS_VIEW_SETTINGS, NEW_SPACE_VIEW_SETTINGS, view_edit};
use super::*;
use super::{FieldEffect, scope_space};
use plinth_core::source::{LensTitle, lens_title};

/// Applies a look-page edit to `look` through its row. `None` when `id` is
/// not a look field.
fn apply_look_field(
    look: &mut SpaceLook,
    id: u32,
    value: &FieldValue,
    system_dark: bool,
) -> Option<FieldEffect> {
    let env = setting::Env {
        system_dark,
        ..setting::Env::default()
    };
    setting::find(LOOK_SETTINGS, id)?.apply(look, value, &env)
}

/// Applies an edit to the global settings.
pub fn apply_field(
    config: &mut Config,
    session: &mut Session,
    id: u32,
    value: FieldValue,
    system_dark: bool,
) -> FieldEffect {
    if let (field::THEMES, FieldValue::Choice(index)) = (id, &value) {
        let Some(theme) = session.theme_file(*index).cloned() else {
            return FieldEffect::None;
        };
        apply_theme_file(config, session, &theme);
        return FieldEffect::Look;
    }
    if let Some(effect) = fonts::apply_font_field(config, id, &value, &session.fonts) {
        return effect;
    }
    let mut look = SpaceLook::from_global(&config.theme, &config.desktop.layout);
    let effect = if let Some(row) = setting::find(CONFIG_SETTINGS, id) {
        let env = setting::Env {
            system_dark,
            ..setting::Env::default()
        };
        row.apply(config, &value, &env).unwrap_or(FieldEffect::None)
    } else if let Some(effect) = apply_look_field(&mut look, id, &value, system_dark) {
        config.theme = look.theme;
        config.desktop.layout.gap = look.gap;
        config.desktop.layout.padding = look.padding;
        config.desktop.layout.title_height = look.title_height;
        effect
    } else if let Some(effect) = apply_new_item_field(&mut config.window, id, &value) {
        effect
    } else {
        match (id, value) {
            (id, FieldValue::Text(text)) if is_hotkey_field(id) => {
                let slot = HOTKEY_BINDINGS
                    .iter()
                    .position(|binding| binding.field == id)
                    .expect("a hotkey field is in the table");
                session.hotkey_texts[slot] = text;
                session.hotkey_errors[slot] = None;
                FieldEffect::Pending
            }
            // Animations play only on what comes next, so every edit waits
            // for Apply.
            (id, value) => {
                if apply_animation_edit(&mut config.window.animations, id, value) {
                    FieldEffect::Pending
                } else {
                    FieldEffect::None
                }
            }
        }
    };
    if effect != FieldEffect::None {
        session.dirty = true;
    }
    effect
}

/// Applies an edit to the view defaults or the shared folding policy through their rows. `None` when `id` is not one of them.
fn apply_new_item_field(
    window: &mut WindowSettings,
    id: u32,
    value: &FieldValue,
) -> Option<FieldEffect> {
    // The defaults' rows read nothing from Windows.
    let env = setting::Env::default();
    if let Some(row) = setting::find(NEW_SPACE_VIEW_SETTINGS, id) {
        row.apply(&mut window.new_space_view, value, &env)
    } else if let Some(row) = setting::find(NEW_LENS_VIEW_SETTINGS, id) {
        row.apply(&mut window.new_lens.view, value, &env)
    } else {
        setting::find(NEW_SPACE_FOLD_SETTINGS, id)?.apply(&mut window.new_space_fold, value, &env)
    }
}

/// Applies an edit to a shadow field (`SHADOW`, `SHADOW_SIZE`, or
/// `SHADOW_OPACITY`) through its row. Returns whether `id` and `value` were
/// one. The settings window and the debug window (ROADMAP D15) both edit
/// through the rows; the debug window edits the global `Theme`, so the row
/// is applied to a look holding it for the moment.
pub fn apply_shadow_edit(theme: &mut Theme, id: u32, value: FieldValue) -> bool {
    let Some(row) = SHADOW_SETTINGS.into_iter().find(|row| row.id == id) else {
        return false;
    };
    let mut look = SpaceLook {
        theme: std::mem::take(theme),
        ..SpaceLook::default()
    };
    // The shadow rows read nothing from the screen.
    let applied = row
        .apply(&mut look, &value, &setting::Env::default())
        .is_some();
    *theme = look.theme;
    applied
}

/// Applies an edit to an animation field: a kind's page, or the startup
/// order and delay. Returns whether `id` and `value` were one. The settings
/// window and the debug window (ROADMAP D14) both edit through it.
pub fn apply_animation_edit(animations: &mut Animations, id: u32, value: FieldValue) -> bool {
    if let Some(row) = setting::find(ANIMATION_SETTINGS, id) {
        // Applying reads nothing from Windows.
        return row
            .apply(animations, &value, &setting::Env::default())
            .is_some();
    }
    animation_card_of(id).is_some_and(|page| apply_animation_field(animations, page, id, value))
}

/// The animation page that owns field `id`, if any.
fn animation_card_of(id: u32) -> Option<&'static AnimationCard> {
    ANIMATION_CARDS
        .iter()
        .find(|page| [page.effect, page.duration, page.detail, page.direction].contains(&id))
}

fn clamp_u16(value: i32, range: (u16, u16)) -> u16 {
    value.clamp(range.0.into(), range.1.into()) as u16
}

/// An edit on an animation page. Returns whether it was one.
fn apply_animation_field(
    animations: &mut Animations,
    page: &AnimationCard,
    id: u32,
    value: FieldValue,
) -> bool {
    let settings = animations.get_mut(page.kind);
    match value {
        FieldValue::Choice(index) if id == page.effect => {
            if let Some(choice) = page.choices().get(index) {
                settings.effect = *choice;
            }
        }
        FieldValue::Choice(index) if id == page.direction => {
            settings.direction = EDGES.get(index).map_or(settings.direction, |entry| entry.0);
        }
        FieldValue::Slider(value) if id == page.duration => {
            settings.duration_ms = clamp_u16(value, DURATION_MS_RANGE);
        }
        FieldValue::Slider(value) if id == page.detail => {
            settings.detail = value.clamp(DETAIL_RANGE.0.into(), DETAIL_RANGE.1.into()) as u8;
        }
        _ => return false,
    }
    true
}

/// The command for an edit on a lens's Folder page, or `None` when the
/// selected scope is not a lens or `id` is another field.
fn lens_edit(
    config: &Config,
    session: &mut Session,
    id: u32,
    value: &FieldValue,
    profile: &Path,
) -> Option<(SpaceId, Command, FieldEffect)> {
    let space = scope_space(config, session).filter(|space| space.is_lens())?;
    if let Some(row) = setting::find(FOLDER_SETTINGS, id) {
        let mut view = space.folder_view()?.clone();
        // The Folder rows read nothing from Windows.
        let effect = row.apply(&mut view, value, &setting::Env::default())?;
        session.dirty = true;
        return Some((
            space.id,
            Command::SetLensView { id: space.id, view },
            effect,
        ));
    }
    let (command, effect) = match (id, value) {
        (field::LENS_SHOW_SYNC_STATUS, FieldValue::Toggle(on)) => {
            if !session.onedrive_lenses.contains(&space.id) {
                return None;
            }
            let mut view = space.folder_view()?.clone();
            view.show_sync_status = *on;
            (
                Command::SetLensView { id: space.id, view },
                FieldEffect::Appearance,
            )
        }
        (field::LENS_SHOW_ONLY | field::LENS_HIDE, FieldValue::Text(text)) => {
            let mut view = space.folder_view()?.clone();
            let patterns = parse_patterns(text);
            if id == field::LENS_SHOW_ONLY {
                view.include = patterns;
            } else {
                view.exclude = patterns;
            }
            session.filter_texts.insert((space.id, id), text.clone());
            (
                Command::SetLensView { id: space.id, view },
                FieldEffect::Lens,
            )
        }
        (field::LENS_TITLE_MODE, FieldValue::Choice(index)) => {
            let (title, _) = LENS_TITLES.get(*index)?;
            let mut next = space.folder_view()?.clone();
            next.title = *title;
            let text = lens_title(&next, space.title(), profile);
            (
                Command::SetLensTitle {
                    id: space.id,
                    title: *title,
                    text,
                },
                FieldEffect::None,
            )
        }
        (field::LENS_TITLE_TEXT, FieldValue::Text(text)) => {
            if space.folder_view()?.title != LensTitle::Custom {
                return None;
            }
            (
                Command::SetLensTitle {
                    id: space.id,
                    title: LensTitle::Custom,
                    text: text.clone(),
                },
                FieldEffect::None,
            )
        }
        _ => return None,
    };
    session.dirty = true;
    Some((space.id, command, effect))
}

/// The command for an edit on a space's Tabs page, through its row. Works on
/// any space or lens, customized or not, because tabs are space chrome
/// outside `SpaceLook`.
fn tabs_edit(
    config: &Config,
    session: &mut Session,
    id: u32,
    value: &FieldValue,
) -> Option<(SpaceId, Command, FieldEffect)> {
    let row = setting::find(TAB_SETTINGS, id)?;
    let space = scope_space(config, session)?;
    let mut tabs = space.tabs().clone();
    // The tab rows read nothing from Windows.
    let effect = row.apply(&mut tabs, value, &setting::Env::default())?;
    session.dirty = true;
    Some((
        space.id,
        Command::SetSpaceTabs { id: space.id, tabs },
        effect,
    ))
}

/// The command for an edit on a space's page: its View page, a look field on
/// a customized space, or a lens page's view or title field. `None` when the
/// selected scope does not fit the field.
pub fn space_edit(
    config: &Config,
    session: &mut Session,
    id: u32,
    value: FieldValue,
    system_dark: bool,
    profile: &Path,
) -> Option<(SpaceId, Command, FieldEffect)> {
    if let Some(edit) = view_edit(config, session, id, &value) {
        return Some(edit);
    }
    if let Some(space) = scope_space(config, session)
        && let Some(mut animations) = space.animations()
        && animation_card_of(id).is_some()
        && apply_animation_edit(&mut animations, id, value.clone())
    {
        session.dirty = true;
        return Some((
            space.id,
            Command::SetSpaceAnimations {
                id: space.id,
                animations: Some(animations),
            },
            FieldEffect::Pending,
        ));
    }
    if let Some(edit) = fold_edit(config, session, id, &value) {
        return Some(edit);
    }
    if let Some(edit) = privacy_edit(config, session, id, &value) {
        return Some(edit);
    }
    if let Some(edit) = never_hide_edit(config, session, id, &value) {
        return Some(edit);
    }
    if let Some(edit) = tabs_edit(config, session, id, &value) {
        return Some(edit);
    }
    if let Some(edit) = lens_edit(config, session, id, &value, profile) {
        return Some(edit);
    }
    if let (field::THEMES, FieldValue::Choice(index)) = (id, &value) {
        let id = scope_space(config, session)?.id;
        let look = session.theme_look(*index)?;
        return apply_space_theme(config, session, look)
            .map(|command| (id, command, FieldEffect::Look));
    }
    let space = scope_space(config, session).filter(|space| space.custom())?;
    let mut look = space
        .look()
        .cloned()
        .unwrap_or_else(|| SpaceLook::from_global(&config.theme, &config.desktop.layout));
    let effect = apply_look_field(&mut look, id, &value, system_dark)?;
    session.dirty = true;
    let command = Command::SetSpaceLook {
        id: space.id,
        custom: true,
        look: Some(look),
    };
    Some((space.id, command, effect))
}

/// The banner controls only the family of settings being viewed.
pub fn toggle_override(config: &Config, session: &mut Session) -> Option<Command> {
    let space = scope_space(config, session)?;
    let id = space.id;
    let command = match session.page {
        Page::SpaceFolding => Command::SetSpaceFold {
            id,
            fold: space
                .fold()
                .is_none()
                .then_some(config.window.new_space_fold),
        },
        Page::Animations => Command::SetSpaceAnimations {
            id,
            animations: space
                .animations()
                .is_none()
                .then_some(config.window.animations),
        },
        page if Page::LOOK.contains(&page) => {
            return customize_space(config, session, !space.custom());
        }
        _ => return None,
    };
    session.dirty = true;
    Some(command)
}

/// The command for the banner's button: customize the selected space, or let
/// it follow All spaces again (keeping its look for later).
pub fn customize_space(config: &Config, session: &mut Session, on: bool) -> Option<Command> {
    let space = scope_space(config, session)?;
    session.dirty = true;
    Some(Command::CustomizeSpace {
        id: space.id,
        on,
        seed: SpaceLook::from_global(&config.theme, &config.desktop.layout),
    })
}

/// The command for a customized space's "Copy from All spaces": a look
/// copied from the shared settings.
pub fn copy_shared_look(config: &Config, session: &mut Session) -> Option<Command> {
    let space = scope_space(config, session).filter(|space| space.custom())?;
    session.dirty = true;
    Some(Command::SetSpaceLook {
        id: space.id,
        custom: true,
        look: Some(SpaceLook::from_global(
            &config.theme,
            &config.desktop.layout,
        )),
    })
}

/// The reset for every space that follows the shared look: the whole default
/// look, item spacing included, and nothing else (`apply_global_theme` keeps
/// Plinth's own color mode).
pub fn reset_appearance(config: &mut Config, session: &mut Session) {
    apply_global_theme(config, session, &SpaceLook::default());
}

/// The look "Save theme…" writes for `scope`: a customized space's own look,
/// or the look the space or All spaces shows now.
pub fn look_to_save(config: &Config, scope: Option<SpaceId>) -> Option<SpaceLook> {
    match scope {
        Some(id) => {
            let space = config.desktop.space(id)?;
            Some(
                space
                    .active_look()
                    .cloned()
                    .unwrap_or_else(|| global_look_for_save(config)),
            )
        }
        None => Some(global_look_for_save(config)),
    }
}

fn global_look_for_save(config: &Config) -> SpaceLook {
    if config.typography == plinth_core::typography::Typography::new() {
        SpaceLook::from_global(&config.theme, &config.desktop.layout)
    } else {
        SpaceLook::from_global_with_typography(
            &config.theme,
            &config.desktop.layout,
            &config.typography,
        )
    }
}

/// Applies a whole `ThemeFile` to the global settings (look, space typography,
/// optional animations, and optional new-space/lens defaults).
pub fn apply_theme_file(
    config: &mut Config,
    session: &mut Session,
    theme: &plinth_config::ThemeFile,
) {
    apply_global_theme(config, session, &theme.look);
    if let Some(animations) = theme.animations {
        config.window.animations = animations.clamped();
    }
    if let Some(defaults) = &theme.defaults {
        if let Some(sb) = defaults.space_status_bar {
            config.window.new_space_view.status_bar = sb;
        }
        if let Some(sb) = defaults.lens_status_bar {
            config.window.new_lens.view.status_bar = sb;
        }
        if let Some(compact) = defaults.compact_view {
            config.window.new_space_view.compact = compact;
            config.window.new_lens.view.compact = compact;
        }
        if let Some(compact) = defaults.compact_fold {
            config.window.new_space_fold.compact = compact;
        }
        if let Some(anchor) = defaults.fold_anchor {
            config.window.new_space_fold.anchor = anchor;
        }
    }
}

/// Applies a whole look to the global settings. `ui_mode` stays as it is: a
/// theme never changes Plinth's own chrome.
pub fn apply_global_theme(config: &mut Config, session: &mut Session, look: &SpaceLook) {
    let look = look.clone().clamped();
    let mut theme = look.theme;
    theme.ui_mode = config.theme.ui_mode;
    config.theme = theme;
    config.desktop.layout.gap = look.gap;
    config.desktop.layout.padding = look.padding;
    config.desktop.layout.title_height = look.title_height;
    config.typography = look.typography.unwrap_or_default();
    session.dirty = true;
}

/// The command that applies a whole look to the selected space, customizing
/// it if it followed All spaces.
pub fn apply_space_theme(
    config: &Config,
    session: &mut Session,
    look: SpaceLook,
) -> Option<Command> {
    let space = scope_space(config, session)?;
    session.dirty = true;
    Some(Command::SetSpaceLook {
        id: space.id,
        custom: true,
        look: Some(look),
    })
}

#[cfg(test)]
mod tests {
    use super::super::tables::{BORDER_SOURCES, LENS_LIMITS, LENS_WINDOWS};
    use super::*;
    use crate::fixtures::{apply, create_lens, create_space};
    use plinth_config::ThemeFile;
    use plinth_core::Color;
    use plinth_core::Rect;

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

    fn config_with_lens(title: &str) -> (Config, SpaceId) {
        let mut config = Config::new();
        let id = create_lens(
            &mut config.desktop,
            title,
            Rect::new(0, 0, 200, 200),
            "C:/Temp/lens-test",
        );
        (config, id)
    }

    #[test]
    fn the_reset_restores_the_whole_look_and_nothing_else() {
        let (mut config, mut session) = setup();
        config.theme.tint_opacity = 10;
        config.theme.ui_mode = ThemeMode::Light;
        config.desktop.layout.gap += 1;
        config.desktop.layout.padding += 1;
        config.desktop.layout.snap += 1;
        let snap = config.desktop.layout.snap;
        reset_appearance(&mut config, &mut session);
        assert_eq!(config.theme.tint_opacity, Theme::default().tint_opacity);
        assert_eq!(config.desktop.layout.gap, GridSpec::default().gap);
        assert_eq!(config.desktop.layout.padding, GridSpec::default().padding);
        assert_eq!(config.theme.ui_mode, ThemeMode::Light);
        assert_eq!(config.desktop.layout.snap, snap);
        assert!(session.dirty);
    }

    #[test]
    fn icon_settings_take_their_choices() {
        let (mut config, mut session) = setup();
        apply_field(
            &mut config,
            &mut session,
            field::NEW_SPACE_ICON,
            FieldValue::Choice(1),
            true,
        );
        assert_eq!(config.window.new_space_icon, NewSpaceIcon::None);
        apply_field(
            &mut config,
            &mut session,
            field::ICON_DOWNLOADS,
            FieldValue::Choice(1),
            true,
        );
        assert_eq!(config.window.icon_downloads, IconDownloads::Allowed);
        apply_field(
            &mut config,
            &mut session,
            field::ICON_DOWNLOADS,
            FieldValue::Choice(2),
            true,
        );
        assert_eq!(config.window.icon_downloads, IconDownloads::Declined);
    }

    #[test]
    fn ui_mode_choice_applies_live() {
        let (mut config, mut session) = setup();
        let effect = apply_field(
            &mut config,
            &mut session,
            field::UI_MODE,
            FieldValue::Choice(1),
            true,
        );
        assert_eq!(effect, FieldEffect::Appearance);
        assert_eq!(config.theme.ui_mode, ThemeMode::Dark);
    }

    #[test]
    fn start_with_windows_is_pending() {
        let (mut config, mut session) = setup();
        let effect = apply_field(
            &mut config,
            &mut session,
            field::START_WITH_WINDOWS,
            FieldValue::Toggle(true),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(config.window.start_with_windows);
    }

    #[test]
    fn each_privacy_choice_shows_at_once_and_cancel_puts_it_back() {
        let (mut config, mut session) = setup();
        for (id, on) in [
            (field::PRIVACY_BLUR_ICONS, false),
            (field::PRIVACY_HIDE_NAMES, false),
            (field::PRIVACY_HIDE_TITLES, true),
            (field::PRIVACY_REVEAL_ON_HOVER, false),
        ] {
            let effect = apply_field(&mut config, &mut session, id, FieldValue::Toggle(on), true);
            assert_eq!(effect, FieldEffect::Appearance, "field {id}");
        }
        assert_eq!(
            config.window.privacy,
            plinth_config::PrivacyChoices {
                blur_icons: false,
                hide_names: false,
                hide_titles: true,
                reveal_on_hover: false,
            }
        );
        session.revert(&mut config);
        assert_eq!(config.window.privacy, Default::default());
    }

    #[test]
    fn zoom_switches_views_is_pending() {
        let (mut config, mut session) = setup();
        let effect = apply_field(
            &mut config,
            &mut session,
            field::ZOOM_SWITCHES_VIEWS,
            FieldValue::Toggle(false),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(!config.window.zoom_switches_views);
    }

    #[test]
    fn type_to_filter_is_pending() {
        let (mut config, mut session) = setup();
        let effect = apply_field(
            &mut config,
            &mut session,
            field::TYPE_TO_FILTER,
            FieldValue::Toggle(true),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(config.window.type_to_filter);
    }

    #[test]
    fn animation_edits_are_pending_and_land_on_their_kind() {
        use plinth_core::animation::{
            DURATION_MS_RANGE, Effect as AnimationEffect, EffectChoice, Kind, StartupOrder,
        };
        let (mut config, mut session) = setup();
        let mut edit = |id, value| apply_field(&mut config, &mut session, id, value, true);
        // Delete lists "Same as startup" first, then None, then Roll.
        assert_eq!(
            edit(field::ANIM_DELETE_EFFECT, FieldValue::Choice(2)),
            FieldEffect::Pending
        );
        assert_eq!(
            edit(field::ANIM_STARTUP_DURATION, FieldValue::Slider(5)),
            FieldEffect::Pending
        );
        assert_eq!(
            edit(field::ANIM_STARTUP_DETAIL, FieldValue::Slider(99)),
            FieldEffect::Pending
        );
        assert_eq!(
            edit(field::ANIM_STARTUP_DIRECTION, FieldValue::Choice(3)),
            FieldEffect::Pending
        );
        assert_eq!(
            edit(field::ANIM_STARTUP_ORDER, FieldValue::Choice(1)),
            FieldEffect::Pending
        );
        assert_eq!(
            edit(field::ANIM_STAGGER, FieldValue::Slider(100)),
            FieldEffect::Pending
        );
        let animations = config.window.animations;
        assert_eq!(
            animations.delete.effect,
            EffectChoice::Effect(AnimationEffect::Roll)
        );
        assert_eq!(animations.startup_exit.duration_ms, DURATION_MS_RANGE.0);
        assert_eq!(animations.startup_exit.detail, 10);
        assert_eq!(
            animations.resolve(Kind::Startup).direction,
            plinth_core::animation::Edge::Left
        );
        assert_eq!(animations.startup, StartupOrder::AllAtOnce);
        assert_eq!(animations.stagger_ms, 100);
        assert!(session.dirty);
    }

    #[test]
    fn fit_to_grid_is_pending() {
        let (mut config, mut session) = setup();
        assert!(config.desktop.layout.fit_to_grid);
        let effect = apply_field(
            &mut config,
            &mut session,
            field::FIT_TO_GRID,
            FieldValue::Toggle(false),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(!config.desktop.layout.fit_to_grid);
    }

    #[test]
    fn snap_to_spaces_is_pending() {
        let (mut config, mut session) = setup();
        assert!(config.window.snap_to_spaces);
        let effect = apply_field(
            &mut config,
            &mut session,
            field::SNAP_TO_SPACES,
            FieldValue::Toggle(false),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(!config.window.snap_to_spaces);
    }

    #[test]
    fn show_measuring_guides_is_pending() {
        let (mut config, mut session) = setup();
        assert!(config.window.show_measuring_guides);
        let effect = apply_field(
            &mut config,
            &mut session,
            field::SHOW_MEASURING_GUIDES,
            FieldValue::Toggle(false),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(!config.window.show_measuring_guides);
    }

    #[test]
    fn take_over_desktop_is_pending() {
        let (mut config, mut session) = setup();
        let effect = apply_field(
            &mut config,
            &mut session,
            field::TAKE_OVER_DESKTOP,
            FieldValue::Toggle(false),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(!config.window.take_over_desktop);
        session.revert(&mut config);
        assert!(config.window.take_over_desktop);
    }

    #[test]
    fn keep_loose_icons_visible_is_pending() {
        let (mut config, mut session) = setup();
        let effect = apply_field(
            &mut config,
            &mut session,
            field::KEEP_LOOSE_ICONS_VISIBLE,
            FieldValue::Toggle(true),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(config.window.keep_loose_icons_visible);
    }

    #[test]
    fn check_for_updates_is_pending() {
        let (mut config, mut session) = setup();
        let effect = apply_field(
            &mut config,
            &mut session,
            field::CHECK_UPDATES,
            FieldValue::Toggle(true),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(config.window.check_for_updates);
    }

    #[test]
    fn install_updates_is_pending() {
        let (mut config, mut session) = setup();
        let effect = apply_field(
            &mut config,
            &mut session,
            field::INSTALL_UPDATES,
            FieldValue::Toggle(true),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(config.window.install_updates);
    }

    #[test]
    fn prerelease_updates_is_pending() {
        let (mut config, mut session) = setup();
        let effect = apply_field(
            &mut config,
            &mut session,
            field::PRERELEASE_UPDATES,
            FieldValue::Toggle(true),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(config.window.prerelease_updates);
    }

    #[test]
    fn preset_choice_applies_live() {
        let (mut config, mut session) = setup();
        assert_eq!(config.theme.preset, Preset::MatchExplorer);
        let effect = apply_field(
            &mut config,
            &mut session,
            field::PRESET,
            FieldValue::Choice(1),
            true,
        );
        assert_eq!(effect, FieldEffect::Layout);
        assert_eq!(config.theme.preset, Preset::Custom);
        assert!(!config.theme.match_explorer());
        apply_field(
            &mut config,
            &mut session,
            field::PRESET,
            FieldValue::Choice(0),
            true,
        );
        assert_eq!(config.theme.preset, Preset::MatchExplorer);
    }

    #[test]
    fn cancel_restores_the_saved_settings() {
        let (mut config, mut session) = setup();
        apply_field(
            &mut config,
            &mut session,
            field::TINT_OPACITY,
            FieldValue::Slider(90),
            true,
        );
        apply_field(
            &mut config,
            &mut session,
            field::START_HIDDEN,
            FieldValue::Toggle(true),
            true,
        );
        session.revert(&mut config);
        assert_eq!(config, Config::new());
    }

    #[test]
    fn enabling_custom_colors_starts_from_the_current_palette() {
        let (mut config, mut session) = setup();
        config.theme.mode = ThemeMode::Light;
        apply_field(
            &mut config,
            &mut session,
            field::CUSTOM_COLORS,
            FieldValue::Toggle(true),
            true,
        );
        assert_eq!(config.theme.tint, Color::rgb(243, 243, 243));
        assert_eq!(config.theme.text, Color::rgb(26, 26, 26));
    }

    #[test]
    fn selection_box_color_and_border_apply_live() {
        let (mut config, mut session) = setup();
        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::MARQUEE_COLOR,
                FieldValue::Color(Color::rgba(10, 20, 30, 0)),
                true,
            ),
            FieldEffect::Appearance
        );
        assert_eq!(config.theme.marquee_color, Color::rgb(10, 20, 30));
        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::MARQUEE_BORDER,
                FieldValue::Toggle(false),
                true,
            ),
            FieldEffect::Appearance
        );
        assert!(!config.theme.show_marquee_border);
    }

    #[test]
    fn hotkey_text_is_pending_until_applied() {
        let (mut config, mut session) = setup();
        let effect = apply_field(
            &mut config,
            &mut session,
            field::HOTKEY,
            FieldValue::Text("Ctrl+Shift+F".into()),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert_eq!(config.window.toggle_hotkey, "Ctrl+Alt+D");
        assert_eq!(session.hotkey_texts[0], "Ctrl+Shift+F");
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            plinth_platform::SpacePreview::default(),
        );
        assert!(form.apply_enabled);
    }

    #[test]
    fn a_second_hotkey_is_staged_like_the_first() {
        let (mut config, mut session) = setup();
        let effect = apply_field(
            &mut config,
            &mut session,
            field::HOTKEY_NEW_SPACE,
            FieldValue::Text("Ctrl+Alt+N".into()),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(config.window.new_space_hotkey.is_empty());
        assert_eq!(session.hotkey_texts[1], "Ctrl+Alt+N");
    }

    #[test]
    fn new_space_defaults_are_pending_and_update_the_config() {
        let (mut config, mut session) = setup();
        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::NEW_SPACE_TITLE,
                FieldValue::Text("Inbox".into()),
                true,
            ),
            FieldEffect::Pending
        );
        assert_eq!(config.window.new_space_title, "Inbox");
        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::NEW_SPACE_WIDTH,
                FieldValue::Slider(320),
                true,
            ),
            FieldEffect::Pending
        );
        assert_eq!(config.window.new_space_width, 320);
        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::NEW_SPACE_HEIGHT,
                FieldValue::Slider(9_000),
                true,
            ),
            FieldEffect::Pending
        );
        assert_eq!(config.window.new_space_height, NEW_SPACE_SIZE_RANGE.1);
        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::NEW_SPACE_LOCKED,
                FieldValue::Toggle(true),
                true,
            ),
            FieldEffect::Pending
        );
        assert!(config.window.new_space_locked);
        let details = VIEW_MODES
            .iter()
            .position(|(mode, ..)| *mode == plinth_core::ViewMode::Details)
            .unwrap();
        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::NEW_SPACE_VIEW_MODE,
                FieldValue::Choice(details),
                true,
            ),
            FieldEffect::Pending
        );
        assert_eq!(
            config.window.new_space_view.mode,
            plinth_core::ViewMode::Details
        );
        for (id, on) in [
            (field::NEW_SPACE_STATUS_BAR, true),
            (field::NEW_SPACE_KEEP_SORTED, true),
        ] {
            assert_eq!(
                apply_field(&mut config, &mut session, id, FieldValue::Toggle(on), true),
                FieldEffect::Pending
            );
        }
        assert!(config.window.new_space_view.status_bar);
        assert!(config.window.new_space_view.keep_sorted);
        assert!(session.dirty);
    }

    #[test]
    fn border_settings_restyle_and_clamp() {
        let (mut config, mut session) = setup();
        let mut set = |id, value| apply_field(&mut config, &mut session, id, value, true);
        assert_eq!(
            set(field::BORDER_WIDTH, FieldValue::Slider(40)),
            FieldEffect::Appearance
        );
        assert_eq!(
            set(field::BORDER_OPACITY, FieldValue::Slider(-5)),
            FieldEffect::Appearance
        );
        assert_eq!(
            set(
                field::BORDER_COLOR,
                FieldValue::Color(Color::rgba(9, 8, 7, 3))
            ),
            FieldEffect::Appearance
        );
        assert_eq!(config.theme.border_width, BORDER_WIDTH_RANGE.1);
        assert_eq!(config.theme.border_opacity, BORDER_OPACITY_RANGE.0);
        assert_eq!(config.theme.border_color, Color::rgb(9, 8, 7));
    }

    #[test]
    fn shadow_settings_restyle_and_clamp() {
        let (mut config, mut session) = setup();
        let mut set = |id, value| apply_field(&mut config, &mut session, id, value, true);
        assert_eq!(
            set(field::SHADOW, FieldValue::Toggle(false)),
            FieldEffect::Appearance
        );
        assert_eq!(
            set(field::SHADOW_SIZE, FieldValue::Slider(100)),
            FieldEffect::Appearance
        );
        assert_eq!(
            set(field::SHADOW_OPACITY, FieldValue::Slider(-5)),
            FieldEffect::Appearance
        );
        assert!(!config.theme.show_shadow);
        assert_eq!(config.theme.shadow_size, SHADOW_SIZE_RANGE.1);
        assert_eq!(config.theme.shadow_opacity, SHADOW_OPACITY_RANGE.0);
    }

    #[test]
    fn choosing_a_custom_border_starts_from_the_one_on_screen() {
        let (mut config, mut session) = setup();
        let before = config.theme.palette(false).border;
        let custom = BORDER_SOURCES
            .iter()
            .position(|(source, _)| *source == BorderSource::Custom)
            .unwrap();
        apply_field(
            &mut config,
            &mut session,
            field::BORDER_SOURCE,
            FieldValue::Choice(custom),
            false,
        );
        assert_eq!(config.theme.border_source, BorderSource::Custom);
        assert_eq!(config.theme.border_color, before.with_alpha(255));
        assert_eq!(
            config.theme.palette(false).border,
            before.with_alpha(config.theme.palette(false).border.a)
        );
    }

    #[test]
    fn slider_values_are_clamped() {
        let (mut config, mut session) = setup();
        apply_field(
            &mut config,
            &mut session,
            field::TITLE_SHADING,
            FieldValue::Slider(250),
            true,
        );
        assert_eq!(config.theme.title_shading, 100);
    }

    #[test]
    fn grid_sliders_report_a_layout_effect_and_clamp() {
        let (mut config, mut session) = setup();
        let effect = apply_field(
            &mut config,
            &mut session,
            field::GRID_GAP,
            FieldValue::Slider(30),
            true,
        );
        assert_eq!(effect, FieldEffect::Layout);
        assert_eq!(config.desktop.layout.gap, 24);
        apply_field(
            &mut config,
            &mut session,
            field::GRID_PADDING,
            FieldValue::Slider(4),
            true,
        );
        assert_eq!(config.desktop.layout.padding, 4);
    }

    #[test]
    fn icon_size_reports_a_layout_effect_and_clamps() {
        let (mut config, mut session) = setup();
        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::ICON_SIZE,
                FieldValue::Slider(150),
                true,
            ),
            FieldEffect::Layout
        );
        assert_eq!(config.theme.icon_size, 150);
        apply_field(
            &mut config,
            &mut session,
            field::ICON_SIZE,
            FieldValue::Slider(10),
            true,
        );
        assert_eq!(config.theme.icon_size, 50);
        apply_field(
            &mut config,
            &mut session,
            field::ICON_SIZE,
            FieldValue::Slider(500),
            true,
        );
        assert_eq!(config.theme.icon_size, 200);
    }

    #[test]
    fn overlay_size_reports_an_appearance_effect_and_clamps() {
        let (mut config, mut session) = setup();
        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::OVERLAY_SIZE,
                FieldValue::Slider(60),
                true,
            ),
            FieldEffect::Appearance
        );
        assert_eq!(config.theme.overlay_size, 60);
        apply_field(
            &mut config,
            &mut session,
            field::OVERLAY_SIZE,
            FieldValue::Slider(0),
            true,
        );
        assert_eq!(config.theme.overlay_size, OVERLAY_SIZE_RANGE.0);
        apply_field(
            &mut config,
            &mut session,
            field::OVERLAY_SIZE,
            FieldValue::Slider(250),
            true,
        );
        assert_eq!(config.theme.overlay_size, OVERLAY_SIZE_RANGE.1);
    }

    #[test]
    fn label_style_edits_apply_live_and_clamp() {
        let (mut config, mut session) = setup();
        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::LABEL_LINES,
                FieldValue::Choice(0),
                true,
            ),
            FieldEffect::Appearance
        );
        assert_eq!(config.theme.label_lines, 1);
        apply_field(
            &mut config,
            &mut session,
            field::LABEL_SIZE,
            FieldValue::Slider(200),
            true,
        );
        assert_eq!(config.theme.label_size, 160);
        apply_field(
            &mut config,
            &mut session,
            field::LABEL_SHADOW,
            FieldValue::Choice(2),
            true,
        );
        assert_eq!(config.theme.label_shadow, LabelShadow::Off);
    }

    #[test]
    fn space_edits_become_commands_and_leave_the_global_theme_alone() {
        let (mut config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        let edit = |config: &Config, session: &mut Session| {
            space_edit(
                config,
                session,
                field::ICON_SIZE,
                FieldValue::Slider(150),
                true,
                Path::new("C:/Users/me"),
            )
        };
        assert!(edit(&config, &mut session).is_none(), "follows All spaces");

        let seed = SpaceLook::from_global(&config.theme, &config.desktop.layout);
        apply(
            &mut config.desktop,
            Command::CustomizeSpace { id, on: true, seed },
        );
        let (space, command, effect) = edit(&config, &mut session).unwrap();
        assert_eq!(space, id);
        assert_eq!(effect, FieldEffect::Layout);
        assert!(session.dirty);
        match command {
            Command::SetSpaceLook {
                custom: true,
                look: Some(look),
                ..
            } => {
                assert_eq!(look.theme.icon_size, 150);
                assert_eq!(look.theme.tint_opacity, config.theme.tint_opacity);
            }
            other => panic!("expected SetSpaceLook, got {other:?}"),
        }
        assert_eq!(config.theme.icon_size, 100);
        assert!(
            space_edit(
                &config,
                &mut session,
                field::HOTKEY,
                FieldValue::Text("x".into()),
                true,
                Path::new(""),
            )
            .is_none(),
            "General is Plinth's"
        );
    }

    #[test]
    fn each_privacy_switch_sends_its_own_command() {
        let (mut config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        let mut edit = |config: &Config, field: u32| {
            space_edit(
                config,
                &mut session,
                field,
                FieldValue::Toggle(true),
                true,
                Path::new("C:/Users/me"),
            )
            .unwrap()
        };
        let (space, command, effect) = edit(&config, field::PRIVACY_MODE);
        assert_eq!(space, id);
        assert_eq!(effect, FieldEffect::Appearance);
        assert_eq!(command, Command::SetSpacePrivacy { id, on: true });
        apply(&mut config.desktop, command);

        // Privacy mode is on now, and stays as it is.
        let (_, command, _) = edit(&config, field::PRIVACY_EXCLUDE_CAPTURE);
        assert_eq!(command, Command::SetSpaceExcludeCapture { id, on: true });
    }

    #[test]
    fn a_filter_field_sets_the_lens_lists_and_keeps_the_text_as_typed() {
        let (config, lens) = config_with_lens("Downloads");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(lens), ScopeKind::Lens);
        let typed = " *.pdf;  *.docx; ";
        let (id, command, effect) = space_edit(
            &config,
            &mut session,
            field::LENS_SHOW_ONLY,
            FieldValue::Text(typed.into()),
            true,
            Path::new(""),
        )
        .expect("the filter field has a command");
        assert_eq!(id, lens);
        assert_eq!(effect, FieldEffect::Lens);
        let Command::SetLensView { view, .. } = command else {
            panic!("expected SetLensView, got {command:?}");
        };
        assert_eq!(view.include, ["*.pdf", "*.docx"]);
        assert!(view.exclude.is_empty());
        assert_eq!(
            session
                .filter_texts
                .get(&(lens, field::LENS_SHOW_ONLY))
                .map(String::as_str),
            Some(typed),
            "the form shows the text back unchanged"
        );

        let (_, command, _) = space_edit(
            &config,
            &mut session,
            field::LENS_HIDE,
            FieldValue::Text("*.tmp".into()),
            true,
            Path::new(""),
        )
        .unwrap();
        let Command::SetLensView { view, .. } = command else {
            panic!("expected SetLensView, got {command:?}");
        };
        assert_eq!(view.exclude, ["*.tmp"]);
    }

    #[test]
    fn the_smart_lens_choices_become_set_lens_view() {
        let (config, lens) = config_with_lens("Downloads");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(lens), ScopeKind::Lens);
        let mut choose = |id, index| {
            let (_, command, effect) = space_edit(
                &config,
                &mut session,
                id,
                FieldValue::Choice(index),
                true,
                Path::new(""),
            )
            .expect("the choice has a command");
            assert_eq!(effect, FieldEffect::Lens);
            let Command::SetLensView { view, .. } = command else {
                panic!("expected SetLensView, got {command:?}");
            };
            view
        };
        assert_eq!(choose(field::LENS_LIMIT, 2).limit, LENS_LIMITS[2]);
        assert_eq!(
            choose(field::LENS_MODIFIED, 2).modified_within_days,
            LENS_WINDOWS[2]
        );
    }

    #[test]
    fn the_lens_hidden_toggle_becomes_set_lens_view() {
        let (mut config, lens) = config_with_lens("Downloads");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(lens), ScopeKind::Lens);
        let (id, command, effect) = space_edit(
            &config,
            &mut session,
            field::LENS_SHOW_HIDDEN,
            FieldValue::Toggle(true),
            true,
            Path::new(""),
        )
        .expect("the lens toggle has a command");
        assert_eq!(id, lens);
        assert_eq!(effect, FieldEffect::Lens);
        assert!(session.dirty);
        let Command::SetLensView {
            id: command_id,
            view,
        } = command
        else {
            panic!("expected SetLensView, got {command:?}");
        };
        assert_eq!(command_id, lens);
        assert!(view.show_hidden);
        apply(&mut config.desktop, Command::SetLensView { id, view });
        assert!(
            config
                .desktop
                .space(lens)
                .unwrap()
                .folder_view()
                .unwrap()
                .show_hidden
        );

        let (config, space) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(space), ScopeKind::Space);
        assert!(
            space_edit(
                &config,
                &mut session,
                field::LENS_SHOW_HIDDEN,
                FieldValue::Toggle(true),
                true,
                Path::new(""),
            )
            .is_none(),
            "a normal space has no Lens page"
        );
    }

    #[test]
    fn the_lens_sync_status_toggle_becomes_set_lens_view_only_for_onedrive() {
        let (mut config, lens) = config_with_lens("OneDrive");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(lens), ScopeKind::Lens);

        // Ignored when the lens is not a OneDrive lens.
        assert!(
            space_edit(
                &config,
                &mut session,
                field::LENS_SHOW_SYNC_STATUS,
                FieldValue::Toggle(false),
                true,
                Path::new(""),
            )
            .is_none()
        );

        // OneDrive lens emits SetLensView with FieldEffect::Appearance and restores on Cancel.
        session.onedrive_lenses.insert(lens);
        let snapshot = session
            .saved_spaces
            .iter()
            .find(|saved| saved.id == lens)
            .unwrap()
            .clone();
        let (id, command, effect) = space_edit(
            &config,
            &mut session,
            field::LENS_SHOW_SYNC_STATUS,
            FieldValue::Toggle(false),
            true,
            Path::new(""),
        )
        .expect("OneDrive lens toggle produces SetLensView");
        assert_eq!((id, effect), (lens, FieldEffect::Appearance));
        assert!(session.dirty);
        apply(&mut config.desktop, command);
        assert!(
            !config
                .desktop
                .space(lens)
                .unwrap()
                .folder_view()
                .unwrap()
                .show_sync_status
        );

        apply(&mut config.desktop, snapshot.restore_folder().unwrap());
        assert!(
            config
                .desktop
                .space(lens)
                .unwrap()
                .folder_view()
                .unwrap()
                .show_sync_status
        );

        // Normal space ignores the field even if present in onedrive_lenses.
        let (config, space) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(space), ScopeKind::Space);
        assert!(
            space_edit(
                &config,
                &mut session,
                field::LENS_SHOW_SYNC_STATUS,
                FieldValue::Toggle(false),
                true,
                Path::new(""),
            )
            .is_none()
        );
    }

    #[test]
    fn the_lens_resize_toggle_becomes_set_lens_view() {
        let (mut config, lens) = config_with_lens("Downloads");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(lens), ScopeKind::Lens);
        let (id, command, effect) = space_edit(
            &config,
            &mut session,
            field::LENS_RESIZE_TO_FIT,
            FieldValue::Toggle(true),
            true,
            Path::new(""),
        )
        .expect("the resize toggle has a command");
        assert_eq!((id, effect), (lens, FieldEffect::None));
        let rect = config.desktop.space(lens).unwrap().rect();
        assert!(config.desktop.space(lens).unwrap().keeps_size());
        apply(&mut config.desktop, command);
        let space = config.desktop.space(lens).unwrap();
        assert!(!space.keeps_size());
        assert_eq!(space.rect(), rect, "the toggle itself resizes nothing");
    }

    #[test]
    fn the_lens_title_choices_become_set_lens_title() {
        let (mut config, lens) = config_with_lens("Downloads");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(lens), ScopeKind::Lens);
        let profile = Path::new(r"C:\Users\me");
        assert!(
            space_edit(
                &config,
                &mut session,
                field::LENS_TITLE_TEXT,
                FieldValue::Text("x".into()),
                true,
                profile,
            )
            .is_none(),
            "the custom title is only editable in Custom mode"
        );

        apply(
            &mut config.desktop,
            Command::SetLensFolder {
                id: lens,
                path: r"C:\Users\me\Documents\Work".into(),
                title: "Work".into(),
            },
        );
        let (id, command, effect) = space_edit(
            &config,
            &mut session,
            field::LENS_TITLE_MODE,
            FieldValue::Choice(1),
            true,
            profile,
        )
        .unwrap();
        assert_eq!(id, lens);
        assert_eq!(effect, FieldEffect::None);
        let Command::SetLensTitle { title, text, .. } = command else {
            panic!("expected SetLensTitle, got {command:?}");
        };
        assert_eq!(title, LensTitle::ProfilePath);
        assert_eq!(text, r"Documents\Work");
        apply(
            &mut config.desktop,
            Command::SetLensTitle { id, title, text },
        );

        let (id, command, _) = space_edit(
            &config,
            &mut session,
            field::LENS_TITLE_MODE,
            FieldValue::Choice(3),
            true,
            profile,
        )
        .unwrap();
        let Command::SetLensTitle { title, text, .. } = command else {
            panic!("expected SetLensTitle, got {command:?}");
        };
        assert_eq!(title, LensTitle::Custom);
        assert_eq!(
            text, r"Documents\Work",
            "Custom starts from the current text"
        );
        apply(
            &mut config.desktop,
            Command::SetLensTitle { id, title, text },
        );

        let (id, command, effect) = space_edit(
            &config,
            &mut session,
            field::LENS_TITLE_TEXT,
            FieldValue::Text("Mine".into()),
            true,
            profile,
        )
        .unwrap();
        assert_eq!(effect, FieldEffect::None);
        let Command::SetLensTitle { title, text, .. } = command else {
            panic!("expected SetLensTitle, got {command:?}");
        };
        assert_eq!(title, LensTitle::Custom);
        assert_eq!(text, "Mine");
        apply(
            &mut config.desktop,
            Command::SetLensTitle { id, title, text },
        );
        assert_eq!(config.desktop.space(lens).unwrap().title(), "Mine");
    }

    #[test]
    fn customizing_seeds_from_global_and_copy_shared_look_copies_it() {
        let (mut config, id) = config_with_space("Work");
        config.theme.corner_radius = 4;
        let mut session = Session::new(&config);
        assert!(
            customize_space(&config, &mut session, true).is_none(),
            "All spaces"
        );
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        match customize_space(&config, &mut session, true) {
            Some(Command::CustomizeSpace {
                id: target,
                on,
                seed,
            }) => {
                assert_eq!(target, id);
                assert!(on);
                assert_eq!(seed.theme.corner_radius, 4);
            }
            other => panic!("expected CustomizeSpace, got {other:?}"),
        }
        assert!(
            copy_shared_look(&config, &mut session).is_none(),
            "not customized"
        );
        let seed = SpaceLook::from_global(&config.theme, &config.desktop.layout);
        apply(
            &mut config.desktop,
            Command::CustomizeSpace { id, on: true, seed },
        );
        assert!(matches!(
            copy_shared_look(&config, &mut session),
            Some(Command::SetSpaceLook { custom: true, look: Some(look), .. })
                if look.theme.corner_radius == 4
        ));
    }

    /// A theme that differs from the defaults in the look and the grid.
    fn sunset() -> SpaceLook {
        SpaceLook {
            theme: Theme {
                tint_opacity: 42,
                icon_size: 150,
                ..Theme::default()
            },
            gap: 3,
            padding: 7,
            ..SpaceLook::default()
        }
    }

    fn add_theme(session: &mut Session, look: SpaceLook) {
        session.themes.push(ThemeFile::new("Sunset", look));
    }

    #[test]
    fn a_theme_list_choice_writes_the_whole_global_look() {
        let (mut config, mut session) = setup();
        add_theme(&mut session, sunset());
        let ui_mode = config.theme.ui_mode;

        let effect = apply_field(
            &mut config,
            &mut session,
            field::THEMES,
            FieldValue::Choice(1),
            true,
        );

        assert_eq!(effect, FieldEffect::Look);
        assert_eq!(config.theme.tint_opacity, 42);
        assert_eq!(config.theme.icon_size, 150);
        assert_eq!(config.desktop.layout.gap, 3);
        assert_eq!(config.desktop.layout.padding, 7);
        assert_eq!(config.theme.ui_mode, ui_mode, "chrome mode stays");
        assert!(session.dirty);
    }

    #[test]
    fn the_choose_a_theme_row_changes_nothing() {
        let (mut config, mut session) = setup();
        add_theme(&mut session, sunset());

        let effect = apply_field(
            &mut config,
            &mut session,
            field::THEMES,
            FieldValue::Choice(0),
            true,
        );

        assert_eq!(effect, FieldEffect::None);
        assert_eq!(config.theme, Theme::default());
    }

    #[test]
    fn cancel_undoes_a_theme_load() {
        let (mut config, mut session) = setup();
        add_theme(&mut session, sunset());
        let before = config.clone();

        apply_field(
            &mut config,
            &mut session,
            field::THEMES,
            FieldValue::Choice(1),
            true,
        );
        session.revert(&mut config);

        assert_eq!(config.theme, before.theme);
        assert_eq!(config.desktop.layout, before.desktop.layout);
    }

    #[test]
    fn a_theme_list_choice_customizes_the_selected_space() {
        let (mut config, id) = config_with_space("Work");
        let seed = SpaceLook::from_global(&config.theme, &config.desktop.layout);
        apply(
            &mut config.desktop,
            Command::CustomizeSpace { id, on: true, seed },
        );
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        add_theme(&mut session, sunset());

        let (space, command, effect) = space_edit(
            &config,
            &mut session,
            field::THEMES,
            FieldValue::Choice(1),
            true,
            Path::new(""),
        )
        .unwrap();

        assert_eq!(space, id);
        assert_eq!(effect, FieldEffect::Look);
        assert_eq!(
            command,
            Command::SetSpaceLook {
                id,
                custom: true,
                look: Some(sunset())
            }
        );
    }

    #[test]
    fn a_theme_customizes_a_space_that_followed_global() {
        let (config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        add_theme(&mut session, sunset());
        assert!(!config.desktop.space(id).unwrap().custom());

        let (space, command, effect) = space_edit(
            &config,
            &mut session,
            field::THEMES,
            FieldValue::Choice(1),
            true,
            Path::new(""),
        )
        .unwrap();

        assert_eq!(space, id);
        assert_eq!(effect, FieldEffect::Look);
        assert_eq!(
            command,
            Command::SetSpaceLook {
                id,
                custom: true,
                look: Some(sunset())
            }
        );
    }

    #[test]
    fn saving_a_space_that_follows_global_writes_the_look_it_shows() {
        let (mut config, id) = config_with_space("Work");
        config.theme.tint_opacity = 77;
        apply(
            &mut config.desktop,
            Command::SetSpaceLook {
                id,
                custom: false,
                look: Some(sunset()),
            },
        );

        let saved = look_to_save(&config, Some(id)).unwrap();
        assert_eq!(saved.theme.tint_opacity, 77, "the retained look is ignored");
        assert_eq!(
            look_to_save(&config, None).unwrap(),
            SpaceLook::from_global(&config.theme, &config.desktop.layout)
        );
    }

    #[test]
    fn saving_a_customized_space_writes_its_own_look() {
        let (mut config, id) = config_with_space("Work");
        let seed = SpaceLook::from_global(&config.theme, &config.desktop.layout);
        apply(
            &mut config.desktop,
            Command::CustomizeSpace { id, on: true, seed },
        );
        apply(
            &mut config.desktop,
            Command::SetSpaceLook {
                id,
                custom: true,
                look: Some(sunset()),
            },
        );

        assert_eq!(look_to_save(&config, Some(id)), Some(sunset()));
    }

    #[test]
    fn behavior_overrides_are_independent_and_preview_saves_keep_the_baseline() {
        let (mut config, id) = config_with_space("Work");
        config.window.new_space_fold.compact = true;
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        let toggle = |config: &mut Config, session: &mut Session, page| {
            session.select_page(page);
            let command = toggle_override(config, session).unwrap();
            apply(&mut config.desktop, command);
        };
        toggle(&mut config, &mut session, Page::SpaceFolding);
        config.window.new_space_fold.compact = false;
        toggle(&mut config, &mut session, Page::Animations);
        let (_, cmd, effect) = space_edit(
            &config,
            &mut session,
            field::ANIM_FOLD_DURATION,
            FieldValue::Slider(490),
            true,
            Path::new(""),
        )
        .unwrap();
        assert_eq!(effect, FieldEffect::Pending);
        apply(&mut config.desktop, cmd);
        let original = config.desktop.space(id).unwrap().clone();
        assert!(!original.custom());
        assert!(original.fold().unwrap().compact);
        assert_eq!(original.animations().unwrap().fold.duration_ms, 490);
        assert_ne!(config.window.animations.fold.duration_ms, 490);
        session.resnapshot(&original);
        session.swap_global(&mut config);
        let saved = config.desktop.space(id).unwrap();
        assert_eq!(saved.animations(), None);
        assert_eq!(saved.fold(), None);
        session.swap_global(&mut config);
        assert_eq!(config.desktop.space(id).unwrap(), &original);
        session.commit(&config);
        toggle(&mut config, &mut session, Page::SpaceFolding);
        assert_eq!(config.desktop.space(id).unwrap().fold(), None);
        assert_eq!(
            config.desktop.space(id).unwrap().animations(),
            original.animations()
        );
        toggle(&mut config, &mut session, Page::Animations);
        assert_eq!(config.desktop.space(id).unwrap().animations(), None);
        let saved = &session.saved_spaces[0];
        apply(&mut config.desktop, saved.restore_fold());
        apply(&mut config.desktop, saved.restore_animations());
        assert_eq!(config.desktop.space(id).unwrap(), &original);
    }

    #[test]
    fn fold_settings_fields_update_theme_and_shared_and_individual_behavior() {
        let (mut config, id) = config_with_space("Work");
        let mut session = Session::new(&config);

        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::THEME_FOLD_BUTTON,
                FieldValue::Choice(1),
                true,
            ),
            FieldEffect::Appearance
        );
        assert_eq!(config.theme.fold_button, FoldButtonVisibility::Always);

        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::NEW_SPACE_FOLD_OPEN_MODE,
                FieldValue::Choice(1),
                true,
            ),
            FieldEffect::Appearance
        );
        assert_eq!(config.window.new_space_fold.open_mode, FoldOpenMode::Hover);

        assert_eq!(
            apply_field(
                &mut config,
                &mut session,
                field::NEW_SPACE_FOLD_COMPACT,
                FieldValue::Toggle(true),
                true,
            ),
            FieldEffect::Appearance
        );
        assert!(config.window.new_space_fold.compact);

        session.select_scope(Scope::Space(id), ScopeKind::Space);
        apply(
            &mut config.desktop,
            Command::SetSpaceFold {
                id,
                fold: Some(Default::default()),
            },
        );
        let (target_id, cmd, effect) = space_edit(
            &config,
            &mut session,
            field::SPACE_FOLD_ANCHOR,
            FieldValue::Choice(2),
            true,
            Path::new(""),
        )
        .unwrap();
        assert_eq!(target_id, id);
        assert_eq!(effect, FieldEffect::Appearance);
        assert_eq!(
            cmd,
            Command::SetSpaceFold {
                id,
                fold: Some(plinth_core::fold::FoldSettings {
                    anchor: FoldAnchor::Right,
                    ..Default::default()
                }),
            }
        );
    }

    #[test]
    fn view_thumbnails_choice_applies_and_cancel_restores() {
        let (mut config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);

        for (index, expected) in [
            (1, Thumbnails::Show),
            (2, Thumbnails::Hide),
            (0, Thumbnails::Automatic),
        ] {
            let (space, command, effect) = space_edit(
                &config,
                &mut session,
                field::VIEW_THUMBNAILS,
                FieldValue::Choice(index),
                true,
                Path::new(""),
            )
            .unwrap();
            assert_eq!(space, id);
            assert_eq!(effect, FieldEffect::Layout);
            assert!(
                config.desktop.apply(command, Rect::default()).is_applied(),
                "{expected:?}"
            );
            assert_eq!(
                config.desktop.space(id).unwrap().view().thumbnails,
                expected
            );
        }

        let (space, command, _) = space_edit(
            &config,
            &mut session,
            field::VIEW_THUMBNAILS,
            FieldValue::Choice(2),
            true,
            Path::new(""),
        )
        .unwrap();
        assert_eq!(space, id);
        assert!(config.desktop.apply(command, Rect::default()).is_applied());
        assert_eq!(
            config.desktop.space(id).unwrap().view().thumbnails,
            Thumbnails::Hide
        );

        session.revert(&mut config);
        apply(&mut config.desktop, session.saved_spaces[0].restore_view());
        assert_eq!(
            config.desktop.space(id).unwrap().view().thumbnails,
            Thumbnails::Automatic
        );
    }

    #[test]
    fn space_never_hide_edit_emits_command_and_cancel_restores() {
        let (mut config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.select_scope(Scope::Space(id), ScopeKind::Space);

        let (target_id, command, effect) = space_edit(
            &config,
            &mut session,
            field::SPACE_NEVER_HIDE,
            FieldValue::Toggle(true),
            true,
            Path::new(""),
        )
        .unwrap();
        assert_eq!(target_id, id);
        assert_eq!(effect, FieldEffect::Appearance);
        assert_eq!(command, Command::SetSpaceNeverHide { id, on: true });
        assert!(session.dirty);
        assert!(config.desktop.apply(command, Rect::default()).is_applied());
        assert!(config.desktop.space(id).unwrap().never_hide());

        apply(
            &mut config.desktop,
            session.saved_spaces[0].restore_never_hide(),
        );
        assert!(!config.desktop.space(id).unwrap().never_hide());
    }

    #[test]
    fn builtin_theme_picker_syncs_title_height_typography_defaults_and_reverts_on_cancel() {
        use plinth_core::typography::Typography;

        let (mut config, id) = config_with_space("Work");
        let mut session = Session::new(&config);
        session.themes = ThemeFile::builtins();

        // Applying Windows 95-98 updates theme, layout.title_height, typography,
        // and optional theme defaults/animations.
        let mut win98 = ThemeFile::resolve(Path::new("Windows 95-98")).unwrap();
        let custom_anim = plinth_core::animation::Animations {
            stagger_ms: 42,
            ..plinth_core::animation::Animations::default()
        };
        win98.animations = Some(custom_anim);
        win98.defaults = Some(plinth_core::ThemeDefaults {
            space_status_bar: Some(true),
            lens_status_bar: Some(false),
            compact_view: Some(true),
            compact_fold: Some(true),
            fold_anchor: Some(plinth_core::fold::FoldAnchor::Center),
        });

        apply_theme_file(&mut config, &mut session, &win98);
        assert_eq!(config.desktop.layout.title_height, win98.look.title_height);
        assert_eq!(Some(config.typography.clone()), win98.look.typography);
        assert_eq!(config.window.animations.stagger_ms, 42);
        assert!(config.window.new_space_view.status_bar);
        assert!(!config.window.new_lens.view.status_bar);
        assert!(config.window.new_space_view.compact);
        assert!(config.window.new_space_fold.compact);
        assert_eq!(
            config.window.new_space_fold.anchor,
            plinth_core::fold::FoldAnchor::Center
        );
        assert_ne!(config.typography, Typography::new());
        assert_eq!(
            look_to_save(&config, None).unwrap().typography,
            Some(config.typography.clone())
        );

        // Cancel puts back every changed setting, leaving custom spaces untouched.
        session.revert(&mut config);
        assert_eq!(
            config.desktop.layout.title_height,
            plinth_core::space::DEFAULT_TITLE_HEIGHT
        );
        assert_eq!(config.typography, Typography::new());
        assert_eq!(
            config.window.animations,
            plinth_core::animation::Animations::default()
        );
        assert!(!config.window.new_space_view.status_bar);

        // Single-space theme leaves global settings alone.
        session.select_scope(Scope::Space(id), ScopeKind::Space);
        let xp = ThemeFile::resolve(Path::new("Windows XP")).unwrap();
        let cmd = apply_space_theme(&config, &mut session, xp.look.clone()).unwrap();
        assert!(config.desktop.apply(cmd, Rect::default()).is_applied());
        assert_eq!(config.typography, Typography::new());
        assert_eq!(config.desktop.space(id).unwrap().look().unwrap(), &xp.look);
    }
}
