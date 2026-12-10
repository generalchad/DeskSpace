//! Shared Fold settings card builder and field edit mapper for Space > View
//! and All spaces > New spaces (ROADMAP D36).

use deskspace_config::Config;
use deskspace_core::fold::{
    FOLD_HOVER_DELAY_RANGE, FOLD_IDLE_SECS_RANGE, FoldOpenMode, FoldSettings,
};
use deskspace_core::{Command, SpaceId};
use deskspace_platform::{Field, FieldValue};

use super::ids::field;
use super::session::Session;
use super::tables::{FOLD_ANCHORS, FOLD_OPEN_MODES};
use super::{FieldEffect, index_of, labels, scope_space};

pub(super) struct FoldFieldIds {
    pub heading: u32,
    pub open_mode: u32,
    pub hover_delay: u32,
    pub idle_secs: u32,
    pub compact: u32,
    pub anchor: u32,
}

pub(super) const SPACE_FOLD_IDS: FoldFieldIds = FoldFieldIds {
    heading: field::SPACE_FOLD_HEADING,
    open_mode: field::SPACE_FOLD_OPEN_MODE,
    hover_delay: field::SPACE_FOLD_HOVER_DELAY,
    idle_secs: field::SPACE_FOLD_IDLE_SECS,
    compact: field::SPACE_FOLD_COMPACT,
    anchor: field::SPACE_FOLD_ANCHOR,
};

pub(super) const NEW_SPACE_FOLD_IDS: FoldFieldIds = FoldFieldIds {
    heading: field::NEW_SPACE_FOLD_HEADING,
    open_mode: field::NEW_SPACE_FOLD_OPEN_MODE,
    hover_delay: field::NEW_SPACE_FOLD_HOVER_DELAY,
    idle_secs: field::NEW_SPACE_FOLD_IDLE_SECS,
    compact: field::NEW_SPACE_FOLD_COMPACT,
    anchor: field::NEW_SPACE_FOLD_ANCHOR,
};

pub(super) fn fold_fields(fold: FoldSettings, ids: &FoldFieldIds) -> Vec<Field> {
    vec![
        Field::heading(ids.heading, "Fold"),
        Field::choice(
            ids.open_mode,
            "Open when folded",
            &labels(&FOLD_OPEN_MODES),
            index_of(&FOLD_OPEN_MODES, fold.open_mode),
        ),
        Field::slider(
            ids.hover_delay,
            "Hover delay",
            (
                FOLD_HOVER_DELAY_RANGE.0.into(),
                FOLD_HOVER_DELAY_RANGE.1.into(),
            ),
            fold.hover_delay_ms
                .clamp(FOLD_HOVER_DELAY_RANGE.0, FOLD_HOVER_DELAY_RANGE.1)
                .into(),
        )
        .suffix(" ms")
        .enabled(fold.open_mode == FoldOpenMode::Hover),
        Field::slider(
            ids.idle_secs,
            "Auto-fold after idle (0 = off)",
            (FOLD_IDLE_SECS_RANGE.0.into(), FOLD_IDLE_SECS_RANGE.1.into()),
            fold.idle_fold_secs
                .clamp(FOLD_IDLE_SECS_RANGE.0, FOLD_IDLE_SECS_RANGE.1)
                .into(),
        )
        .suffix(" s"),
        Field::toggle(ids.compact, "Compact when folded", fold.compact),
        Field::choice(
            ids.anchor,
            "Compact anchor",
            &labels(&FOLD_ANCHORS),
            index_of(&FOLD_ANCHORS, fold.anchor),
        )
        .enabled(fold.compact),
    ]
}

pub(super) fn apply_fold_field(
    fold: &mut FoldSettings,
    ids: &FoldFieldIds,
    id: u32,
    value: &FieldValue,
) -> bool {
    match value {
        FieldValue::Choice(index) if id == ids.open_mode => {
            if let Some((mode, _)) = FOLD_OPEN_MODES.get(*index) {
                fold.open_mode = *mode;
                return true;
            }
        }
        FieldValue::Slider(v) if id == ids.hover_delay => {
            fold.hover_delay_ms = (*v).clamp(
                FOLD_HOVER_DELAY_RANGE.0.into(),
                FOLD_HOVER_DELAY_RANGE.1.into(),
            ) as u16;
            return true;
        }
        FieldValue::Slider(v) if id == ids.idle_secs => {
            fold.idle_fold_secs =
                (*v).clamp(FOLD_IDLE_SECS_RANGE.0.into(), FOLD_IDLE_SECS_RANGE.1.into()) as u16;
            return true;
        }
        FieldValue::Toggle(on) if id == ids.compact => {
            fold.compact = *on;
            return true;
        }
        FieldValue::Choice(index) if id == ids.anchor => {
            if let Some((anchor, _)) = FOLD_ANCHORS.get(*index) {
                fold.anchor = *anchor;
                return true;
            }
        }
        _ => {}
    }
    false
}

pub(super) fn fold_edit(
    config: &Config,
    session: &mut Session,
    id: u32,
    value: &FieldValue,
) -> Option<(SpaceId, Command, FieldEffect)> {
    let space = scope_space(config, session)?;
    let mut fold = space.fold();
    if !apply_fold_field(&mut fold, &SPACE_FOLD_IDS, id, value) {
        return None;
    }
    session.dirty = true;
    Some((
        space.id,
        Command::SetSpaceFold { id: space.id, fold },
        FieldEffect::Appearance,
    ))
}
