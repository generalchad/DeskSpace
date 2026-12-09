//! A settings field as one row: its id, label, control, greyed rule, and what
//! an edit changes. A row builds its `Field` for a page and applies an edit to
//! what it edits, so a new setting is one row instead of three edits (an id, a
//! page entry, and an `apply.rs` arm).
//!
//! `T` is what the row edits, and so its scope: `SpaceLook` for a look page,
//! shared by All spaces and a customized space. Fields whose options come from
//! the session (the theme list, fonts, hotkeys, a lens's filter text) are not
//! rows; they keep their own tables.

use super::FieldEffect;
use deskspace_platform::{Field, FieldValue, SliderMark};

/// One settings field, edited on a `T`.
pub(super) struct Setting<T> {
    /// The `field::` id; never renumbered.
    pub(super) id: u32,
    /// The English label. Translation (ROADMAP F-60) replaces it here.
    pub(super) label: &'static str,
    /// What the app refreshes after an edit.
    pub(super) effect: FieldEffect,
    /// Whether the control can be used now; greyed when not.
    pub(super) enabled: fn(&T) -> bool,
    pub(super) control: Control<T>,
}

/// The control a `Setting` shows, with how it reads and writes its value.
pub(super) enum Control<T> {
    /// A slider over `range`. An edit is clamped to `range` before `set` sees
    /// it, so `set` may narrow the value to its stored type.
    Range {
        range: (i32, i32),
        get: fn(&T) -> i32,
        set: fn(&mut T, i32),
        /// The unit after the value.
        suffix: &'static str,
        /// The value is a number box that can be typed in.
        editable: bool,
        marks: &'static [(i32, &'static str)],
    },
}

impl<T> Setting<T> {
    /// The field showing `target`'s value. A stored value outside the range
    /// shows clamped.
    pub(super) fn field(&self, target: &T) -> Field {
        let field = match &self.control {
            Control::Range {
                range,
                get,
                suffix,
                editable,
                marks,
                ..
            } => {
                let value = get(target).clamp(range.0, range.1);
                let slider = Field::slider(self.id, self.label, *range, value)
                    .suffix(*suffix)
                    .marks(
                        marks
                            .iter()
                            .map(|&(value, label)| SliderMark::new(value, label))
                            .collect(),
                    );
                if *editable { slider.editable() } else { slider }
            }
        };
        field.enabled((self.enabled)(target))
    }

    /// Applies an edit to `target`. `None` when `value` is not the kind of
    /// value this row's control reports.
    pub(super) fn apply(&self, target: &mut T, value: &FieldValue) -> Option<FieldEffect> {
        match (&self.control, value) {
            (Control::Range { range, set, .. }, FieldValue::Slider(value)) => {
                set(target, (*value).clamp(range.0, range.1));
            }
            _ => return None,
        }
        Some(self.effect)
    }
}

/// The row in `table` with field id `id`.
pub(super) fn find<T>(table: &'static [Setting<T>], id: u32) -> Option<&'static Setting<T>> {
    table.iter().find(|setting| setting.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use deskspace_platform::FieldKind;

    #[derive(Default)]
    struct Target {
        value: u8,
        locked: bool,
    }

    const ROW: Setting<Target> = Setting {
        id: 7,
        label: "Value",
        effect: FieldEffect::Layout,
        enabled: |target| !target.locked,
        control: Control::Range {
            range: (10, 20),
            get: |target| target.value.into(),
            set: |target, value| target.value = value as u8,
            suffix: " px",
            editable: true,
            marks: &[(10, "Low"), (20, "High")],
        },
    };

    const TABLE: &[Setting<Target>] = &[ROW];

    #[test]
    fn a_range_row_shows_its_value_clamped_with_its_unit_and_marks() {
        let field = ROW.field(&Target {
            value: 250,
            locked: false,
        });
        assert_eq!(field.id, 7);
        assert_eq!(field.label, "Value");
        assert!(field.enabled);
        let FieldKind::Slider {
            min,
            max,
            value,
            suffix,
            editable,
            marks,
        } = field.kind
        else {
            panic!("a range row builds a slider");
        };
        assert_eq!((min, max, value), (10, 20, 20));
        assert_eq!(suffix, " px");
        assert!(editable);
        assert_eq!(
            marks,
            [SliderMark::new(10, "Low"), SliderMark::new(20, "High")]
        );
    }

    #[test]
    fn a_row_is_greyed_by_its_rule() {
        let locked = Target {
            value: 15,
            locked: true,
        };
        assert!(!ROW.field(&locked).enabled);
    }

    #[test]
    fn an_edit_is_clamped_and_returns_the_row_s_effect() {
        let mut target = Target::default();
        assert_eq!(
            ROW.apply(&mut target, &FieldValue::Slider(-5)),
            Some(FieldEffect::Layout)
        );
        assert_eq!(target.value, 10);
        ROW.apply(&mut target, &FieldValue::Slider(1000));
        assert_eq!(target.value, 20);
    }

    #[test]
    fn an_edit_of_another_kind_is_not_applied() {
        let mut target = Target {
            value: 15,
            locked: false,
        };
        assert_eq!(ROW.apply(&mut target, &FieldValue::Toggle(true)), None);
        assert_eq!(target.value, 15);
    }

    #[test]
    fn find_returns_the_row_with_the_id() {
        assert!(find(TABLE, 7).is_some());
        assert!(find(TABLE, 8).is_none());
    }
}
