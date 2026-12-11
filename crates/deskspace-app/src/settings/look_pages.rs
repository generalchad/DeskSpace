//! The look pages, which a space can override: Theme & colors, Background,
//! Border & shadow, and Icons & labels. Each holds every setting of the thing
//! it names, so nothing about one thing is on two pages (ROADMAP D26).

use super::ids::field;
use super::setting::{Control, Setting};
use super::tables::{
    BACKDROPS, BORDER_SOURCES, FOLD_BUTTON_VISIBILITIES, LABEL_LINES_OPTIONS, LABEL_SHADOW_OPTIONS,
    MODES, PRESETS, corner_marks,
};
use super::*;

/// The look the pages show, and what they offer to do with it.
pub(super) struct LookView<'a> {
    pub(super) look: &'a SpaceLook,
    pub(super) themes: &'a [ThemeFile],
    pub(super) system_dark: bool,
    /// The look is one space's rather than every space's.
    pub(super) for_space: bool,
    /// The look can be edited here; a space that follows All spaces shows it
    /// greyed.
    pub(super) editable: bool,
}

impl LookView<'_> {
    /// A look page of `fields`, greyed while the look cannot be edited.
    fn page(&self, title: &str, mut fields: Vec<Field>) -> SettingsPage {
        if !self.editable {
            for field in &mut fields {
                // A theme is the whole look, so it can be saved or loaded
                // before a space is customized; loading one customizes it.
                // Keep a control that was already disabled (an empty theme
                // list) disabled.
                field.enabled = is_theme_field(field.id) && field.enabled;
            }
        }
        SettingsPage {
            title: title.into(),
            fields,
        }
    }

    pub(super) fn theme_page(&self) -> SettingsPage {
        let theme = &self.look.theme;
        let palette = theme.palette(self.system_dark);
        // The row is always built so the page keeps its shape; it is disabled
        // until the folder holds a theme.
        let mut options: Vec<&str> = if self.themes.is_empty() {
            vec!["No themes found"]
        } else {
            vec!["Choose a theme\u{2026}"]
        };
        options.extend(self.themes.iter().map(|theme| theme.header.name.as_str()));
        let current = self
            .themes
            .iter()
            .position(|entry| is_current_look(entry, self.look))
            .map_or(0, |index| index + 1);
        let reset = if self.for_space {
            "Copy from All spaces"
        } else {
            "Restore default look"
        };
        self.page(
            "Theme & colors",
            vec![
                Field::heading(field::THEMES_HEADING, "Theme"),
                Field::choice(field::THEMES, "Theme", &options, current)
                    .enabled(!self.themes.is_empty()),
                Field::note(
                    field::THEMES_NOTE,
                    "A theme is a whole look: every setting on the pages under Look \
                     but the fonts.",
                ),
                Field::button(field::SAVE_THEME, "", "Save theme\u{2026}"),
                Field::button(field::LOAD_THEME, "", "Load theme\u{2026}"),
                Field::button(field::RESET, "", reset),
                Field::heading(field::COLORS_HEADING, "Colors"),
                Field::choice(
                    field::MODE,
                    "Color mode",
                    &labels(&MODES),
                    index_of(&MODES, theme.mode),
                ),
                Field::toggle(
                    field::CUSTOM_COLORS,
                    "Use custom colors instead of the color mode's",
                    theme.custom_colors,
                ),
                Field::color(field::TINT, "Background tint", palette.tint.with_alpha(255))
                    .enabled(theme.custom_colors),
                Field::color(field::TEXT, "Text", palette.title_text).enabled(theme.custom_colors),
                Field::heading(field::SELECTION_HEADING, "Selection"),
                Field::toggle(
                    field::USE_ACCENT,
                    "Use Windows accent color for the selection",
                    theme.use_accent,
                ),
                Field::color(
                    field::MARQUEE_COLOR,
                    "Selection box color",
                    theme.marquee_color.with_alpha(255),
                )
                .enabled(!theme.use_accent),
                Field::toggle(
                    field::MARQUEE_BORDER,
                    "Show selection box border",
                    theme.show_marquee_border,
                ),
            ],
        )
    }

    pub(super) fn background_page(&self) -> SettingsPage {
        let theme = &self.look.theme;
        self.page(
            "Background",
            vec![
                Field::heading(field::MATERIAL_HEADING, "Material"),
                Field::choice(
                    field::BACKDROP,
                    "Background material",
                    &labels(&BACKDROPS),
                    index_of(&BACKDROPS, theme.backdrop),
                ),
                Field::note(
                    field::COMPATIBILITY_NOTE,
                    "Clear glass at 0% tint and 0% title shading, without a border, \
                     shows only the icons and labels. Solid has no tint opacity. \
                     Desktop-hosted spaces are drawn opaque.",
                ),
                Field::slider(
                    field::TINT_OPACITY,
                    "Tint opacity",
                    (TINT_OPACITY_RANGE.0.into(), TINT_OPACITY_RANGE.1.into()),
                    theme
                        .tint_opacity
                        .clamp(TINT_OPACITY_RANGE.0, TINT_OPACITY_RANGE.1)
                        as i32,
                )
                .enabled(theme.backdrop != Backdrop::Solid),
                Field::slider(
                    field::TITLE_SHADING,
                    "Title bar shading",
                    (TITLE_SHADING_RANGE.0.into(), TITLE_SHADING_RANGE.1.into()),
                    theme
                        .title_shading
                        .clamp(TITLE_SHADING_RANGE.0, TITLE_SHADING_RANGE.1)
                        as i32,
                ),
                Field::choice(
                    field::THEME_FOLD_BUTTON,
                    "Fold button",
                    &labels(&FOLD_BUTTON_VISIBILITIES),
                    index_of(&FOLD_BUTTON_VISIBILITIES, theme.fold_button),
                ),
                Field::heading(field::CORNERS_HEADING, "Corners"),
                Field::slider(
                    field::CORNERS,
                    "Corner radius",
                    (corner::SQUARE.into(), corner::MAX.into()),
                    theme.corner_radius.min(corner::MAX).into(),
                )
                .suffix(" px")
                .marks(corner_marks()),
                Field::note(
                    field::CORNERS_NOTE,
                    "Acrylic and blur use Windows 11's own corners, up to 8 px; larger \
                     radii apply to Mica, clear glass, and solid.",
                ),
            ],
        )
    }

    pub(super) fn border_page(&self) -> SettingsPage {
        let theme = &self.look.theme;
        let palette = theme.palette(self.system_dark);
        self.page(
            "Border & shadow",
            vec![
                Field::heading(field::BORDER_HEADING, "Border"),
                Field::toggle(field::BORDER, "Show window border", theme.show_border),
                Field::slider(
                    field::BORDER_WIDTH,
                    "Border thickness",
                    (BORDER_WIDTH_RANGE.0.into(), BORDER_WIDTH_RANGE.1.into()),
                    theme
                        .border_width
                        .clamp(BORDER_WIDTH_RANGE.0, BORDER_WIDTH_RANGE.1)
                        as i32,
                )
                .suffix(" px")
                .enabled(theme.show_border),
                Field::choice(
                    field::BORDER_SOURCE,
                    "Border color",
                    &labels(&BORDER_SOURCES),
                    index_of(&BORDER_SOURCES, theme.border_source),
                )
                .enabled(theme.show_border),
                Field::color(
                    field::BORDER_COLOR,
                    "Custom border color",
                    palette.border.with_alpha(255),
                )
                .enabled(theme.show_border && theme.border_source == BorderSource::Custom),
                Field::slider(
                    field::BORDER_OPACITY,
                    "Border opacity",
                    (BORDER_OPACITY_RANGE.0.into(), BORDER_OPACITY_RANGE.1.into()),
                    theme
                        .border_opacity
                        .clamp(BORDER_OPACITY_RANGE.0, BORDER_OPACITY_RANGE.1)
                        as i32,
                )
                .enabled(theme.show_border),
                Field::heading(field::SHADOW_HEADING, "Shadow"),
                Field::toggle(field::SHADOW, "Show shadow", theme.show_shadow),
                Field::slider(
                    field::SHADOW_SIZE,
                    "Shadow size",
                    (SHADOW_SIZE_RANGE.0.into(), SHADOW_SIZE_RANGE.1.into()),
                    theme
                        .shadow_size
                        .clamp(SHADOW_SIZE_RANGE.0, SHADOW_SIZE_RANGE.1) as i32,
                )
                .suffix(" px")
                .enabled(theme.show_shadow),
                Field::slider(
                    field::SHADOW_OPACITY,
                    "Shadow opacity",
                    (SHADOW_OPACITY_RANGE.0.into(), SHADOW_OPACITY_RANGE.1.into()),
                    theme
                        .shadow_opacity
                        .clamp(SHADOW_OPACITY_RANGE.0, SHADOW_OPACITY_RANGE.1)
                        as i32,
                )
                .enabled(theme.show_shadow),
            ],
        )
    }

    pub(super) fn icons_page(&self) -> SettingsPage {
        let look = self.look;
        let theme = &look.theme;
        self.page(
            "Icons & labels",
            vec![
                Field::heading(field::ICONS_HEADING, "Icons"),
                Field::choice(
                    field::PRESET,
                    "Item preset",
                    &labels(&PRESETS),
                    index_of(&PRESETS, theme.preset),
                ),
                Field::note(
                    field::PRESET_NOTE,
                    "Match Explorer's display sets the icon size, icon spacing, and edge \
                     padding. Choose Custom to set them here.",
                ),
                ICON_SIZE.field(look),
                Field::slider(
                    field::GRID_GAP,
                    "Icon spacing",
                    (GAP_RANGE.0, GAP_RANGE.1),
                    look.gap.clamp(GAP_RANGE.0, GAP_RANGE.1),
                )
                .suffix(" px")
                .enabled(!theme.match_explorer()),
                Field::slider(
                    field::GRID_PADDING,
                    "Edge padding",
                    (GAP_RANGE.0, GAP_RANGE.1),
                    look.padding.clamp(GAP_RANGE.0, GAP_RANGE.1),
                )
                .suffix(" px")
                .enabled(!theme.match_explorer()),
                Field::heading(field::LABELS_HEADING, "Labels"),
                Field::choice(
                    field::LABEL_LINES,
                    "Label lines",
                    &labels(&LABEL_LINES_OPTIONS),
                    index_of(&LABEL_LINES_OPTIONS, theme.label_lines.clamp(1, 2)),
                ),
                Field::slider(
                    field::LABEL_SIZE,
                    "Label size",
                    (LABEL_SIZE_RANGE.0.into(), LABEL_SIZE_RANGE.1.into()),
                    theme
                        .label_size
                        .clamp(LABEL_SIZE_RANGE.0, LABEL_SIZE_RANGE.1) as i32,
                ),
                Field::choice(
                    field::LABEL_SHADOW,
                    "Label shadow",
                    &labels(&LABEL_SHADOW_OPTIONS),
                    index_of(&LABEL_SHADOW_OPTIONS, theme.label_shadow),
                ),
                Field::heading(field::OVERLAY_HEADING, "Corner badge"),
                Field::slider(
                    field::OVERLAY_SIZE,
                    "Shortcut overlay size (%)",
                    (OVERLAY_SIZE_RANGE.0.into(), OVERLAY_SIZE_RANGE.1.into()),
                    theme
                        .overlay_size
                        .clamp(OVERLAY_SIZE_RANGE.0, OVERLAY_SIZE_RANGE.1)
                        .into(),
                )
                .editable()
                .marks(vec![
                    SliderMark::new(OVERLAY_SIZE_RANGE.0.into(), "Small"),
                    SliderMark::new(OVERLAY_SIZE_DEFAULT.into(), "Default"),
                    SliderMark::new(OVERLAY_SIZE_RANGE.1.into(), "Explorer"),
                ]),
                Field::note(
                    field::OVERLAY_NOTE,
                    "How large the shell's corner badge (the shortcut arrow, a sync \
                     badge) is drawn relative to the icon. Explorer uses 100%; \
                     smaller is often easier on the eye.",
                ),
            ],
        )
    }
}

/// The look pages' fields that are rows, which `apply_look_field` applies.
pub(super) const LOOK_SETTINGS: &[Setting<SpaceLook>] = &[ICON_SIZE];

/// Explorer's display, while matched, sets the icon size.
const ICON_SIZE: Setting<SpaceLook> = Setting {
    id: field::ICON_SIZE,
    label: "Icon size (%)",
    effect: FieldEffect::Layout,
    enabled: |look| !look.theme.match_explorer(),
    control: Control::Range {
        range: (ICON_SIZE_RANGE.0 as i32, ICON_SIZE_RANGE.1 as i32),
        get: |look| look.theme.icon_size.into(),
        set: |look, value| look.theme.icon_size = value as u8,
        suffix: "%",
        editable: true,
        marks: &[
            (ICON_SIZE_RANGE.0 as i32, "Small"),
            (100, "Default"),
            (ICON_SIZE_RANGE.1 as i32, "Large"),
        ],
    },
};

/// Whether `id` is one of the theme controls, which work before a space is
/// customized.
fn is_theme_field(id: u32) -> bool {
    matches!(id, field::THEMES | field::SAVE_THEME | field::LOAD_THEME)
}

/// Whether `entry` is the look shown now. `ui_mode` is ignored because a
/// theme never changes DeskSpace's chrome.
fn is_current_look(entry: &ThemeFile, look: &SpaceLook) -> bool {
    let mut current = look.theme.clone();
    current.ui_mode = ThemeMode::System;
    let mut candidate = entry.look.theme.clone();
    candidate.ui_mode = ThemeMode::System;
    current == candidate && entry.look.gap == look.gap && entry.look.padding == look.padding
}
