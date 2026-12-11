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
use deskspace_core::Color;
use deskspace_platform::{Field, FieldValue, SliderMark};

/// What a row reads besides its target: the state of the screen. A color
/// shows what is on screen, which follows Windows' dark mode, and a setter
/// that turns custom colors on starts from it.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Env {
    /// Windows is in dark mode.
    pub(super) system_dark: bool,
}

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
/// Every `get` and `set` is handed the `Env`.
pub(super) enum Control<T> {
    /// A slider over `range`. An edit is clamped to `range` before `set` sees
    /// it, so `set` may narrow the value to its stored type.
    Range {
        range: (i32, i32),
        get: fn(&T, &Env) -> i32,
        set: fn(&mut T, i32, &Env),
        /// The unit after the value.
        suffix: &'static str,
        /// The value is a number box that can be typed in.
        editable: bool,
        marks: &'static [(i32, &'static str)],
    },
    /// A drop-down list. `options` are the labels of a `(value, label)`
    /// table in `tables.rs`, and `get` and `set` trade an index into that
    /// same table, so the table stays the one list. `set` only sees an index
    /// inside `options`.
    Choice {
        options: fn() -> Vec<&'static str>,
        get: fn(&T, &Env) -> usize,
        set: fn(&mut T, usize, &Env),
    },
    /// A check box.
    Toggle {
        get: fn(&T, &Env) -> bool,
        set: fn(&mut T, bool, &Env),
    },
    /// A color swatch that opens the color picker.
    Color {
        get: fn(&T, &Env) -> Color,
        set: fn(&mut T, Color, &Env),
    },
}

impl<T> Setting<T> {
    /// The field showing `target`'s value. A stored value outside the range
    /// shows clamped.
    pub(super) fn field(&self, target: &T, env: &Env) -> Field {
        let field = match &self.control {
            Control::Range {
                range,
                get,
                suffix,
                editable,
                marks,
                ..
            } => {
                let value = get(target, env).clamp(range.0, range.1);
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
            Control::Choice { options, get, .. } => {
                Field::choice(self.id, self.label, &options(), get(target, env))
            }
            Control::Toggle { get, .. } => Field::toggle(self.id, self.label, get(target, env)),
            Control::Color { get, .. } => Field::color(self.id, self.label, get(target, env)),
        };
        field.enabled((self.enabled)(target))
    }

    /// Applies an edit to `target`. `None` when `value` is not the kind of
    /// value this row's control reports. A choice outside the options
    /// changes nothing but still answers the row's effect, as a clamped
    /// slider does.
    pub(super) fn apply(
        &self,
        target: &mut T,
        value: &FieldValue,
        env: &Env,
    ) -> Option<FieldEffect> {
        match (&self.control, value) {
            (Control::Range { range, set, .. }, FieldValue::Slider(value)) => {
                set(target, (*value).clamp(range.0, range.1), env);
            }
            (Control::Choice { options, set, .. }, FieldValue::Choice(index)) => {
                if *index < options().len() {
                    set(target, *index, env);
                }
            }
            (Control::Toggle { set, .. }, FieldValue::Toggle(on)) => set(target, *on, env),
            (Control::Color { set, .. }, FieldValue::Color(color)) => set(target, *color, env),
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

    struct Target {
        value: u8,
        locked: bool,
        option: usize,
        color: Color,
    }

    impl Default for Target {
        fn default() -> Self {
            Self {
                value: 0,
                locked: false,
                option: 0,
                color: Color::rgb(0, 0, 0),
            }
        }
    }

    const ENV: Env = Env { system_dark: true };

    const RANGE: Setting<Target> = Setting {
        id: 7,
        label: "Value",
        effect: FieldEffect::Layout,
        enabled: |target| !target.locked,
        control: Control::Range {
            range: (10, 20),
            get: |target, _| target.value.into(),
            set: |target, value, _| target.value = value as u8,
            suffix: " px",
            editable: true,
            marks: &[(10, "Low"), (20, "High")],
        },
    };

    const OPTIONS: [(char, &str); 2] = [('a', "First"), ('b', "Second")];

    const CHOICE: Setting<Target> = Setting {
        id: 8,
        label: "Choice",
        effect: FieldEffect::Appearance,
        enabled: |_| true,
        control: Control::Choice {
            options: || OPTIONS.iter().map(|(_, label)| *label).collect(),
            get: |target, _| target.option,
            set: |target, index, _| target.option = index,
        },
    };

    /// A toggle whose setter reads the `Env`, as one that seeds from the
    /// screen does.
    const TOGGLE: Setting<Target> = Setting {
        id: 9,
        label: "Locked",
        effect: FieldEffect::Pending,
        enabled: |_| true,
        control: Control::Toggle {
            get: |target, _| target.locked,
            set: |target, on, env| {
                target.locked = on;
                target.value = if env.system_dark { 1 } else { 2 };
            },
        },
    };

    const COLOR: Setting<Target> = Setting {
        id: 10,
        label: "Color",
        effect: FieldEffect::Appearance,
        enabled: |target| !target.locked,
        control: Control::Color {
            get: |target, env| {
                if env.system_dark {
                    target.color
                } else {
                    Color::rgb(255, 255, 255)
                }
            },
            set: |target, color, _| target.color = color.with_alpha(255),
        },
    };

    const TABLE: &[Setting<Target>] = &[RANGE, CHOICE, TOGGLE, COLOR];

    #[test]
    fn a_range_row_shows_its_value_clamped_with_its_unit_and_marks() {
        let field = RANGE.field(
            &Target {
                value: 250,
                ..Target::default()
            },
            &ENV,
        );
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
            ..Target::default()
        };
        assert!(!RANGE.field(&locked, &ENV).enabled);
        assert!(!COLOR.field(&locked, &ENV).enabled);
    }

    #[test]
    fn an_edit_is_clamped_and_returns_the_row_s_effect() {
        let mut target = Target::default();
        assert_eq!(
            RANGE.apply(&mut target, &FieldValue::Slider(-5), &ENV),
            Some(FieldEffect::Layout)
        );
        assert_eq!(target.value, 10);
        RANGE.apply(&mut target, &FieldValue::Slider(1000), &ENV);
        assert_eq!(target.value, 20);
    }

    #[test]
    fn an_edit_of_another_kind_is_not_applied() {
        let mut target = Target {
            value: 15,
            ..Target::default()
        };
        assert_eq!(
            RANGE.apply(&mut target, &FieldValue::Toggle(true), &ENV),
            None
        );
        assert_eq!(
            CHOICE.apply(&mut target, &FieldValue::Slider(1), &ENV),
            None
        );
        assert_eq!(
            TOGGLE.apply(&mut target, &FieldValue::Choice(1), &ENV),
            None
        );
        assert_eq!(
            COLOR.apply(&mut target, &FieldValue::Toggle(true), &ENV),
            None
        );
        assert_eq!(target.value, 15);
        assert!(!target.locked);
    }

    #[test]
    fn a_choice_row_lists_its_table_and_selects_the_value() {
        let field = CHOICE.field(
            &Target {
                option: 1,
                ..Target::default()
            },
            &ENV,
        );
        assert_eq!(
            field.kind,
            FieldKind::Choice {
                options: vec!["First".to_owned(), "Second".to_owned()],
                selected: 1,
            }
        );
    }

    #[test]
    fn a_choice_edit_sets_the_index_and_one_past_the_options_changes_nothing() {
        let mut target = Target::default();
        assert_eq!(
            CHOICE.apply(&mut target, &FieldValue::Choice(1), &ENV),
            Some(FieldEffect::Appearance)
        );
        assert_eq!(target.option, 1);
        assert_eq!(
            CHOICE.apply(&mut target, &FieldValue::Choice(OPTIONS.len()), &ENV),
            Some(FieldEffect::Appearance)
        );
        assert_eq!(target.option, 1);
    }

    #[test]
    fn a_toggle_row_shows_and_sets_its_value_with_the_env() {
        let mut target = Target::default();
        assert_eq!(
            TOGGLE.field(&target, &ENV).kind,
            FieldKind::Toggle { on: false }
        );
        assert_eq!(
            TOGGLE.apply(&mut target, &FieldValue::Toggle(true), &ENV),
            Some(FieldEffect::Pending)
        );
        assert!(target.locked);
        assert_eq!(target.value, 1, "the setter read the dark screen");
        TOGGLE.apply(
            &mut target,
            &FieldValue::Toggle(true),
            &Env { system_dark: false },
        );
        assert_eq!(target.value, 2, "the setter read the light screen");
    }

    #[test]
    fn a_color_row_shows_what_its_getter_reads_from_the_env_and_sets_it_opaque() {
        let mut target = Target::default();
        assert_eq!(
            COLOR.apply(
                &mut target,
                &FieldValue::Color(Color::rgba(1, 2, 3, 4)),
                &ENV
            ),
            Some(FieldEffect::Appearance)
        );
        assert_eq!(target.color, Color::rgb(1, 2, 3));
        assert_eq!(
            COLOR.field(&target, &ENV).kind,
            FieldKind::Color {
                color: Color::rgb(1, 2, 3)
            }
        );
        assert_eq!(
            COLOR.field(&target, &Env { system_dark: false }).kind,
            FieldKind::Color {
                color: Color::rgb(255, 255, 255)
            }
        );
    }

    #[test]
    fn find_returns_the_row_with_the_id() {
        assert!(find(TABLE, 7).is_some());
        assert!(find(TABLE, 10).is_some());
        assert!(find(TABLE, 11).is_none());
    }
}
