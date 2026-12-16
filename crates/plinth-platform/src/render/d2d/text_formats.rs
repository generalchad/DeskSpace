//! The text formats a space draws with, one set per display scale: a space's
//! text is as large on its monitor as Explorer's, and two spaces on monitors
//! of different scale each keep their own.

use std::collections::HashMap;

use windows::Win32::Graphics::DirectWrite::DWRITE_WORD_WRAPPING_EMERGENCY_BREAK;

use super::graphics::{character_trimming, make_format, role_format_for};
use super::*;
use crate::render::{BASE_DPI, ItemLayout};
use crate::win32::typography as win_typography;
use plinth_core::typography::{Role, Typography};

/// The text families, found once for every set.
#[derive(Clone, Copy)]
pub(super) struct Families {
    /// The default UI text family, as a wide string.
    pub(super) text: PCWSTR,
    /// What a role that names no family is drawn with.
    pub(super) default: &'static str,
    /// The icon font, when one is installed.
    pub(super) glyph: Option<PCWSTR>,
}

/// One display scale's formats, from the type scale in force.
pub(super) struct TextFormats {
    pub(super) dwrite: IDWriteFactory,
    pub(super) title_format: IDWriteTextFormat,
    /// Centered single-line title format for OS themes with centered titles.
    pub(super) title_center_format: IDWriteTextFormat,
    /// Like `title_format` but without ellipsis trimming, so the caret and
    /// selection positions match the text while renaming.
    pub(super) edit_format: IDWriteTextFormat,
    /// Label formats keyed by size percent, so a look's label size does not
    /// create a format on every paint.
    label_formats: HashMap<u8, IDWriteTextFormat>,
    /// Leading-aligned wrapping label formats for icon cells that draw an
    /// inline cloud status glyph before the label.
    grid_leading_label_formats: HashMap<u8, IDWriteTextFormat>,
    /// The same sizes for an inline cell's single left-aligned line.
    inline_label_formats: HashMap<u8, IDWriteTextFormat>,
    /// How many lines each icon label takes in these formats, measured once.
    pub(super) label_lines: LabelLines,
    /// The Details row and header text: one left-aligned and one
    /// right-aligned line, centered vertically.
    pub(super) details_format: IDWriteTextFormat,
    pub(super) details_right_format: IDWriteTextFormat,
    pub(super) glyph_format: Option<IDWriteTextFormat>,
    /// A space's placeholder text: centered both ways, wrapping, and breaking
    /// a long path anywhere rather than running past the edge.
    pub(super) placeholder_format: IDWriteTextFormat,
}

impl TextFormats {
    pub(super) fn new(
        dwrite: &IDWriteFactory,
        families: Families,
        dpi: u32,
    ) -> Result<Self, PlatformError> {
        Self::new_with_typography(dwrite, families, dpi, None)
    }

    pub(super) fn new_with_typography(
        dwrite: &IDWriteFactory,
        families: Families,
        dpi: u32,
        custom: Option<&Typography>,
    ) -> Result<Self, PlatformError> {
        let display = dpi as f32 / BASE_DPI as f32;
        let resolved = custom.cloned().unwrap_or_else(win_typography::current);
        let role = |role, size: f32| {
            role_format_for(dwrite, &resolved, role, size * display, families.default)
        };
        // SAFETY: plain DirectWrite resource creation on a live factory.
        unsafe {
            let title_format = role(Role::SpaceTitle, 1.0)?;
            title_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            title_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
            title_format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            trim(dwrite, &title_format)?;

            let title_center_format = role(Role::SpaceTitle, 1.0)?;
            title_center_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            title_center_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            title_center_format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            trim(dwrite, &title_center_format)?;

            let edit_format = role(Role::SpaceTitle, 1.0)?;
            edit_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            edit_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
            edit_format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;

            // One label format per size step; the painter rounds a configured
            // percent to the nearest step so it never formats during a paint.
            let mut label_formats = HashMap::new();
            let mut grid_leading_label_formats = HashMap::new();
            let mut inline_label_formats = HashMap::new();
            for percent in (LABEL_SIZE_RANGE.0..=LABEL_SIZE_RANGE.1).step_by(10) {
                let size = f32::from(percent) / 100.0;
                let format = role(Role::ItemLabel, size)?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
                format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
                trim(dwrite, &format)?;
                label_formats.insert(percent, format);

                let leading = role(Role::ItemLabel, size)?;
                leading.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
                leading.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
                leading.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
                trim(dwrite, &leading)?;
                grid_leading_label_formats.insert(percent, leading);

                // An inline cell (Small icons) has one left-aligned line
                // beside its icon, ellipsized when it runs past the cell.
                let inline = role(Role::ItemLabel, size)?;
                inline.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
                inline.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
                inline.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                trim(dwrite, &inline)?;
                inline_label_formats.insert(percent, inline);
            }

            // A Details row and header are single, vertically centered lines;
            // values can be left or right aligned.
            let details_format = role(Role::Details, 1.0)?;
            details_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            details_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
            details_format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            trim(dwrite, &details_format)?;
            let details_right_format = role(Role::Details, 1.0)?;
            details_right_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            details_right_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?;
            details_right_format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            trim(dwrite, &details_right_format)?;

            let placeholder_format = role(Role::Placeholder, 1.0)?;
            placeholder_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            placeholder_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            placeholder_format.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK)?;

            Ok(Self {
                dwrite: dwrite.clone(),
                title_format,
                title_center_format,
                edit_format,
                label_formats,
                grid_leading_label_formats,
                inline_label_formats,
                label_lines: LabelLines::default(),
                details_format,
                details_right_format,
                glyph_format: glyph_format(dwrite, families, display)?,
                placeholder_format,
            })
        }
    }

    /// The label format for a size percent and item layout, rounded to the
    /// nearest cached step.
    pub(super) fn item_label_format_for(&self, size: u8, layout: ItemLayout) -> &IDWriteTextFormat {
        let rounded = (size.clamp(LABEL_SIZE_RANGE.0, LABEL_SIZE_RANGE.1) + 5) / 10 * 10;
        let formats = match layout {
            ItemLayout::Grid => &self.label_formats,
            ItemLayout::Inline => &self.inline_label_formats,
            ItemLayout::Details | ItemLayout::Tiles | ItemLayout::Content => {
                return &self.details_format;
            }
        };
        formats
            .get(&rounded)
            .expect("every step of the range has a format")
    }

    /// Leading-aligned wrapping label format for icon cells carrying an
    /// inline cloud status glyph before line 1.
    pub(super) fn grid_leading_label_format_for(&self, size: u8) -> &IDWriteTextFormat {
        let rounded = (size.clamp(LABEL_SIZE_RANGE.0, LABEL_SIZE_RANGE.1) + 5) / 10 * 10;
        self.grid_leading_label_formats
            .get(&rounded)
            .expect("every step of the range has a format")
    }
}

/// A glyph centered both ways, at `display` times its 96-DPI size.
pub(super) fn glyph_format(
    dwrite: &IDWriteFactory,
    families: Families,
    display: f32,
) -> Result<Option<IDWriteTextFormat>, PlatformError> {
    let Some(family) = families.glyph else {
        return Ok(None);
    };
    // SAFETY: plain DirectWrite resource creation on a live factory.
    unsafe {
        let format = make_format(dwrite, family, DWRITE_FONT_WEIGHT_NORMAL, 12.0 * display)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        Ok(Some(format))
    }
}

/// Ends a line that does not fit in `format` with an ellipsis.
unsafe fn trim(dwrite: &IDWriteFactory, format: &IDWriteTextFormat) -> Result<(), PlatformError> {
    // SAFETY: live DirectWrite objects of this thread.
    unsafe {
        let sign = dwrite.CreateEllipsisTrimmingSign(format)?;
        format.SetTrimming(&character_trimming(), &sign)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    use super::*;

    #[test]
    fn a_space_s_text_grows_with_the_display() {
        // SAFETY: initialises COM on the test thread; a repeat call is
        // harmless.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let graphics = graphics().expect("graphics");
        let label = |dpi, layout| {
            let formats = graphics.text_at(dpi);
            // SAFETY: a live format of this thread.
            unsafe { formats.item_label_format_for(100, layout).GetFontSize() }
        };
        for layout in [ItemLayout::Grid, ItemLayout::Inline, ItemLayout::Details] {
            assert_eq!(label(96, layout), 12.0, "{layout:?}");
            // Windows' own icon label at 125 % and 150 %.
            assert_eq!(label(120, layout), 15.0, "{layout:?}");
            assert_eq!(label(144, layout), 18.0, "{layout:?}");
        }
        assert!(
            Rc::ptr_eq(&graphics.text_at(120), &graphics.text_at(120)),
            "a set is made once"
        );
    }

    #[test]
    fn grid_labels_follow_the_item_label_role() {
        use plinth_core::typography::{Font, Typography};

        // SAFETY: initialises COM on the test thread; a repeat call is
        // harmless.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let mut custom = Typography::new();
        custom.set(Role::ItemLabel, Font::new("", 18.0, 700));
        crate::win32::typography::set(custom);
        crate::render::d2d::rebuild_text_formats();

        let graphics = graphics().expect("graphics");
        let formats = graphics.text_at(96);
        let grid = formats.item_label_format_for(100, ItemLayout::Grid);
        let inline = formats.item_label_format_for(100, ItemLayout::Inline);
        // SAFETY: live formats of this thread.
        unsafe {
            assert_eq!(grid.GetFontSize(), 18.0);
            assert_eq!(grid.GetFontSize(), inline.GetFontSize());
            assert_eq!(grid.GetFontWeight().0, 700);
            assert_eq!(grid.GetFontWeight(), inline.GetFontWeight());
        }

        crate::win32::typography::set(Typography::default());
        crate::render::d2d::rebuild_text_formats();
    }
}
