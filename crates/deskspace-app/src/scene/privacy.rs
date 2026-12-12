//! Privacy mode's masking (ROADMAP D34): what a masked space's scene carries in place of the names it hides.

use deskspace_config::PrivacyChoices;
use deskspace_platform::{Masking, SpaceScene};

/// What each letter of a masked name becomes: a full block, so the text
/// already reads as a bar wherever it is drawn as text.
const MASK: char = '\u{2588}';

/// `text` with every character but whitespace replaced by `MASK`, keeping
/// its word lengths so the bars stand where the words stood.
pub(crate) fn redacted(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_whitespace() { c } else { MASK })
        .collect()
}

/// What Privacy mode hides in a space it masks, as the user chose.
pub(crate) fn hides(choices: PrivacyChoices) -> Masking {
    Masking {
        icons: choices.blur_icons,
        names: choices.hide_names,
        titles: choices.hide_titles,
    }
}

/// Masks `scene` as `masking` says, which the scene then carries so the
/// painter blurs the icons too. Hidden names are every item's label and
/// secondary texts (Details cells, a tile's or content row's lines) and
/// every group header, which names the items' types or initials; hidden
/// titles are the title and the tab names. Each becomes `redacted`.
pub(crate) fn mask(scene: &mut SpaceScene, masking: Masking) {
    scene.masked = masking;
    if masking.names {
        for item in &mut scene.items {
            item.label = redacted(&item.label);
            for cell in &mut item.cells {
                *cell = redacted(cell);
            }
        }
        for header in &mut scene.group_headers {
            header.label = redacted(&header.label);
        }
    }
    if masking.titles {
        scene.title = redacted(&scene.title);
        for tab in scene.tab_strip.iter_mut().flat_map(|strip| &mut strip.tabs) {
            tab.label = redacted(&tab.label);
        }
    }
    mask_title_tabs(scene);
}

/// Hides the names of `scene`'s title-bar tabs when it hides its titles.
/// The tabs join a scene after it is masked (`with_title_tabs`), so they are
/// masked as they join.
pub(crate) fn mask_title_tabs(scene: &mut SpaceScene) {
    if !scene.masked.titles {
        return;
    }
    for tab in scene.title_tabs.iter_mut().flat_map(|tabs| &mut tabs.tabs) {
        tab.label = redacted(&tab.label);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redacted_name_keeps_its_word_lengths_and_no_letter() {
        assert_eq!(redacted("Tax return 2026.pdf"), "███ ██████ ████████");
        assert_eq!(redacted(""), "");
        assert!(!redacted("Résumé").contains(|c: char| c.is_alphanumeric()));
    }

    #[test]
    fn each_choice_hides_its_own_part() {
        assert_eq!(
            hides(PrivacyChoices::default()),
            Masking {
                icons: true,
                names: true,
                titles: false,
            }
        );
        let titles_only = PrivacyChoices {
            blur_icons: false,
            hide_names: false,
            hide_titles: true,
            reveal_on_hover: true,
        };
        assert_eq!(
            hides(titles_only),
            Masking {
                titles: true,
                ..Masking::default()
            }
        );
    }
}
