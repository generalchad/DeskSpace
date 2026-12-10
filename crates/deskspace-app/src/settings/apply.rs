//! Applying form edits to the configuration: global edits write it
//! directly, and a space's edits become Commands.

use super::fold_fields::{NEW_SPACE_FOLD_IDS, apply_fold_field, fold_edit};
use super::ids::field;
use super::look_pages::LOOK_SETTINGS;
use super::pages::parse_patterns;
use super::session::Session;
use super::setting;
use super::tables::{
    ANIMATION_CARDS, AnimationCard, BACKDROPS, BORDER_SOURCES, EDGES, EXTENSIONS_OPTIONS,
    FOLD_BUTTON_VISIBILITIES, HOTKEY_BINDINGS, ICON_DOWNLOAD_OPTIONS, LABEL_LINES_OPTIONS,
    LABEL_SHADOW_OPTIONS, LENS_TITLES, MODES, NEW_SPACE_ICON_OPTIONS, PRESETS, STARTUP_ORDERS,
    TAB_ORIENTATIONS, TAB_PAGINATE_OPTIONS, THUMBNAILS_OPTIONS, is_hotkey_field,
};
use super::tables::{LENS_LIMITS, LENS_WINDOWS, values_with};
use super::tables::{group_from_choice, group_with_order, sort_keys};
use super::*;
use super::{FieldEffect, scope_space};
use deskspace_core::source::{LensTitle, lens_title};

/// Applies a look-page edit to `look`. `None` when `id` is not a look field.
fn apply_look_field(
    look: &mut SpaceLook,
    id: u32,
    value: &FieldValue,
    system_dark: bool,
) -> Option<FieldEffect> {
    if let Some(row) = setting::find(LOOK_SETTINGS, id) {
        return row.apply(look, value);
    }
    let theme = &mut look.theme;
    Some(match (id, value) {
        (field::MODE, FieldValue::Choice(index)) => {
            theme.mode = MODES.get(*index).map_or(theme.mode, |entry| entry.0);
            FieldEffect::Appearance
        }
        (field::BACKDROP, FieldValue::Choice(index)) => {
            theme.backdrop = BACKDROPS
                .get(*index)
                .map_or(theme.backdrop, |entry| entry.0);
            FieldEffect::Appearance
        }
        (field::CORNERS, FieldValue::Slider(radius)) => {
            theme.corner_radius = (*radius).clamp(0, corner::MAX.into()) as u8;
            FieldEffect::Appearance
        }
        (field::TINT_OPACITY, FieldValue::Slider(value)) => {
            theme.tint_opacity =
                (*value).clamp(TINT_OPACITY_RANGE.0.into(), TINT_OPACITY_RANGE.1.into()) as u8;
            FieldEffect::Appearance
        }
        (field::TITLE_SHADING, FieldValue::Slider(value)) => {
            theme.title_shading =
                (*value).clamp(TITLE_SHADING_RANGE.0.into(), TITLE_SHADING_RANGE.1.into()) as u8;
            FieldEffect::Appearance
        }
        (field::BORDER, FieldValue::Toggle(on)) => {
            theme.show_border = *on;
            FieldEffect::Appearance
        }
        (field::BORDER_WIDTH, FieldValue::Slider(value)) => {
            theme.border_width =
                (*value).clamp(BORDER_WIDTH_RANGE.0.into(), BORDER_WIDTH_RANGE.1.into()) as u8;
            FieldEffect::Appearance
        }
        (field::BORDER_SOURCE, FieldValue::Choice(index)) => {
            let source = BORDER_SOURCES
                .get(*index)
                .map_or(theme.border_source, |entry| entry.0);
            if source == BorderSource::Custom && theme.border_source != BorderSource::Custom {
                // Start from the border on screen rather than a stale color.
                theme.border_color = theme.palette(system_dark).border.with_alpha(255);
            }
            theme.border_source = source;
            FieldEffect::Appearance
        }
        (field::BORDER_COLOR, FieldValue::Color(color)) => {
            theme.border_color = color.with_alpha(255);
            FieldEffect::Appearance
        }
        (field::BORDER_OPACITY, FieldValue::Slider(value)) => {
            theme.border_opacity =
                (*value).clamp(BORDER_OPACITY_RANGE.0.into(), BORDER_OPACITY_RANGE.1.into()) as u8;
            FieldEffect::Appearance
        }
        (id, value) if apply_shadow_edit(theme, id, value.clone()) => FieldEffect::Appearance,
        (field::PRESET, FieldValue::Choice(index)) => {
            theme.preset = PRESETS.get(*index).map_or(theme.preset, |entry| entry.0);
            // Mirroring also imports Explorer's icon size and item spacing, so
            // the grid has to re-flow, not just restyle.
            FieldEffect::Layout
        }
        (field::LABEL_LINES, FieldValue::Choice(index)) => {
            theme.label_lines = LABEL_LINES_OPTIONS
                .get(*index)
                .map_or(theme.label_lines, |entry| entry.0);
            FieldEffect::Appearance
        }
        (field::LABEL_SIZE, FieldValue::Slider(value)) => {
            theme.label_size =
                (*value).clamp(LABEL_SIZE_RANGE.0.into(), LABEL_SIZE_RANGE.1.into()) as u8;
            FieldEffect::Appearance
        }
        (field::LABEL_SHADOW, FieldValue::Choice(index)) => {
            theme.label_shadow = LABEL_SHADOW_OPTIONS
                .get(*index)
                .map_or(theme.label_shadow, |entry| entry.0);
            FieldEffect::Appearance
        }
        (field::OVERLAY_SIZE, FieldValue::Slider(value)) => {
            theme.overlay_size =
                (*value).clamp(OVERLAY_SIZE_RANGE.0.into(), OVERLAY_SIZE_RANGE.1.into()) as u8;
            FieldEffect::Appearance
        }
        (field::GRID_GAP, FieldValue::Slider(value)) => {
            look.gap = (*value).clamp(GAP_RANGE.0, GAP_RANGE.1);
            FieldEffect::Layout
        }
        (field::GRID_PADDING, FieldValue::Slider(value)) => {
            look.padding = (*value).clamp(GAP_RANGE.0, GAP_RANGE.1);
            FieldEffect::Layout
        }
        (field::CUSTOM_COLORS, FieldValue::Toggle(on)) => {
            if *on && !theme.custom_colors {
                // Start from what is on screen rather than a stale color.
                let palette = theme.palette(system_dark);
                theme.tint = palette.tint.with_alpha(255);
                theme.text = palette.title_text;
            }
            theme.custom_colors = *on;
            FieldEffect::Appearance
        }
        (field::TINT, FieldValue::Color(color)) => {
            theme.tint = color.with_alpha(255);
            FieldEffect::Appearance
        }
        (field::TEXT, FieldValue::Color(color)) => {
            theme.text = color.with_alpha(255);
            FieldEffect::Appearance
        }
        (field::USE_ACCENT, FieldValue::Toggle(on)) => {
            theme.use_accent = *on;
            FieldEffect::Appearance
        }
        (field::MARQUEE_COLOR, FieldValue::Color(color)) => {
            theme.marquee_color = color.with_alpha(255);
            FieldEffect::Appearance
        }
        (field::MARQUEE_BORDER, FieldValue::Toggle(on)) => {
            theme.show_marquee_border = *on;
            FieldEffect::Appearance
        }
        (field::THEME_FOLD_BUTTON, FieldValue::Choice(index)) => {
            theme.fold_button = FOLD_BUTTON_VISIBILITIES
                .get(*index)
                .map_or(theme.fold_button, |entry| entry.0);
            FieldEffect::Appearance
        }
        _ => return None,
    })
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
        let Some(look) = session.theme_look(*index) else {
            return FieldEffect::None;
        };
        apply_global_theme(config, session, &look);
        return FieldEffect::Look;
    }
    if let Some(effect) = fonts::apply_font_field(config, id, &value, &session.fonts) {
        return effect;
    }
    let mut look = SpaceLook::from_global(&config.theme, &config.desktop.layout);
    let effect = match apply_look_field(&mut look, id, &value, system_dark) {
        Some(effect) => {
            config.theme = look.theme;
            config.desktop.layout.gap = look.gap;
            config.desktop.layout.padding = look.padding;
            effect
        }
        None => match (id, value) {
            (field::UI_MODE, FieldValue::Choice(index)) => {
                config.theme.ui_mode = MODES
                    .get(index)
                    .map_or(config.theme.ui_mode, |entry| entry.0);
                FieldEffect::Appearance
            }
            (field::START_WITH_WINDOWS, FieldValue::Toggle(on)) => {
                config.window.start_with_windows = on;
                FieldEffect::Pending
            }
            (field::TAKE_OVER_DESKTOP, FieldValue::Toggle(on)) => {
                config.window.take_over_desktop = on;
                FieldEffect::Pending
            }
            (id, FieldValue::Text(text)) if is_hotkey_field(id) => {
                let slot = HOTKEY_BINDINGS
                    .iter()
                    .position(|binding| binding.field == id)
                    .expect("a hotkey field is in the table");
                session.hotkey_texts[slot] = text;
                session.hotkey_errors[slot] = None;
                FieldEffect::Pending
            }
            (field::START_HIDDEN, FieldValue::Toggle(on)) => {
                config.window.start_hidden = on;
                FieldEffect::Pending
            }
            (field::CHECK_UPDATES, FieldValue::Toggle(on)) => {
                config.window.check_for_updates = on;
                FieldEffect::Pending
            }
            (field::INSTALL_UPDATES, FieldValue::Toggle(on)) => {
                config.window.install_updates = on;
                FieldEffect::Pending
            }
            (field::SNAP, FieldValue::Slider(value)) => {
                config.desktop.layout.snap = value.clamp(SNAP_RANGE.0, SNAP_RANGE.1);
                FieldEffect::Pending
            }
            (field::FIT_TO_GRID, FieldValue::Toggle(on)) => {
                config.desktop.layout.fit_to_grid = on;
                FieldEffect::Pending
            }
            (field::SNAP_TO_SPACES, FieldValue::Toggle(on)) => {
                config.window.snap_to_spaces = on;
                FieldEffect::Pending
            }
            (field::SHOW_MEASURING_GUIDES, FieldValue::Toggle(on)) => {
                config.window.show_measuring_guides = on;
                FieldEffect::Pending
            }
            (field::ZOOM_SWITCHES_VIEWS, FieldValue::Toggle(on)) => {
                config.window.zoom_switches_views = on;
                FieldEffect::Pending
            }
            (field::NEW_SPACE_TITLE, FieldValue::Text(text)) => {
                config.window.new_space_title = text;
                FieldEffect::Pending
            }
            (field::NEW_SPACE_WIDTH, FieldValue::Slider(value)) => {
                config.window.new_space_width =
                    value.clamp(NEW_SPACE_SIZE_RANGE.0, NEW_SPACE_SIZE_RANGE.1);
                FieldEffect::Pending
            }
            (field::NEW_SPACE_HEIGHT, FieldValue::Slider(value)) => {
                config.window.new_space_height =
                    value.clamp(NEW_SPACE_SIZE_RANGE.0, NEW_SPACE_SIZE_RANGE.1);
                FieldEffect::Pending
            }
            (field::NEW_SPACE_LOCKED, FieldValue::Toggle(on)) => {
                config.window.new_space_locked = on;
                FieldEffect::Pending
            }
            (field::NEW_SPACE_ICON, FieldValue::Choice(index)) => {
                config.window.new_space_icon = NEW_SPACE_ICON_OPTIONS
                    .get(index)
                    .map_or(config.window.new_space_icon, |entry| entry.0);
                FieldEffect::Pending
            }
            // The New spaces page's view defaults apply to the next
            // new space.
            (field::NEW_SPACE_VIEW_MODE, FieldValue::Choice(index)) => {
                if let Some((mode, ..)) = VIEW_MODES.get(index) {
                    config.window.new_space_view.mode = *mode;
                }
                FieldEffect::Pending
            }
            (field::NEW_SPACE_STATUS_BAR, FieldValue::Toggle(on)) => {
                config.window.new_space_view.status_bar = on;
                FieldEffect::Pending
            }
            (field::NEW_SPACE_SORT_KEY, FieldValue::Choice(index)) => {
                if let Some((key, _)) = sort_keys(false).get(index) {
                    config.window.new_space_view.sort.key = *key;
                }
                FieldEffect::Pending
            }
            (field::NEW_SPACE_ORDER, FieldValue::Choice(index)) => {
                match index {
                    0 => config.window.new_space_view.sort.descending = false,
                    1 => config.window.new_space_view.sort.descending = true,
                    _ => {}
                }
                FieldEffect::Pending
            }
            (field::NEW_SPACE_FOLDERS_FIRST, FieldValue::Toggle(on)) => {
                config.window.new_space_view.sort.folders_first = on;
                FieldEffect::Pending
            }
            (field::NEW_SPACE_KEEP_SORTED, FieldValue::Toggle(on)) => {
                config.window.new_space_view.keep_sorted = on;
                FieldEffect::Pending
            }
            (field::ICON_DOWNLOADS, FieldValue::Choice(index)) => {
                config.window.icon_downloads = ICON_DOWNLOAD_OPTIONS
                    .get(index)
                    .map_or(config.window.icon_downloads, |entry| entry.0);
                FieldEffect::Pending
            }
            (id, value)
                if apply_fold_field(
                    &mut config.window.new_space_fold,
                    &NEW_SPACE_FOLD_IDS,
                    id,
                    &value,
                ) =>
            {
                FieldEffect::Pending
            }
            // The Lenses page's defaults apply to the next new lens.
            (field::LENSES_VIEW_MODE, FieldValue::Choice(index)) => {
                if let Some((mode, ..)) = VIEW_MODES.get(index) {
                    config.window.new_lens.view.mode = *mode;
                }
                FieldEffect::Pending
            }
            (field::LENSES_STATUS_BAR, FieldValue::Toggle(on)) => {
                config.window.new_lens.view.status_bar = on;
                FieldEffect::Pending
            }
            (field::LENSES_SORT_KEY, FieldValue::Choice(index)) => {
                if let Some((key, _)) = sort_keys(false).get(index) {
                    config.window.new_lens.view.sort.key = *key;
                }
                FieldEffect::Pending
            }
            (field::LENSES_ORDER, FieldValue::Choice(index)) => {
                match index {
                    0 => config.window.new_lens.view.sort.descending = false,
                    1 => config.window.new_lens.view.sort.descending = true,
                    _ => {}
                }
                FieldEffect::Pending
            }
            (field::LENSES_FOLDERS_FIRST, FieldValue::Toggle(on)) => {
                config.window.new_lens.view.sort.folders_first = on;
                FieldEffect::Pending
            }
            (field::LENSES_GROUP, FieldValue::Choice(index)) => {
                let group = &mut config.window.new_lens.view.group;
                if let Some(next) = group_from_choice(index, *group, false) {
                    *group = next;
                }
                FieldEffect::Pending
            }
            (field::LENSES_GROUP_ORDER, FieldValue::Choice(index)) => {
                let group = &mut config.window.new_lens.view.group;
                *group = group_with_order(*group, index);
                FieldEffect::Pending
            }
            (field::LENSES_SHOW_HIDDEN, FieldValue::Toggle(on)) => {
                config.window.new_lens.show_hidden = on;
                FieldEffect::Pending
            }
            (field::LENSES_RESIZE_TO_FIT, FieldValue::Toggle(on)) => {
                config.window.new_lens.resize_to_fit = on;
                FieldEffect::Pending
            }
            (field::LENSES_TITLE_MODE, FieldValue::Choice(index)) => {
                if let Some((title, _)) = LENS_TITLES.get(index) {
                    config.window.new_lens.title = *title;
                }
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
        },
    };
    if effect != FieldEffect::None {
        session.dirty = true;
    }
    effect
}

/// Applies an edit to a shadow field (`SHADOW`, `SHADOW_SIZE`, or
/// `SHADOW_OPACITY`). Returns whether `id` and `value` were one. The
/// settings window and the debug window (ROADMAP D15) both edit through it.
pub fn apply_shadow_edit(theme: &mut Theme, id: u32, value: FieldValue) -> bool {
    match (id, value) {
        (field::SHADOW, FieldValue::Toggle(on)) => theme.show_shadow = on,
        (field::SHADOW_SIZE, FieldValue::Slider(value)) => {
            theme.shadow_size =
                value.clamp(SHADOW_SIZE_RANGE.0.into(), SHADOW_SIZE_RANGE.1.into()) as u8;
        }
        (field::SHADOW_OPACITY, FieldValue::Slider(value)) => {
            theme.shadow_opacity =
                value.clamp(SHADOW_OPACITY_RANGE.0.into(), SHADOW_OPACITY_RANGE.1.into()) as u8;
        }
        _ => return false,
    }
    true
}

/// Applies an edit to an animation field: a kind's page, or the startup
/// order and delay. Returns whether `id` and `value` were one. The settings
/// window and the debug window (ROADMAP D14) both edit through it.
pub fn apply_animation_edit(animations: &mut Animations, id: u32, value: FieldValue) -> bool {
    match (id, value) {
        (field::ANIM_STARTUP_ORDER, FieldValue::Choice(index)) => {
            let Some((order, _)) = STARTUP_ORDERS.get(index) else {
                return false;
            };
            animations.startup = *order;
            true
        }
        (field::ANIM_STAGGER, FieldValue::Slider(value)) => {
            animations.stagger_ms = clamp_u16(value, STAGGER_MS_RANGE);
            true
        }
        (id, value) => animation_card_of(id)
            .is_some_and(|page| apply_animation_field(animations, page, id, value)),
    }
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
    let (command, effect) = match (id, value) {
        (field::LENS_SHOW_HIDDEN, FieldValue::Toggle(on)) => {
            let mut view = space.folder_view()?.clone();
            view.show_hidden = *on;
            (
                Command::SetLensView { id: space.id, view },
                FieldEffect::Lens,
            )
        }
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
        // The folder's next change resizes the lens, not the toggle, so Cancel
        // has no size to put back.
        (field::LENS_RESIZE_TO_FIT, FieldValue::Toggle(on)) => {
            let mut view = space.folder_view()?.clone();
            view.resize_to_fit = *on;
            (
                Command::SetLensView { id: space.id, view },
                FieldEffect::None,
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
        (field::LENS_LIMIT | field::LENS_MODIFIED, FieldValue::Choice(index)) => {
            let mut view = space.folder_view()?.clone();
            if id == field::LENS_LIMIT {
                view.limit = *values_with(&LENS_LIMITS, view.limit).get(*index)?;
            } else {
                view.modified_within_days =
                    *values_with(&LENS_WINDOWS, view.modified_within_days).get(*index)?;
            }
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

/// The command for an edit on a space's View page. It works on any
/// space, customized or not, because a view is not part of the look. A lens
/// cannot turn Keep sorted off, since it always holds its order.
fn view_edit(
    config: &Config,
    session: &mut Session,
    id: u32,
    value: &FieldValue,
) -> Option<(SpaceId, Command, FieldEffect)> {
    let space = scope_space(config, session)?;
    let include_status = session.onedrive_lenses.contains(&space.id);
    let mut view = space.view().clone();
    match (id, value) {
        (field::VIEW_MODE, FieldValue::Choice(index)) => {
            view.mode = VIEW_MODES.get(*index)?.0;
        }
        (field::VIEW_STATUS_BAR, FieldValue::Toggle(on)) => view.status_bar = *on,
        (field::VIEW_COMPACT, FieldValue::Toggle(on)) => view.compact = *on,
        (field::VIEW_GROUP, FieldValue::Choice(index)) => {
            view.group = group_from_choice(*index, view.group, include_status)?;
        }
        (field::VIEW_GROUP_ORDER, FieldValue::Choice(index)) => {
            view.group = group_with_order(view.group, *index);
        }
        (field::VIEW_EXTENSIONS, FieldValue::Choice(index)) => {
            view.extensions = EXTENSIONS_OPTIONS.get(*index)?.0;
        }
        (field::VIEW_THUMBNAILS, FieldValue::Choice(index)) => {
            view.thumbnails = THUMBNAILS_OPTIONS.get(*index)?.0;
        }
        (field::VIEW_SORT_KEY, FieldValue::Choice(index)) => {
            view.sort.key = sort_keys(include_status).get(*index)?.0;
        }
        (field::VIEW_ORDER, FieldValue::Choice(index)) => match index {
            0 => view.sort.descending = false,
            1 => view.sort.descending = true,
            _ => return None,
        },
        (field::VIEW_FOLDERS_FIRST, FieldValue::Toggle(on)) => view.sort.folders_first = *on,
        (field::VIEW_KEEP_SORTED, FieldValue::Toggle(on)) => {
            if space.is_lens() {
                return None;
            }
            view.keep_sorted = *on;
        }
        _ => return None,
    }
    session.dirty = true;
    Some((
        space.id,
        Command::SetSpaceView { id: space.id, view },
        FieldEffect::Layout,
    ))
}

/// The command for an edit on a space's Tabs page. Works on any space or lens,
/// customized or not, because tabs are space chrome outside `SpaceLook`.
fn tabs_edit(
    config: &Config,
    session: &mut Session,
    id: u32,
    value: &FieldValue,
) -> Option<(SpaceId, Command, FieldEffect)> {
    let space = scope_space(config, session)?;
    let mut tabs = space.tabs().clone();
    match (id, value) {
        (field::TABS_ENABLED, FieldValue::Toggle(on)) => tabs.enabled = *on,
        (field::TABS_ORIENTATION, FieldValue::Choice(index)) => {
            tabs.orientation = TAB_ORIENTATIONS.get(*index)?.0;
        }
        (field::TABS_SIZE, FieldValue::Slider(size)) => {
            tabs.size = (*size).clamp(TAB_SIZE_RANGE.0.into(), TAB_SIZE_RANGE.1.into()) as u8;
        }
        (field::TABS_PAGINATE, FieldValue::Choice(index)) => {
            tabs.paginate = TAB_PAGINATE_OPTIONS.get(*index)?.0;
        }
        _ => return None,
    }
    session.dirty = true;
    Some((
        space.id,
        Command::SetSpaceTabs { id: space.id, tabs },
        FieldEffect::Layout,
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
    if let Some(edit) = fold_edit(config, session, id, &value) {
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
/// DeskSpace's own color mode).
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
                space.active_look().cloned().unwrap_or_else(|| {
                    SpaceLook::from_global(&config.theme, &config.desktop.layout)
                }),
            )
        }
        None => Some(SpaceLook::from_global(
            &config.theme,
            &config.desktop.layout,
        )),
    }
}

/// Applies a whole look to the global settings. `ui_mode` stays as it is: a
/// theme never changes DeskSpace's own chrome.
pub fn apply_global_theme(config: &mut Config, session: &mut Session, look: &SpaceLook) {
    let look = look.clone().clamped();
    let mut theme = look.theme;
    theme.ui_mode = config.theme.ui_mode;
    config.theme = theme;
    config.desktop.layout.gap = look.gap;
    config.desktop.layout.padding = look.padding;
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
    use super::*;
    use crate::fixtures::{apply, create_lens, create_space};
    use deskspace_config::ThemeFile;
    use deskspace_core::Color;
    use deskspace_core::Rect;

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
    fn animation_edits_are_pending_and_land_on_their_kind() {
        use deskspace_core::animation::{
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
            deskspace_core::animation::Edge::Left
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
            FieldValue::Toggle(true),
            true,
        );
        assert_eq!(effect, FieldEffect::Pending);
        assert!(config.window.take_over_desktop);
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
            deskspace_platform::SpacePreview::default(),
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
            .position(|(mode, ..)| *mode == deskspace_core::ViewMode::Details)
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
            deskspace_core::ViewMode::Details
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
            "General is DeskSpace's"
        );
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
        }
    }

    fn add_theme(session: &mut Session, look: SpaceLook) {
        session.themes.push(ThemeFile {
            name: "Sunset".to_owned(),
            look,
            ..ThemeFile::default()
        });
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
    fn fold_settings_fields_update_theme_new_spaces_and_space_commands() {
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
            FieldEffect::Pending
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
            FieldEffect::Pending
        );
        assert!(config.window.new_space_fold.compact);

        session.select_scope(Scope::Space(id), ScopeKind::Space);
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
                fold: deskspace_core::fold::FoldSettings {
                    anchor: FoldAnchor::Right,
                    ..Default::default()
                },
            }
        );

        let fields = super::super::fold_fields::fold_fields(
            deskspace_core::fold::FoldSettings::default(),
            &super::super::fold_fields::SPACE_FOLD_IDS,
        );
        assert!(!fields[2].enabled, "hover delay disabled unless Hover mode");
        assert!(!fields[5].enabled, "anchor disabled unless compact");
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
}
