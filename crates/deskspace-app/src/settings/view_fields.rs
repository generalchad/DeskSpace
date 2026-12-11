//! The View and Sort cards a space's View page, All spaces' New spaces page,
//! and its New lenses page share: rows over the `SpaceView` each edits. A
//! row is written once, as a `const fn` from its page's field id and effect,
//! and each page's table names the rows it shows with its own ids.
//!
//! A space's View page keeps three fields hand-written. Its Sort by and
//! Group by list Status on a OneDrive lens, and its Keep sorted is ticked
//! and greyed on a lens, which always keeps its order.

use deskspace_config::Config;
use deskspace_core::{Command, Space, SpaceId, SpaceView};
use deskspace_platform::{Field, FieldValue};

use super::ids::field;
use super::session::Session;
use super::setting::{Control, Env, Setting};
use super::tables::{
    EXTENSIONS_OPTIONS, THUMBNAILS_OPTIONS, VIEW_MODES, VIEW_ORDERS, group_choice,
    group_from_choice, group_labels, group_with_order, sort_keys,
};
use super::{FieldEffect, index_of, labels, scope_space};

/// A space's View page rows. Its view changes how its items lay out at once.
pub(super) const SPACE_VIEW_SETTINGS: &[Setting<SpaceView>] = &[
    VIEW_MODE,
    VIEW_STATUS_BAR,
    VIEW_COMPACT,
    VIEW_EXTENSIONS,
    VIEW_THUMBNAILS,
    VIEW_ORDER,
    VIEW_FOLDERS_FIRST,
    VIEW_GROUP_ORDER,
];

const VIEW_MODE: Setting<SpaceView> = view_mode(field::VIEW_MODE, FieldEffect::Layout);
const VIEW_STATUS_BAR: Setting<SpaceView> = status_bar(field::VIEW_STATUS_BAR, FieldEffect::Layout);
const VIEW_ORDER: Setting<SpaceView> = order(field::VIEW_ORDER, FieldEffect::Layout);
const VIEW_FOLDERS_FIRST: Setting<SpaceView> =
    folders_first(field::VIEW_FOLDERS_FIRST, FieldEffect::Layout);
const VIEW_GROUP_ORDER: Setting<SpaceView> =
    group_order(field::VIEW_GROUP_ORDER, FieldEffect::Layout);

const VIEW_COMPACT: Setting<SpaceView> = Setting {
    id: field::VIEW_COMPACT,
    label: "Compact view",
    effect: FieldEffect::Layout,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |view, _| view.compact,
        set: |view, on, _| view.compact = on,
    },
};

const VIEW_EXTENSIONS: Setting<SpaceView> = Setting {
    id: field::VIEW_EXTENSIONS,
    label: "File name extensions",
    effect: FieldEffect::Layout,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&EXTENSIONS_OPTIONS),
        get: |view, _| index_of(&EXTENSIONS_OPTIONS, view.extensions),
        set: |view, index, _| view.extensions = EXTENSIONS_OPTIONS[index].0,
    },
};

const VIEW_THUMBNAILS: Setting<SpaceView> = Setting {
    id: field::VIEW_THUMBNAILS,
    label: "Thumbnails",
    effect: FieldEffect::Layout,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&THUMBNAILS_OPTIONS),
        get: |view, _| index_of(&THUMBNAILS_OPTIONS, view.thumbnails),
        set: |view, index, _| view.thumbnails = THUMBNAILS_OPTIONS[index].0,
    },
};

/// The New spaces page's view rows: the next new space's, so an edit waits
/// for Apply.
pub(super) const NEW_SPACE_VIEW_SETTINGS: &[Setting<SpaceView>] = &[
    NEW_SPACE_VIEW_MODE,
    NEW_SPACE_STATUS_BAR,
    NEW_SPACE_SORT_KEY,
    NEW_SPACE_ORDER,
    NEW_SPACE_FOLDERS_FIRST,
    NEW_SPACE_KEEP_SORTED,
];

const NEW_SPACE_VIEW_MODE: Setting<SpaceView> =
    view_mode(field::NEW_SPACE_VIEW_MODE, FieldEffect::Pending);
const NEW_SPACE_STATUS_BAR: Setting<SpaceView> =
    status_bar(field::NEW_SPACE_STATUS_BAR, FieldEffect::Pending);
const NEW_SPACE_SORT_KEY: Setting<SpaceView> =
    sort_key(field::NEW_SPACE_SORT_KEY, FieldEffect::Pending);
const NEW_SPACE_ORDER: Setting<SpaceView> = order(field::NEW_SPACE_ORDER, FieldEffect::Pending);
const NEW_SPACE_FOLDERS_FIRST: Setting<SpaceView> =
    folders_first(field::NEW_SPACE_FOLDERS_FIRST, FieldEffect::Pending);
const NEW_SPACE_KEEP_SORTED: Setting<SpaceView> = Setting {
    id: field::NEW_SPACE_KEEP_SORTED,
    label: "Keep sorted",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |view, _| view.keep_sorted,
        set: |view, on, _| view.keep_sorted = on,
    },
};

/// The New lenses page's view rows: the next new lens's, so an edit waits
/// for Apply. A lens always keeps its order, so it has no Keep sorted.
pub(super) const NEW_LENS_VIEW_SETTINGS: &[Setting<SpaceView>] = &[
    LENSES_VIEW_MODE,
    LENSES_STATUS_BAR,
    LENSES_SORT_KEY,
    LENSES_ORDER,
    LENSES_FOLDERS_FIRST,
    LENSES_GROUP,
    LENSES_GROUP_ORDER,
];

const LENSES_VIEW_MODE: Setting<SpaceView> =
    view_mode(field::LENSES_VIEW_MODE, FieldEffect::Pending);
const LENSES_STATUS_BAR: Setting<SpaceView> =
    status_bar(field::LENSES_STATUS_BAR, FieldEffect::Pending);
const LENSES_SORT_KEY: Setting<SpaceView> = sort_key(field::LENSES_SORT_KEY, FieldEffect::Pending);
const LENSES_ORDER: Setting<SpaceView> = order(field::LENSES_ORDER, FieldEffect::Pending);
const LENSES_FOLDERS_FIRST: Setting<SpaceView> =
    folders_first(field::LENSES_FOLDERS_FIRST, FieldEffect::Pending);
const LENSES_GROUP: Setting<SpaceView> = Setting {
    id: field::LENSES_GROUP,
    label: "Group by",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || group_labels(false),
        get: |view, _| group_choice(view.group, false),
        set: |view, index, _| {
            if let Some(group) = group_from_choice(index, view.group, false) {
                view.group = group;
            }
        },
    },
};
const LENSES_GROUP_ORDER: Setting<SpaceView> =
    group_order(field::LENSES_GROUP_ORDER, FieldEffect::Pending);

const fn view_mode(id: u32, effect: FieldEffect) -> Setting<SpaceView> {
    Setting {
        id,
        label: "Show as",
        effect,
        enabled: |_, _| true,
        control: Control::Choice {
            options: || VIEW_MODES.iter().map(|(_, label, _)| *label).collect(),
            get: |view, _| {
                VIEW_MODES
                    .iter()
                    .position(|(mode, ..)| *mode == view.mode)
                    .unwrap_or(0)
            },
            set: |view, index, _| view.mode = VIEW_MODES[index].0,
        },
    }
}

const fn status_bar(id: u32, effect: FieldEffect) -> Setting<SpaceView> {
    Setting {
        id,
        label: "Status bar",
        effect,
        enabled: |_, _| true,
        control: Control::Toggle {
            get: |view, _| view.status_bar,
            set: |view, on, _| view.status_bar = on,
        },
    }
}

/// Sort by over the keys every space has; on the New pages no lens is
/// known to be on OneDrive yet.
const fn sort_key(id: u32, effect: FieldEffect) -> Setting<SpaceView> {
    Setting {
        id,
        label: "Sort by",
        effect,
        enabled: |_, _| true,
        control: Control::Choice {
            options: || labels(sort_keys(false)),
            get: |view, _| index_of(sort_keys(false), view.sort.key),
            set: |view, index, _| view.sort.key = sort_keys(false)[index].0,
        },
    }
}

const fn order(id: u32, effect: FieldEffect) -> Setting<SpaceView> {
    Setting {
        id,
        label: "Order",
        effect,
        enabled: |_, _| true,
        control: Control::Choice {
            options: || VIEW_ORDERS.to_vec(),
            get: |view, _| usize::from(view.sort.descending),
            set: |view, index, _| view.sort.descending = index == 1,
        },
    }
}

const fn folders_first(id: u32, effect: FieldEffect) -> Setting<SpaceView> {
    Setting {
        id,
        label: "Folders first",
        effect,
        enabled: |_, _| true,
        control: Control::Toggle {
            get: |view, _| view.sort.folders_first,
            set: |view, on, _| view.sort.folders_first = on,
        },
    }
}

/// The groups' direction, greyed while nothing is grouped.
const fn group_order(id: u32, effect: FieldEffect) -> Setting<SpaceView> {
    Setting {
        id,
        label: "Group order",
        effect,
        enabled: |view, _| view.group.is_some(),
        control: Control::Choice {
            options: || VIEW_ORDERS.to_vec(),
            get: |view, _| usize::from(view.group.is_some_and(|group| group.descending)),
            set: |view, index, _| view.group = group_with_order(view.group, index),
        },
    }
}

/// A space's View and Sort cards. `lens` ticks and greys Keep sorted;
/// `include_status` adds Status to Sort by and Group by on a OneDrive lens.
pub(super) fn space_view_fields(
    view: &SpaceView,
    lens: bool,
    include_status: bool,
    env: &Env,
) -> Vec<Field> {
    let keys = sort_keys(include_status);
    vec![
        Field::heading(field::VIEW_HEADING, "View"),
        VIEW_MODE.field(view, env),
        VIEW_STATUS_BAR.field(view, env),
        VIEW_COMPACT.field(view, env),
        VIEW_EXTENSIONS.field(view, env),
        VIEW_THUMBNAILS.field(view, env),
        Field::heading(field::VIEW_SORT_HEADING, "Sort"),
        Field::choice(
            field::VIEW_SORT_KEY,
            "Sort by",
            &labels(keys),
            index_of(keys, view.sort.key),
        ),
        VIEW_ORDER.field(view, env),
        VIEW_FOLDERS_FIRST.field(view, env),
        Field::toggle(
            field::VIEW_KEEP_SORTED,
            "Keep sorted",
            view.keep_sorted || lens,
        )
        .enabled(!lens),
        Field::note(
            field::KEEP_SORTED_NOTE,
            if lens {
                "A lens always keeps its order."
            } else {
                "Keeps this order as items come and go."
            },
        ),
        Field::choice(
            field::VIEW_GROUP,
            "Group by",
            &group_labels(include_status),
            group_choice(view.group, include_status),
        ),
        VIEW_GROUP_ORDER.field(view, env),
    ]
}

/// The New spaces page's View and Sort cards.
pub(super) fn new_space_view_fields(view: &SpaceView, env: &Env) -> Vec<Field> {
    vec![
        Field::heading(field::NEW_SPACES_VIEW_HEADING, "View"),
        NEW_SPACE_VIEW_MODE.field(view, env),
        NEW_SPACE_STATUS_BAR.field(view, env),
        Field::heading(field::NEW_SPACES_SORT_HEADING, "Sort"),
        NEW_SPACE_SORT_KEY.field(view, env),
        NEW_SPACE_ORDER.field(view, env),
        NEW_SPACE_FOLDERS_FIRST.field(view, env),
        NEW_SPACE_KEEP_SORTED.field(view, env),
    ]
}

/// The New lenses page's View and Sort cards.
pub(super) fn new_lens_view_fields(view: &SpaceView, env: &Env) -> Vec<Field> {
    vec![
        Field::heading(field::LENSES_VIEW_HEADING, "View"),
        LENSES_VIEW_MODE.field(view, env),
        LENSES_STATUS_BAR.field(view, env),
        Field::heading(field::LENSES_SORT_HEADING, "Sort"),
        LENSES_SORT_KEY.field(view, env),
        LENSES_ORDER.field(view, env),
        LENSES_FOLDERS_FIRST.field(view, env),
        LENSES_GROUP.field(view, env),
        LENSES_GROUP_ORDER.field(view, env),
    ]
}

/// The command for an edit on a space's View page: through its row, or
/// one of the three fields that read which space it is. It works on any
/// space, customized or not, because a view is not part of the look. A lens
/// cannot turn Keep sorted off, since it always holds its order.
pub(super) fn view_edit(
    config: &Config,
    session: &mut Session,
    id: u32,
    value: &FieldValue,
) -> Option<(SpaceId, Command, FieldEffect)> {
    let space = scope_space(config, session)?;
    let mut view = space.view().clone();
    let effect = match super::setting::find(SPACE_VIEW_SETTINGS, id) {
        // The View rows read nothing from Windows.
        Some(row) => row.apply(&mut view, value, &Env::default())?,
        None => {
            edit_by_space(space, session, &mut view, id, value)?;
            FieldEffect::Layout
        }
    };
    session.dirty = true;
    Some((
        space.id,
        Command::SetSpaceView { id: space.id, view },
        effect,
    ))
}

/// An edit to one of the View page's fields that read which space it is.
/// `None` when `id` is not one, or the edit does not apply to `space`.
fn edit_by_space(
    space: &Space,
    session: &Session,
    view: &mut SpaceView,
    id: u32,
    value: &FieldValue,
) -> Option<()> {
    let include_status = session.onedrive_lenses.contains(&space.id);
    match (id, value) {
        (field::VIEW_SORT_KEY, FieldValue::Choice(index)) => {
            view.sort.key = sort_keys(include_status).get(*index)?.0;
        }
        (field::VIEW_GROUP, FieldValue::Choice(index)) => {
            view.group = group_from_choice(*index, view.group, include_status)?;
        }
        (field::VIEW_KEEP_SORTED, FieldValue::Toggle(on)) if !space.is_lens() => {
            view.keep_sorted = *on;
        }
        _ => return None,
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use deskspace_core::{GroupBy, SortKey};

    use super::super::setting::{self, check_rows_show_back_what_they_apply};
    use super::*;

    /// A view whose every row is enabled: grouped, so Group order is.
    fn grouped() -> SpaceView {
        SpaceView {
            group: Some(GroupBy {
                key: SortKey::Name,
                descending: false,
            }),
            ..SpaceView::default()
        }
    }

    #[test]
    fn every_view_row_shows_back_what_it_applied() {
        for table in [
            SPACE_VIEW_SETTINGS,
            NEW_SPACE_VIEW_SETTINGS,
            NEW_LENS_VIEW_SETTINGS,
        ] {
            assert!(
                table
                    .iter()
                    .all(|row| (row.enabled)(&grouped(), &Env::default()))
            );
            check_rows_show_back_what_they_apply(table, grouped, &Env::default());
        }
    }

    #[test]
    fn group_order_greys_while_nothing_is_grouped() {
        let flat = SpaceView::default();
        for table in [SPACE_VIEW_SETTINGS, NEW_LENS_VIEW_SETTINGS] {
            let greyed: Vec<&str> = table
                .iter()
                .filter(|row| !(row.enabled)(&flat, &Env::default()))
                .map(|row| row.label)
                .collect();
            assert_eq!(greyed, ["Group order"]);
        }
    }

    #[test]
    fn each_page_shows_every_row_of_its_table_once() {
        let view = SpaceView::default();
        let env = Env::default();
        let pages = [
            (
                SPACE_VIEW_SETTINGS,
                space_view_fields(&view, false, false, &env),
            ),
            (NEW_SPACE_VIEW_SETTINGS, new_space_view_fields(&view, &env)),
            (NEW_LENS_VIEW_SETTINGS, new_lens_view_fields(&view, &env)),
        ];
        for (table, fields) in pages {
            for row in table {
                let shown = fields.iter().filter(|field| field.id == row.id).count();
                assert_eq!(shown, 1, "{}", row.label);
                assert!(setting::find(table, row.id).is_some());
            }
        }
    }

    #[test]
    fn a_lens_ticks_and_greys_keep_sorted() {
        let fields = space_view_fields(&SpaceView::default(), true, false, &Env::default());
        let keep_sorted = fields
            .iter()
            .find(|field| field.id == field::VIEW_KEEP_SORTED)
            .unwrap();
        assert!(!keep_sorted.enabled);
        assert_eq!(
            keep_sorted.kind,
            deskspace_platform::FieldKind::Toggle { on: true }
        );
    }
}
