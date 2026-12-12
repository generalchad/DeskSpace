//! Privacy mode's masking (ROADMAP D34): what a masked space's scene carries in place of its names.

use deskspace_platform::SpaceScene;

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

/// Masks `scene`: every item's label and secondary texts (Details cells, a
/// tile's or content row's lines) and every group header, which names the
/// items' types or initials, become `redacted`, and the scene says it is
/// masked so the painter blurs the icons too.
pub(crate) fn mask(scene: &mut SpaceScene) {
    scene.masked = true;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redacted_name_keeps_its_word_lengths_and_no_letter() {
        assert_eq!(redacted("Tax return 2026.pdf"), "███ ██████ ████████");
        assert_eq!(redacted(""), "");
        assert!(!redacted("Résumé").contains(|c: char| c.is_alphanumeric()));
    }
}
