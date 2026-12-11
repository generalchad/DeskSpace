//! The Fold card a space's View page and All spaces' New spaces page share
//! (ROADMAP D36): rows over the `FoldSettings` each edits. A row is written
//! once, as a `const fn` from its page's field id and effect, and each page's
//! table names the rows it shows with its own ids.

use deskspace_config::Config;
use deskspace_core::fold::{
    FOLD_HOVER_DELAY_RANGE, FOLD_IDLE_SECS_RANGE, FoldOpenMode, FoldSettings,
};
use deskspace_core::{Command, SpaceId};
use deskspace_platform::{Field, FieldValue};

use super::ids::field;
use super::session::Session;
use super::setting::{self, Control, Env, Setting};
use super::tables::{FOLD_ANCHORS, FOLD_OPEN_MODES};
use super::{FieldEffect, index_of, labels, scope_space};

/// The Fold card of a space's View page. A space folds as it is told at
/// once, so an edit restyles it.
pub(super) const SPACE_FOLD_SETTINGS: &[Setting<FoldSettings>] = &[
    open_mode(field::SPACE_FOLD_OPEN_MODE, FieldEffect::Appearance),
    hover_delay(field::SPACE_FOLD_HOVER_DELAY, FieldEffect::Appearance),
    idle_secs(field::SPACE_FOLD_IDLE_SECS, FieldEffect::Appearance),
    compact(field::SPACE_FOLD_COMPACT, FieldEffect::Appearance),
    anchor(field::SPACE_FOLD_ANCHOR, FieldEffect::Appearance),
];

/// The Fold card of the New spaces page: the next new space's, so an edit
/// waits for Apply.
pub(super) const NEW_SPACE_FOLD_SETTINGS: &[Setting<FoldSettings>] = &[
    open_mode(field::NEW_SPACE_FOLD_OPEN_MODE, FieldEffect::Pending),
    hover_delay(field::NEW_SPACE_FOLD_HOVER_DELAY, FieldEffect::Pending),
    idle_secs(field::NEW_SPACE_FOLD_IDLE_SECS, FieldEffect::Pending),
    compact(field::NEW_SPACE_FOLD_COMPACT, FieldEffect::Pending),
    anchor(field::NEW_SPACE_FOLD_ANCHOR, FieldEffect::Pending),
];

const fn open_mode(id: u32, effect: FieldEffect) -> Setting<FoldSettings> {
    Setting {
        id,
        label: "Open when folded",
        effect,
        enabled: |_, _| true,
        control: Control::Choice {
            options: || labels(&FOLD_OPEN_MODES),
            get: |fold, _| index_of(&FOLD_OPEN_MODES, fold.open_mode),
            set: |fold, index, _| fold.open_mode = FOLD_OPEN_MODES[index].0,
        },
    }
}

const fn hover_delay(id: u32, effect: FieldEffect) -> Setting<FoldSettings> {
    Setting {
        id,
        label: "Hover delay",
        effect,
        enabled: |fold, _| fold.open_mode == FoldOpenMode::Hover,
        control: Control::Range {
            range: (
                FOLD_HOVER_DELAY_RANGE.0 as i32,
                FOLD_HOVER_DELAY_RANGE.1 as i32,
            ),
            get: |fold, _| fold.hover_delay_ms.into(),
            set: |fold, delay, _| fold.hover_delay_ms = delay as u16,
            suffix: " ms",
            editable: false,
            marks: &[],
        },
    }
}

const fn idle_secs(id: u32, effect: FieldEffect) -> Setting<FoldSettings> {
    Setting {
        id,
        label: "Auto-fold after idle (0 = off)",
        effect,
        enabled: |_, _| true,
        control: Control::Range {
            range: (FOLD_IDLE_SECS_RANGE.0 as i32, FOLD_IDLE_SECS_RANGE.1 as i32),
            get: |fold, _| fold.idle_fold_secs.into(),
            set: |fold, secs, _| fold.idle_fold_secs = secs as u16,
            suffix: " s",
            editable: false,
            marks: &[],
        },
    }
}

const fn compact(id: u32, effect: FieldEffect) -> Setting<FoldSettings> {
    Setting {
        id,
        label: "Compact when folded",
        effect,
        enabled: |_, _| true,
        control: Control::Toggle {
            get: |fold, _| fold.compact,
            set: |fold, on, _| fold.compact = on,
        },
    }
}

const fn anchor(id: u32, effect: FieldEffect) -> Setting<FoldSettings> {
    Setting {
        id,
        label: "Compact anchor",
        effect,
        enabled: |fold, _| fold.compact,
        control: Control::Choice {
            options: || labels(&FOLD_ANCHORS),
            get: |fold, _| index_of(&FOLD_ANCHORS, fold.anchor),
            set: |fold, index, _| fold.anchor = FOLD_ANCHORS[index].0,
        },
    }
}

/// The Fold card: the heading `heading`, then `rows` showing `fold`.
pub(super) fn fold_fields(
    heading: u32,
    rows: &[Setting<FoldSettings>],
    fold: &FoldSettings,
    env: &Env,
) -> Vec<Field> {
    std::iter::once(Field::heading(heading, "Fold"))
        .chain(rows.iter().map(|row| row.field(fold, env)))
        .collect()
}

/// The command for an edit on the selected space's Fold card, through its
/// row.
pub(super) fn fold_edit(
    config: &Config,
    session: &mut Session,
    id: u32,
    value: &FieldValue,
) -> Option<(SpaceId, Command, FieldEffect)> {
    let row = setting::find(SPACE_FOLD_SETTINGS, id)?;
    let space = scope_space(config, session)?;
    let mut fold = space.fold();
    // The Fold rows read nothing from Windows.
    let effect = row.apply(&mut fold, value, &Env::default())?;
    session.dirty = true;
    Some((
        space.id,
        Command::SetSpaceFold { id: space.id, fold },
        effect,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hover_and_compact() -> FoldSettings {
        FoldSettings {
            open_mode: FoldOpenMode::Hover,
            compact: true,
            ..FoldSettings::default()
        }
    }

    #[test]
    fn the_fold_rows_show_back_what_they_apply() {
        for table in [SPACE_FOLD_SETTINGS, NEW_SPACE_FOLD_SETTINGS] {
            assert!(
                table
                    .iter()
                    .all(|row| (row.enabled)(&hover_and_compact(), &Env::default()))
            );
            setting::check_rows_show_back_what_they_apply(
                table,
                hover_and_compact,
                &Env::default(),
            );
        }
    }

    #[test]
    fn the_two_fold_cards_hold_the_same_rows_with_their_own_ids_and_effects() {
        let pairs = SPACE_FOLD_SETTINGS.iter().zip(NEW_SPACE_FOLD_SETTINGS);
        assert_eq!(SPACE_FOLD_SETTINGS.len(), NEW_SPACE_FOLD_SETTINGS.len());
        for (space, new) in pairs {
            assert_eq!(space.label, new.label);
            assert_ne!(space.id, new.id);
            assert_eq!(space.effect, FieldEffect::Appearance);
            assert_eq!(new.effect, FieldEffect::Pending);
        }
    }

    #[test]
    fn the_hover_delay_and_anchor_grey_by_the_mode_and_compact_bar() {
        let fields = fold_fields(
            field::SPACE_FOLD_HEADING,
            SPACE_FOLD_SETTINGS,
            &FoldSettings::default(),
            &Env::default(),
        );
        let greyed: Vec<u32> = fields
            .iter()
            .filter(|field| !field.enabled)
            .map(|field| field.id)
            .collect();
        assert_eq!(
            greyed,
            [field::SPACE_FOLD_HOVER_DELAY, field::SPACE_FOLD_ANCHOR]
        );
    }
}
