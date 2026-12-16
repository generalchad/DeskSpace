//! A space's own pages (Folder, View, Tabs, and Items): how a space becomes
//! the form's pages. The look's are `look_pages`, and the configuration's own
//! are `config_pages`.

use plinth_core::UnavailableReason;
use plinth_core::fold::FoldSettings;
use plinth_core::source::FolderView;

use super::fold_fields::{SPACE_FOLD_SETTINGS, fold_fields};
use super::ids::field;
use super::setting::{Control, Env, Setting};
use super::tables::{
    LENS_LIMITS, LENS_TITLES, LENS_WINDOWS, TAB_ORIENTATIONS, TAB_PAGINATE_OPTIONS, limit_label,
    window_label,
};
use super::view_fields::space_view_fields;
use super::*;
use super::{index_of, labels};

/// The note after a button whose effect Cancel does not undo.
const RIGHT_AWAY: &str = "Takes effect right away.";

/// A lens's choice on its Folder page, and its default on New lenses.
pub(super) const RESIZE_TO_FIT: &str = "Resize to fit when contents change";
pub(super) const RESIZE_TO_FIT_NOTE: &str = "For icon views. When off, the lens keeps its size and \
     scrolls. A lens you resize manually keeps its size either way.";
/// How "Show at most" picks: the first items in the lens's order.
const LENS_LIMIT_NOTE: &str = "A limit keeps the first items in the lens's order. For the \
     newest, sort by Date modified with the newest first.";

/// A space's View page: its view, sort rule, and fold settings, and Fit to
/// contents. Built for every scope so the form keeps its shape, but only a
/// space lists it.
pub(super) fn view_page(space: Option<&Space>, include_status: bool, env: &Env) -> SettingsPage {
    let view = space.map_or_else(SpaceView::default, |space| space.view().clone());
    let mut fields = space_view_fields(
        &view,
        space.is_some_and(Space::is_lens),
        include_status,
        env,
    );
    fields.extend(fold_fields(
        field::SPACE_FOLD_HEADING,
        SPACE_FOLD_SETTINGS,
        &space.map_or_else(FoldSettings::default, Space::fold),
        env,
    ));
    let privacy = space.map_or_else(PrivacyFlags::default, PrivacyFlags::of);
    fields.push(Field::heading(field::PRIVACY_HEADING, "Privacy"));
    fields.extend(
        SPACE_PRIVACY_SETTINGS
            .iter()
            .map(|row| row.field(&privacy, env)),
    );
    fields.push(Field::note(field::PRIVACY_NOTE, PRIVACY_NOTE));
    let never_hide = space.is_some_and(Space::never_hide);
    fields.push(Field::heading(
        field::SPACE_QUICK_HIDE_HEADING,
        "Quick-hide",
    ));
    fields.extend(
        SPACE_QUICK_HIDE_SETTINGS
            .iter()
            .map(|row| row.field(&never_hide, env)),
    );
    fields.push(Field::note(
        field::SPACE_NEVER_HIDE_NOTE,
        "Stays on screen when Quick-hide hides your spaces and desktop icons.",
    ));
    let fit_note = if space.is_some_and(Space::is_lens) {
        "In Details, fits the columns and lens width right away. The height stays the same."
    } else {
        RIGHT_AWAY
    };
    fields.extend([
        Field::heading(field::VIEW_SIZE_HEADING, "Size"),
        Field::button(field::FIT_CONTENTS, "", "Fit to contents")
            .enabled(space.is_some_and(Space::can_fit)),
        Field::note(field::FIT_NOTE, fit_note),
    ]);
    SettingsPage {
        title: "View".into(),
        fields,
    }
}

/// What the Privacy card's two switches do, and what they leave alone.
const PRIVACY_NOTE: &str = "Privacy mode hides what Plinth's General page chooses: by \
     default this space's icons and item names, until you point at it. Hidden from \
     screen capture, the space still shows on your screen but not in screenshots or \
     screen shares.";

/// A space's two Privacy switches (D34), which its View page's Privacy card
/// edits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct PrivacyFlags {
    pub(super) privacy: bool,
    pub(super) exclude_capture: bool,
}

impl PrivacyFlags {
    fn of(space: &Space) -> Self {
        Self {
            privacy: space.privacy(),
            exclude_capture: space.exclude_capture(),
        }
    }
}

/// The Privacy card of a space's View page. A space masks as it is told at
/// once, so an edit restyles it.
pub(super) const SPACE_PRIVACY_SETTINGS: &[Setting<PrivacyFlags>] = &[
    Setting {
        id: field::PRIVACY_MODE,
        label: "Privacy mode",
        effect: FieldEffect::Appearance,
        enabled: |_, _| true,
        control: Control::Toggle {
            get: |flags, _| flags.privacy,
            set: |flags, on, _| flags.privacy = on,
        },
    },
    Setting {
        id: field::PRIVACY_EXCLUDE_CAPTURE,
        label: "Hide from screen capture",
        effect: FieldEffect::Appearance,
        enabled: |_, _| true,
        control: Control::Toggle {
            get: |flags, _| flags.exclude_capture,
            set: |flags, on, _| flags.exclude_capture = on,
        },
    },
];

/// The command for an edit on the selected space's Privacy card: the one
/// switch the row changed.
pub(super) fn privacy_edit(
    config: &Config,
    session: &mut Session,
    id: u32,
    value: &FieldValue,
) -> Option<(SpaceId, Command, FieldEffect)> {
    let row = setting::find(SPACE_PRIVACY_SETTINGS, id)?;
    let space = scope_space(config, session)?;
    let before = PrivacyFlags::of(space);
    let mut flags = before;
    // The Privacy rows read nothing from Windows.
    let effect = row.apply(&mut flags, value, &Env::default())?;
    session.dirty = true;
    let id = space.id;
    let command = if flags.privacy == before.privacy {
        Command::SetSpaceExcludeCapture {
            id,
            on: flags.exclude_capture,
        }
    } else {
        Command::SetSpacePrivacy {
            id,
            on: flags.privacy,
        }
    };
    Some((id, command, effect))
}

/// The Quick-hide card of a space's View page (D35).
pub(super) const SPACE_QUICK_HIDE_SETTINGS: &[Setting<bool>] = &[Setting {
    id: field::SPACE_NEVER_HIDE,
    label: "Never hide",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |on, _| *on,
        set: |slot, on, _| *slot = on,
    },
}];

/// The command for an edit on the selected space's Quick-hide card.
pub(super) fn never_hide_edit(
    config: &Config,
    session: &mut Session,
    id: u32,
    value: &FieldValue,
) -> Option<(SpaceId, Command, FieldEffect)> {
    let row = setting::find(SPACE_QUICK_HIDE_SETTINGS, id)?;
    let space = scope_space(config, session)?;
    let mut on = space.never_hide();
    let effect = row.apply(&mut on, value, &Env::default())?;
    session.dirty = true;
    Some((
        space.id,
        Command::SetSpaceNeverHide { id: space.id, on },
        effect,
    ))
}

/// The separator between a filter field's patterns, as typed and as shown.
const PATTERN_SEPARATOR: char = ';';

/// A filter field's text as patterns: split at `;`, each trimmed, empty ones
/// dropped. The lens caps the list further (`FolderView::clamped`).
pub(crate) fn parse_patterns(text: &str) -> Vec<String> {
    text.split(PATTERN_SEPARATOR)
        .map(str::trim)
        .filter(|pattern| !pattern.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Patterns as a filter field shows them: `*.pdf; *.docx`.
pub(crate) fn format_patterns(patterns: &[String]) -> String {
    patterns.join(&format!("{PATTERN_SEPARATOR} "))
}

/// A lens's Folder page: its folder, the buttons that act on it, the
/// hidden-files toggle, and its filters. Built for every scope so the form
/// keeps its shape; only a lens lists it.
pub(super) fn folder_page(
    space: Option<&Space>,
    unavailable: Option<UnavailableReason>,
    is_onedrive: bool,
    session: &Session,
    env: &Env,
) -> SettingsPage {
    let view = space.and_then(Space::folder_view);
    let defaults = FolderView::default();
    let rows_view = view.unwrap_or(&defaults);
    // A filter shows the text as typed while the window is open, so the form
    // never rewrites it mid-edit; otherwise the lens's own list.
    let filter_text = |id: u32, patterns: fn(&FolderView) -> &[String]| {
        space
            .and_then(|space| session.filter_texts.get(&(space.id, id)))
            .cloned()
            .or_else(|| view.map(|view| format_patterns(patterns(view))))
            .unwrap_or_default()
    };
    let path = view.map_or_else(String::new, |view| view.path.display().to_string());
    let unavailable_note = view
        .and(unavailable)
        .map(UnavailableReason::message)
        .unwrap_or("");
    let title = view.map_or(LensTitle::Custom, |view| view.title);
    let custom_text = space.map_or("", |space| space.title());
    SettingsPage {
        title: "Folder".into(),
        fields: vec![
            Field::heading(field::LENS_HEADING, "Folder"),
            Field::read_only_text(field::LENS_PATH, "Location", path),
            Field::note(field::LENS_UNAVAILABLE_NOTE, unavailable_note),
            Field::button(field::LENS_OPEN, "", "Open folder"),
            Field::button(field::LENS_CHANGE, "", "Change folder\u{2026}"),
            Field::note(field::LENS_CHANGE_NOTE, RIGHT_AWAY),
            Field::heading(field::LENS_TITLE_HEADING, "Title"),
            Field::choice(
                field::LENS_TITLE_MODE,
                "Title shows",
                &labels(&LENS_TITLES),
                index_of(&LENS_TITLES, title),
            ),
            Field::text(field::LENS_TITLE_TEXT, "Custom title", custom_text)
                .enabled(title == LensTitle::Custom),
            Field::heading(field::LENS_CONTENTS_HEADING, "Contents"),
            LENS_SHOW_HIDDEN.field(rows_view, env),
            Field::toggle(
                field::LENS_SHOW_SYNC_STATUS,
                "Show sync status",
                is_onedrive && view.is_some_and(|view| view.show_sync_status),
            )
            .enabled(is_onedrive),
            LENS_RESIZE_TO_FIT.field(rows_view, env),
            Field::note(field::LENS_RESIZE_NOTE, RESIZE_TO_FIT_NOTE),
            Field::heading(field::LENS_FILTER_HEADING, "Filter"),
            Field::text(
                field::LENS_SHOW_ONLY,
                "Show only",
                filter_text(field::LENS_SHOW_ONLY, |view| &view.include),
            ),
            Field::text(
                field::LENS_HIDE,
                "Hide",
                filter_text(field::LENS_HIDE, |view| &view.exclude),
            ),
            LENS_MODIFIED.field(rows_view, env),
            LENS_LIMIT.field(rows_view, env),
            Field::note(field::LENS_LIMIT_NOTE, LENS_LIMIT_NOTE),
        ],
    }
}

/// The Folder page's rows, over the selected lens's `FolderView`. Its title
/// fields send `SetLensTitle` with the title's text, and Show sync status
/// has a meaning only on a OneDrive lens, so they are not rows.
pub(super) const FOLDER_SETTINGS: &[Setting<FolderView>] = &[
    LENS_SHOW_HIDDEN,
    LENS_RESIZE_TO_FIT,
    LENS_MODIFIED,
    LENS_LIMIT,
];

const LENS_SHOW_HIDDEN: Setting<FolderView> = Setting {
    id: field::LENS_SHOW_HIDDEN,
    label: "Show hidden files",
    effect: FieldEffect::Lens,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |view, _| view.show_hidden,
        set: |view, on, _| view.show_hidden = on,
    },
};

/// The folder's next change resizes the lens, not the toggle, so Cancel has
/// no size to put back.
const LENS_RESIZE_TO_FIT: Setting<FolderView> = Setting {
    id: field::LENS_RESIZE_TO_FIT,
    label: RESIZE_TO_FIT,
    effect: FieldEffect::None,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |view, _| view.resize_to_fit,
        set: |view, on, _| view.resize_to_fit = on,
    },
};

const LENS_MODIFIED: Setting<FolderView> = Setting {
    id: field::LENS_MODIFIED,
    label: "Modified",
    effect: FieldEffect::Lens,
    enabled: |_, _| true,
    control: Control::Count {
        presets: &LENS_WINDOWS,
        label: window_label,
        get: |view, _| view.modified_within_days,
        set: |view, days, _| view.modified_within_days = days,
    },
};

const LENS_LIMIT: Setting<FolderView> = Setting {
    id: field::LENS_LIMIT,
    label: "Show at most",
    effect: FieldEffect::Lens,
    enabled: |_, _| true,
    control: Control::Count {
        presets: &LENS_LIMITS,
        label: limit_label,
        get: |view, _| view.limit,
        set: |view, limit, _| view.limit = limit,
    },
};

/// A space's Items page: a preview of the space whose items can be
/// deleted (the X on each) and added to (the + tile; F-53).
pub(super) fn items_page(preview: SpacePreview) -> SettingsPage {
    SettingsPage {
        title: "Items".into(),
        fields: vec![
            Field::note(
                field::SHORTCUTS_NOTE,
                "Click \u{2715} to delete an item: a file in the space goes to the Recycle \
                 Bin, and an item shown in place is only removed from the space. Click + to \
                 add a shortcut to an installed app or to anything else. Both take effect \
                 right away.",
            ),
            Field::space_preview(field::SPACE_PREVIEW, preview),
        ],
    }
}

/// A space's Tabs page: enable per-space pagination, tab strip edge, and strip
/// thickness.
pub(super) fn tabs_page(space: Option<&Space>, env: &Env) -> SettingsPage {
    let defaults = TabSettings::default();
    let tabs = space.map_or(&defaults, Space::tabs);
    SettingsPage {
        title: "Tabs".into(),
        fields: vec![
            Field::heading(field::TABS_HEADING, "Tabs"),
            TABS_ENABLED.field(tabs, env),
            TABS_ORIENTATION.field(tabs, env),
            TABS_SIZE.field(tabs, env),
            TABS_PAGINATE.field(tabs, env),
            Field::note(
                field::TABS_NOTE,
                "Fit to space splits items across pages to fit without scrolling. By group \
                 puts each group on its own tab (falling back to Fit to space when not grouped).",
            ),
        ],
    }
}

/// The Tabs page's rows, over the selected space's tabs.
pub(super) const TAB_SETTINGS: &[Setting<TabSettings>] =
    &[TABS_ENABLED, TABS_ORIENTATION, TABS_SIZE, TABS_PAGINATE];

const TABS_ENABLED: Setting<TabSettings> = Setting {
    id: field::TABS_ENABLED,
    label: "Show tabs",
    effect: FieldEffect::Layout,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |tabs, _| tabs.enabled,
        set: |tabs, on, _| tabs.enabled = on,
    },
};

const TABS_ORIENTATION: Setting<TabSettings> = Setting {
    id: field::TABS_ORIENTATION,
    label: "Tab strip position",
    effect: FieldEffect::Layout,
    enabled: |tabs, _| tabs.enabled,
    control: Control::Choice {
        options: || labels(&TAB_ORIENTATIONS),
        get: |tabs, _| index_of(&TAB_ORIENTATIONS, tabs.orientation),
        set: |tabs, index, _| tabs.orientation = TAB_ORIENTATIONS[index].0,
    },
};

const TABS_SIZE: Setting<TabSettings> = Setting {
    id: field::TABS_SIZE,
    label: "Tab strip size",
    effect: FieldEffect::Layout,
    enabled: |tabs, _| tabs.enabled,
    control: Control::Range {
        range: (TAB_SIZE_RANGE.0 as i32, TAB_SIZE_RANGE.1 as i32),
        get: |tabs, _| tabs.size.into(),
        set: |tabs, size, _| tabs.size = size as u8,
        suffix: " px",
        editable: false,
        marks: &[],
    },
};

const TABS_PAGINATE: Setting<TabSettings> = Setting {
    id: field::TABS_PAGINATE,
    label: "Split pages",
    effect: FieldEffect::Layout,
    enabled: |tabs, _| tabs.enabled,
    control: Control::Choice {
        options: || labels(&TAB_PAGINATE_OPTIONS),
        get: |tabs, _| index_of(&TAB_PAGINATE_OPTIONS, tabs.paginate),
        set: |tabs, index, _| tabs.paginate = TAB_PAGINATE_OPTIONS[index].0,
    },
};

#[cfg(test)]
mod tests {
    use super::super::setting::check_rows_show_back_what_they_apply;
    use super::*;

    #[test]
    fn the_privacy_rows_show_back_what_they_apply() {
        check_rows_show_back_what_they_apply(
            SPACE_PRIVACY_SETTINGS,
            PrivacyFlags::default,
            &Env::default(),
        );
    }

    #[test]
    fn the_quick_hide_row_shows_back_what_it_applies() {
        check_rows_show_back_what_they_apply(
            SPACE_QUICK_HIDE_SETTINGS,
            bool::default,
            &Env::default(),
        );
    }

    #[test]
    fn the_tab_rows_show_back_what_they_apply() {
        let enabled = || TabSettings {
            enabled: true,
            ..TabSettings::default()
        };
        assert!(
            TAB_SETTINGS
                .iter()
                .all(|row| (row.enabled)(&enabled(), &Env::default()))
        );
        check_rows_show_back_what_they_apply(TAB_SETTINGS, enabled, &Env::default());
    }

    #[test]
    fn the_folder_rows_show_back_what_they_apply() {
        check_rows_show_back_what_they_apply(FOLDER_SETTINGS, FolderView::default, &Env::default());
    }

    #[test]
    fn the_tab_strip_rows_grey_while_tabs_are_off() {
        let off = TabSettings::default();
        let greyed: Vec<u32> = TAB_SETTINGS
            .iter()
            .filter(|row| !(row.enabled)(&off, &Env::default()))
            .map(|row| row.id)
            .collect();
        assert_eq!(
            greyed,
            [
                field::TABS_ORIENTATION,
                field::TABS_SIZE,
                field::TABS_PAGINATE
            ]
        );
    }
}
