//! The Fonts page: a card per text role the spaces draw, with its family,
//! size, and weight, and a reset. An edit writes `Config::typography`, which
//! the spaces preview at once and Apply saves.

use deskspace_config::Config;
use deskspace_core::typography::{Font, Role};
use deskspace_platform::{Field, FieldValue, SettingsPage};

use super::FieldEffect;
use super::ids::field;
use crate::font_choices::Part;

/// The field id of `role`'s heading (`None`) or one of its choices.
fn font_field(role: Role, part: Option<Part>) -> u32 {
    let slot = part.map_or(0, |part| {
        1 + Part::ALL
            .iter()
            .position(|each| *each == part)
            .expect("every part is in ALL") as u32
    });
    field::FONTS + role as u32 * field::FONT_SLOTS + slot
}

/// The role and choice a font field id names.
fn font_choice(id: u32) -> Option<(Role, Part)> {
    Role::SPACES
        .into_iter()
        .flat_map(|role| Part::ALL.map(|part| (role, part)))
        .find(|(role, part)| font_field(*role, Some(*part)) == id)
}

/// The Fonts page, showing `config`'s fonts. `installed` is every installed
/// family, sorted.
pub(super) fn font_page(config: &Config, installed: &[String]) -> SettingsPage {
    let mut fields = Vec::new();
    for role in Role::SPACES {
        let font = config.typography.font(role);
        fields.push(Field::heading(font_field(role, None), role.label()));
        for part in Part::ALL {
            let (options, selected) = part.options(font, installed);
            let options: Vec<&str> = options.iter().map(String::as_str).collect();
            fields.push(Field::choice(
                font_field(role, Some(part)),
                part.label(),
                &options,
                selected,
            ));
            if part == Part::Family
                && let Some(note) = role.note()
            {
                fields.push(Field::note(field::FONT_NOTES + role as u32, note));
            }
        }
    }
    fields.push(Field::button(field::RESET_FONTS, "", "Reset to defaults"));
    SettingsPage {
        title: "Fonts".into(),
        fields,
    }
}

/// Applies a font choice's edit to `config`; `None` when `id` is not one.
pub(super) fn apply_font_field(
    config: &mut Config,
    id: u32,
    value: &FieldValue,
    installed: &[String],
) -> Option<FieldEffect> {
    let (role, part) = font_choice(id)?;
    let FieldValue::Choice(index) = value else {
        return None;
    };
    let font = part.pick(config.typography.font(role), *index, installed);
    config.typography.set(role, font);
    Some(FieldEffect::Fonts)
}

/// The Fonts page's "Reset to defaults", previewed like any edit.
pub fn reset_fonts(config: &mut Config) {
    for role in Role::SPACES {
        config.typography.set(role, Font::default_for(role));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed() -> Vec<String> {
        ["Arial", "Consolas"].map(String::from).to_vec()
    }

    #[test]
    fn the_font_ids_stay_inside_their_block() {
        let last = field::FONTS + Role::ALL.len() as u32 * field::FONT_SLOTS - 1;
        assert!(last < field::FONT_NOTES, "the choices end before the notes");
        let last_note = field::FONT_NOTES + Role::ALL.len() as u32 - 1;
        assert!(last_note < field::RESET_FONTS);
        for role in Role::SPACES {
            for part in Part::ALL {
                assert_eq!(
                    font_choice(font_field(role, Some(part))),
                    Some((role, part))
                );
            }
            assert_eq!(font_choice(font_field(role, None)), None, "a heading");
        }
    }

    #[test]
    fn a_pick_writes_the_config_and_previews_the_fonts() {
        let mut config = Config::new();
        let id = font_field(Role::SpaceTitle, Some(Part::Family));
        let effect = apply_font_field(&mut config, id, &FieldValue::Choice(2), &installed());
        assert_eq!(effect, Some(FieldEffect::Fonts));
        assert_eq!(config.typography.font(Role::SpaceTitle).family, "Consolas");
        let id = font_field(Role::SpaceTitle, Some(Part::Weight));
        apply_font_field(&mut config, id, &FieldValue::Choice(2), &installed());
        assert_eq!(config.typography.font(Role::SpaceTitle).weight, 700);
    }

    #[test]
    fn a_window_role_has_no_field() {
        assert_eq!(
            font_choice(font_field(Role::Body, Some(Part::Family))),
            None
        );
    }

    #[test]
    fn a_reset_puts_back_the_spaces_fonts() {
        let mut config = Config::new();
        config
            .typography
            .set(Role::SpaceTitle, Font::new("Arial", 20.0, 700));
        reset_fonts(&mut config);
        assert_eq!(config.typography, Default::default());
    }

    #[test]
    fn the_page_shows_each_role_as_a_card_of_three_choices() {
        let page = font_page(&Config::new(), &installed());
        let headings = page
            .fields
            .iter()
            .filter(|field| matches!(field.kind, deskspace_platform::FieldKind::Heading))
            .count();
        assert_eq!(headings, Role::SPACES.len());
        let family = page
            .fields
            .iter()
            .find(|field| field.id == font_field(Role::ItemLabel, Some(Part::Family)))
            .expect("the item label's family");
        assert!(matches!(
            &family.kind,
            deskspace_platform::FieldKind::Choice { options, selected: 0 }
                if options[0] == "Windows default" && options.len() == 3
        ));
    }
}
