//! The shared and individual Folding pages use the same controls.

use plinth_config::Config;
use plinth_core::fold::{FOLD_HOVER_DELAY_RANGE, FOLD_IDLE_SECS_RANGE, FoldOpenMode, FoldSettings};
use plinth_core::{Command, SpaceId};
use plinth_platform::{Field, FieldValue};

use super::ids::field;
use super::session::Session;
use super::setting::{self, Control, Env, Setting};
use super::tables::{FOLD_ANCHORS, FOLD_OPEN_MODES};
use super::{FieldEffect, index_of, labels, scope_space};

/// The Fold card of a space's Folding page. A space folds as it is told at
/// once, so an edit restyles it.
pub(super) const SPACE_FOLD_SETTINGS: &[Setting<FoldSettings>] = &[
    open_mode(field::SPACE_FOLD_OPEN_MODE),
    hover_delay(field::SPACE_FOLD_HOVER_DELAY),
    idle_secs(field::SPACE_FOLD_IDLE_SECS),
    compact(field::SPACE_FOLD_COMPACT),
    anchor(field::SPACE_FOLD_ANCHOR),
];

/// Shared edits preview on every space following All spaces.
pub(super) const NEW_SPACE_FOLD_SETTINGS: &[Setting<FoldSettings>] = &[
    open_mode(field::NEW_SPACE_FOLD_OPEN_MODE),
    hover_delay(field::NEW_SPACE_FOLD_HOVER_DELAY),
    idle_secs(field::NEW_SPACE_FOLD_IDLE_SECS),
    compact(field::NEW_SPACE_FOLD_COMPACT),
    anchor(field::NEW_SPACE_FOLD_ANCHOR),
];

const fn open_mode(id: u32) -> Setting<FoldSettings> {
    Setting {
        id,
        label: "Open when folded",
        effect: FieldEffect::Appearance,
        enabled: |_, _| true,
        control: Control::Choice {
            options: || labels(&FOLD_OPEN_MODES),
            get: |fold, _| index_of(&FOLD_OPEN_MODES, fold.open_mode),
            set: |fold, index, _| fold.open_mode = FOLD_OPEN_MODES[index].0,
        },
    }
}

const fn hover_delay(id: u32) -> Setting<FoldSettings> {
    Setting {
        id,
        label: "Hover delay",
        effect: FieldEffect::Appearance,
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

const fn idle_secs(id: u32) -> Setting<FoldSettings> {
    Setting {
        id,
        label: "Auto-fold after idle (0 = off)",
        effect: FieldEffect::Appearance,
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

const fn compact(id: u32) -> Setting<FoldSettings> {
    Setting {
        id,
        label: "Compact when folded",
        effect: FieldEffect::Appearance,
        enabled: |_, _| true,
        control: Control::Toggle {
            get: |fold, _| fold.compact,
            set: |fold, on, _| fold.compact = on,
        },
    }
}

const fn anchor(id: u32) -> Setting<FoldSettings> {
    Setting {
        id,
        label: "Compact anchor",
        effect: FieldEffect::Appearance,
        enabled: |fold, _| fold.compact,
        control: Control::Choice {
            options: || labels(&FOLD_ANCHORS),
            get: |fold, _| index_of(&FOLD_ANCHORS, fold.anchor),
            set: |fold, index, _| fold.anchor = FOLD_ANCHORS[index].0,
        },
    }
}

pub(super) fn folding_page(
    config: &Config,
    space: Option<&plinth_core::Space>,
    individual: bool,
    env: &Env,
) -> plinth_platform::SettingsPage {
    let shared = config.window.new_space_fold;
    let own = space.and_then(plinth_core::Space::fold);
    let mut fields = if individual {
        fold_fields(
            field::SPACE_FOLD_HEADING,
            SPACE_FOLD_SETTINGS,
            &own.unwrap_or(shared),
            env,
        )
    } else {
        fold_fields(
            field::NEW_SPACE_FOLD_HEADING,
            NEW_SPACE_FOLD_SETTINGS,
            &shared,
            env,
        )
    };
    if individual && own.is_none() {
        for field in &mut fields {
            field.enabled = false;
        }
    }
    plinth_platform::SettingsPage {
        title: "Folding".into(),
        fields,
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
    let mut fold = space.fold()?;
    // The Fold rows read nothing from Windows.
    let effect = row.apply(&mut fold, value, &Env::default())?;
    session.dirty = true;
    Some((
        space.id,
        Command::SetSpaceFold {
            id: space.id,
            fold: Some(fold),
        },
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
    fn the_two_fold_cards_hold_the_same_rows_with_their_own_ids() {
        let pairs = SPACE_FOLD_SETTINGS.iter().zip(NEW_SPACE_FOLD_SETTINGS);
        assert_eq!(SPACE_FOLD_SETTINGS.len(), NEW_SPACE_FOLD_SETTINGS.len());
        for (space, new) in pairs {
            assert_eq!(space.label, new.label);
            assert_ne!(space.id, new.id);
            assert_eq!(space.effect, FieldEffect::Appearance);
            assert_eq!(new.effect, FieldEffect::Appearance);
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
