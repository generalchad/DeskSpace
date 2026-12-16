//! The look pages, which a space can override: Theme & colors, Background,
//! Border & shadow, and Icons & labels. Each holds every setting of the thing
//! it names, so nothing about one thing is on two pages (ROADMAP D26).

mod chrome_rows;

use super::ids::field;
use super::setting::{Control, Env, Setting};
use super::tables::{
    BACKDROPS, BORDER_SOURCES, CORNER_MARKS, FOLD_BUTTON_VISIBILITIES, LABEL_LINES_OPTIONS,
    LABEL_SHADOW_OPTIONS, MODES, PRESETS, SCROLL_BAR_SHAPES, SCROLL_BAR_SOURCES, SCROLL_BAR_WIDTHS,
};
use super::*;
use chrome_rows::{
    CONTROL_STYLE, CORNER_ROUNDING, FRAME_STYLE, ITEM_HIGHLIGHT_RADIUS, SCROLL_BAR_ARROWS,
    SCROLL_BAR_STYLE, SCROLL_BAR_TRACK_COLOR, SURFACE_SHEEN, TITLE_ALIGNMENT, TITLE_BAR_STYLE,
    TITLE_COLOR_SOURCE, TITLE_DIVIDER, TITLE_FILL_COLOR, TITLE_FILL_END, TITLE_HEIGHT,
    TITLE_TEXT_COLOR, TITLE_TEXT_EFFECT, TITLE_TEXT_SOURCE,
};

/// The look the pages show, and what they offer to do with it.
pub(super) struct LookView<'a> {
    pub(super) look: &'a SpaceLook,
    pub(super) themes: &'a [ThemeFile],
    pub(super) env: Env,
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
        let (look, env) = (self.look, &self.env);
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
                     (including space fonts on All spaces).",
                ),
                Field::button(field::SAVE_THEME, "", "Save theme\u{2026}"),
                Field::button(field::LOAD_THEME, "", "Load theme\u{2026}"),
                Field::button(field::RESET, "", reset),
                Field::heading(field::COLORS_HEADING, "Colors"),
                MODE.field(look, env),
                CUSTOM_COLORS.field(look, env),
                TINT.field(look, env),
                TEXT.field(look, env),
                Field::heading(field::TITLE_BAR_HEADING, "Title bar"),
                TITLE_BAR_STYLE.field(look, env),
                TITLE_COLOR_SOURCE.field(look, env),
                TITLE_FILL_COLOR.field(look, env),
                TITLE_FILL_END.field(look, env),
                TITLE_TEXT_SOURCE.field(look, env),
                TITLE_TEXT_COLOR.field(look, env),
                TITLE_ALIGNMENT.field(look, env),
                TITLE_TEXT_EFFECT.field(look, env),
                TITLE_DIVIDER.field(look, env),
                TITLE_HEIGHT.field(look, env),
                Field::heading(field::SELECTION_HEADING, "Selection"),
                CONTROL_STYLE.field(look, env),
                ITEM_HIGHLIGHT_RADIUS.field(look, env),
                USE_ACCENT.field(look, env),
                MARQUEE_COLOR.field(look, env),
                MARQUEE_BORDER.field(look, env),
            ],
        )
    }

    pub(super) fn background_page(&self) -> SettingsPage {
        let (look, env) = (self.look, &self.env);
        self.page(
            "Background",
            vec![
                Field::heading(field::MATERIAL_HEADING, "Material"),
                BACKDROP.field(look, env),
                Field::note(
                    field::COMPATIBILITY_NOTE,
                    "Clear glass at 0% tint and 0% title shading, without a border, \
                     shows only the icons and labels. Solid has no tint opacity. \
                     Desktop-hosted spaces are drawn opaque.",
                ),
                TINT_OPACITY.field(look, env),
                SURFACE_SHEEN.field(look, env),
                TITLE_SHADING.field(look, env),
                THEME_FOLD_BUTTON.field(look, env),
                Field::heading(field::SCROLL_BAR_HEADING, "Scroll bar"),
                AUTO_HIDE_SCROLL_BAR.field(look, env),
                Field::note(
                    field::AUTO_HIDE_SCROLL_BAR_NOTE,
                    "An auto-hidden scroll bar shows while the pointer is over the \
                     space, or after a click in it until you click elsewhere.",
                ),
                SCROLL_BAR_STYLE.field(look, env),
                SCROLL_BAR_WIDTH.field(look, env),
                SCROLL_BAR_SHAPE.field(look, env),
                SCROLL_BAR_ARROWS.field(look, env),
                SCROLL_BAR_SOURCE.field(look, env),
                SCROLL_BAR_COLOR.field(look, env),
                SCROLL_BAR_TRACK_COLOR.field(look, env),
                SCROLL_BAR_OPACITY.field(look, env),
                Field::heading(field::CORNERS_HEADING, "Corners"),
                CORNERS.field(look, env),
                CORNER_ROUNDING.field(look, env),
                Field::note(
                    field::CORNERS_NOTE,
                    "Acrylic and blur use Windows 11's own corners, up to 8 px; larger \
                     radii apply to Mica, clear glass, and solid.",
                ),
            ],
        )
    }

    pub(super) fn border_page(&self) -> SettingsPage {
        let (look, env) = (self.look, &self.env);
        self.page(
            "Border & shadow",
            vec![
                Field::heading(field::BORDER_HEADING, "Border"),
                FRAME_STYLE.field(look, env),
                BORDER.field(look, env),
                BORDER_WIDTH.field(look, env),
                BORDER_SOURCE.field(look, env),
                BORDER_COLOR.field(look, env),
                BORDER_OPACITY.field(look, env),
                Field::heading(field::SHADOW_HEADING, "Shadow"),
                SHADOW.field(look, env),
                SHADOW_SIZE.field(look, env),
                SHADOW_OPACITY.field(look, env),
            ],
        )
    }

    pub(super) fn icons_page(&self) -> SettingsPage {
        let (look, env) = (self.look, &self.env);
        self.page(
            "Icons & labels",
            vec![
                Field::heading(field::ICONS_HEADING, "Icons"),
                PRESET.field(look, env),
                Field::note(
                    field::PRESET_NOTE,
                    "Match Explorer's display sets the icon size, icon spacing, and edge \
                     padding. Choose Custom to set them here.",
                ),
                ICON_SIZE.field(look, env),
                GRID_GAP.field(look, env),
                GRID_PADDING.field(look, env),
                Field::heading(field::LABELS_HEADING, "Labels"),
                LABEL_LINES.field(look, env),
                LABEL_SIZE.field(look, env),
                LABEL_SHADOW.field(look, env),
                Field::heading(field::OVERLAY_HEADING, "Corner badge"),
                OVERLAY_SIZE.field(look, env),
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
pub(super) const LOOK_SETTINGS: &[Setting<SpaceLook>] = &[
    MODE,
    CUSTOM_COLORS,
    TINT,
    TEXT,
    USE_ACCENT,
    MARQUEE_COLOR,
    MARQUEE_BORDER,
    BACKDROP,
    TINT_OPACITY,
    TITLE_SHADING,
    THEME_FOLD_BUTTON,
    AUTO_HIDE_SCROLL_BAR,
    SCROLL_BAR_WIDTH,
    SCROLL_BAR_SHAPE,
    SCROLL_BAR_SOURCE,
    SCROLL_BAR_COLOR,
    SCROLL_BAR_OPACITY,
    CORNERS,
    BORDER,
    BORDER_WIDTH,
    BORDER_SOURCE,
    BORDER_COLOR,
    BORDER_OPACITY,
    SHADOW,
    SHADOW_SIZE,
    SHADOW_OPACITY,
    PRESET,
    ICON_SIZE,
    GRID_GAP,
    GRID_PADDING,
    LABEL_LINES,
    LABEL_SIZE,
    LABEL_SHADOW,
    OVERLAY_SIZE,
    TITLE_BAR_STYLE,
    TITLE_COLOR_SOURCE,
    TITLE_FILL_COLOR,
    TITLE_FILL_END,
    TITLE_TEXT_SOURCE,
    TITLE_TEXT_COLOR,
    TITLE_ALIGNMENT,
    TITLE_TEXT_EFFECT,
    TITLE_DIVIDER,
    TITLE_HEIGHT,
    FRAME_STYLE,
    CORNER_ROUNDING,
    SURFACE_SHEEN,
    CONTROL_STYLE,
    ITEM_HIGHLIGHT_RADIUS,
    SCROLL_BAR_STYLE,
    SCROLL_BAR_ARROWS,
    SCROLL_BAR_TRACK_COLOR,
];

/// The shadow rows, which the debug window edits too (`apply_shadow_edit`).
pub(super) const SHADOW_SETTINGS: [&Setting<SpaceLook>; 3] =
    [&SHADOW, &SHADOW_SIZE, &SHADOW_OPACITY];

const MODE: Setting<SpaceLook> = Setting {
    id: field::MODE,
    label: "Color mode",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&MODES),
        get: |look, _| index_of(&MODES, look.theme.mode),
        set: |look, index, _| look.theme.mode = MODES[index].0,
    },
};

/// Turning custom colors on starts them from the colors on screen rather
/// than stale ones.
const CUSTOM_COLORS: Setting<SpaceLook> = Setting {
    id: field::CUSTOM_COLORS,
    label: "Use custom colors instead of the color mode's",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |look, _| look.theme.custom_colors,
        set: |look, on, env| {
            let theme = &mut look.theme;
            if on && !theme.custom_colors {
                let palette = theme.palette(env.system_dark);
                theme.tint = palette.tint.with_alpha(255);
                theme.text = palette.title_text;
            }
            theme.custom_colors = on;
        },
    },
};

/// Shows the mode's tint, greyed, until custom colors are on.
const TINT: Setting<SpaceLook> = Setting {
    id: field::TINT,
    label: "Background tint",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.custom_colors,
    control: Control::Color {
        get: |look, env| look.theme.palette(env.system_dark).tint.with_alpha(255),
        set: |look, color, _| look.theme.tint = color.with_alpha(255),
    },
};

/// Shows the mode's text color, greyed, until custom colors are on.
const TEXT: Setting<SpaceLook> = Setting {
    id: field::TEXT,
    label: "Text",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.custom_colors,
    control: Control::Color {
        get: |look, env| look.theme.palette(env.system_dark).item_text,
        set: |look, color, _| look.theme.text = color.with_alpha(255),
    },
};

const USE_ACCENT: Setting<SpaceLook> = Setting {
    id: field::USE_ACCENT,
    label: "Use Windows accent color for the selection",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |look, _| look.theme.use_accent,
        set: |look, on, _| look.theme.use_accent = on,
    },
};

/// Greyed while the selection follows the Windows accent color.
const MARQUEE_COLOR: Setting<SpaceLook> = Setting {
    id: field::MARQUEE_COLOR,
    label: "Selection box color",
    effect: FieldEffect::Appearance,
    enabled: |look, _| !look.theme.use_accent,
    control: Control::Color {
        get: |look, _| look.theme.marquee_color.with_alpha(255),
        set: |look, color, _| look.theme.marquee_color = color.with_alpha(255),
    },
};

const MARQUEE_BORDER: Setting<SpaceLook> = Setting {
    id: field::MARQUEE_BORDER,
    label: "Show selection box border",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |look, _| look.theme.show_marquee_border,
        set: |look, on, _| look.theme.show_marquee_border = on,
    },
};

const BACKDROP: Setting<SpaceLook> = Setting {
    id: field::BACKDROP,
    label: "Background material",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&BACKDROPS),
        get: |look, _| index_of(&BACKDROPS, look.theme.backdrop),
        set: |look, index, _| look.theme.backdrop = BACKDROPS[index].0,
    },
};

/// A solid background has no tint opacity.
const TINT_OPACITY: Setting<SpaceLook> = Setting {
    id: field::TINT_OPACITY,
    label: "Tint opacity",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.backdrop != Backdrop::Solid,
    control: Control::Range {
        range: (TINT_OPACITY_RANGE.0 as i32, TINT_OPACITY_RANGE.1 as i32),
        get: |look, _| look.theme.tint_opacity.into(),
        set: |look, value, _| look.theme.tint_opacity = value as u8,
        suffix: "%",
        editable: false,
        marks: &[],
    },
};

const TITLE_SHADING: Setting<SpaceLook> = Setting {
    id: field::TITLE_SHADING,
    label: "Title bar shading",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Range {
        range: (TITLE_SHADING_RANGE.0 as i32, TITLE_SHADING_RANGE.1 as i32),
        get: |look, _| look.theme.title_shading.into(),
        set: |look, value, _| look.theme.title_shading = value as u8,
        suffix: "%",
        editable: false,
        marks: &[],
    },
};

const THEME_FOLD_BUTTON: Setting<SpaceLook> = Setting {
    id: field::THEME_FOLD_BUTTON,
    label: "Fold button",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&FOLD_BUTTON_VISIBILITIES),
        get: |look, _| index_of(&FOLD_BUTTON_VISIBILITIES, look.theme.fold_button),
        set: |look, index, _| look.theme.fold_button = FOLD_BUTTON_VISIBILITIES[index].0,
    },
};

const AUTO_HIDE_SCROLL_BAR: Setting<SpaceLook> = Setting {
    id: field::AUTO_HIDE_SCROLL_BAR,
    label: "Auto-hide scroll bar",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |look, _| look.theme.auto_hide_scroll_bar,
        set: |look, on, _| look.theme.auto_hide_scroll_bar = on,
    },
};

const SCROLL_BAR_WIDTH: Setting<SpaceLook> = Setting {
    id: field::SCROLL_BAR_WIDTH,
    label: "Scroll bar width",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&SCROLL_BAR_WIDTHS),
        get: |look, _| index_of(&SCROLL_BAR_WIDTHS, look.theme.scroll_bar_width),
        set: |look, index, _| look.theme.scroll_bar_width = SCROLL_BAR_WIDTHS[index].0,
    },
};

const SCROLL_BAR_SHAPE: Setting<SpaceLook> = Setting {
    id: field::SCROLL_BAR_SHAPE,
    label: "Scroll bar ends",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&SCROLL_BAR_SHAPES),
        get: |look, _| index_of(&SCROLL_BAR_SHAPES, look.theme.scroll_bar_shape),
        set: |look, index, _| look.theme.scroll_bar_shape = SCROLL_BAR_SHAPES[index].0,
    },
};

/// Choosing a custom scroll bar starts it from the bar's color on screen, as
/// `BORDER_SOURCE` does.
const SCROLL_BAR_SOURCE: Setting<SpaceLook> = Setting {
    id: field::SCROLL_BAR_SOURCE,
    label: "Scroll bar color",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&SCROLL_BAR_SOURCES),
        get: |look, _| index_of(&SCROLL_BAR_SOURCES, look.theme.scroll_bar_source),
        set: |look, index, env| {
            let theme = &mut look.theme;
            let source = SCROLL_BAR_SOURCES[index].0;
            if source == ScrollBarColor::Custom && theme.scroll_bar_source != ScrollBarColor::Custom
            {
                theme.scroll_bar_color = theme.palette(env.system_dark).scroll_bar.with_alpha(255);
            }
            theme.scroll_bar_source = source;
        },
    },
};

/// Shows the bar's color, greyed, unless the bar is a custom color.
const SCROLL_BAR_COLOR: Setting<SpaceLook> = Setting {
    id: field::SCROLL_BAR_COLOR,
    label: "Custom scroll bar color",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.scroll_bar_source == ScrollBarColor::Custom,
    control: Control::Color {
        get: |look, env| {
            look.theme
                .palette(env.system_dark)
                .scroll_bar
                .with_alpha(255)
        },
        set: |look, color, _| look.theme.scroll_bar_color = color.with_alpha(255),
    },
};

const SCROLL_BAR_OPACITY: Setting<SpaceLook> = Setting {
    id: field::SCROLL_BAR_OPACITY,
    label: "Scroll bar opacity",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Range {
        range: (
            SCROLL_BAR_OPACITY_RANGE.0 as i32,
            SCROLL_BAR_OPACITY_RANGE.1 as i32,
        ),
        get: |look, _| look.theme.scroll_bar_opacity.into(),
        set: |look, value, _| look.theme.scroll_bar_opacity = value as u8,
        suffix: "%",
        editable: false,
        marks: &[],
    },
};

const CORNERS: Setting<SpaceLook> = Setting {
    id: field::CORNERS,
    label: "Corner radius",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Range {
        range: (corner::SQUARE as i32, corner::MAX as i32),
        get: |look, _| look.theme.corner_radius.into(),
        set: |look, value, _| look.theme.corner_radius = value as u8,
        suffix: " px",
        editable: false,
        marks: CORNER_MARKS,
    },
};

const BORDER: Setting<SpaceLook> = Setting {
    id: field::BORDER,
    label: "Show window border",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |look, _| look.theme.show_border,
        set: |look, on, _| look.theme.show_border = on,
    },
};

const BORDER_WIDTH: Setting<SpaceLook> = Setting {
    id: field::BORDER_WIDTH,
    label: "Border thickness",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.show_border,
    control: Control::Range {
        range: (BORDER_WIDTH_RANGE.0 as i32, BORDER_WIDTH_RANGE.1 as i32),
        get: |look, _| look.theme.border_width.into(),
        set: |look, value, _| look.theme.border_width = value as u8,
        suffix: " px",
        editable: false,
        marks: &[],
    },
};

/// Choosing a custom border starts it from the border on screen rather than
/// a stale color.
const BORDER_SOURCE: Setting<SpaceLook> = Setting {
    id: field::BORDER_SOURCE,
    label: "Border color",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.show_border,
    control: Control::Choice {
        options: || labels(&BORDER_SOURCES),
        get: |look, _| index_of(&BORDER_SOURCES, look.theme.border_source),
        set: |look, index, env| {
            let theme = &mut look.theme;
            let source = BORDER_SOURCES[index].0;
            if source == BorderSource::Custom && theme.border_source != BorderSource::Custom {
                theme.border_color = theme.palette(env.system_dark).border.with_alpha(255);
            }
            theme.border_source = source;
        },
    },
};

/// Shows the border on screen, greyed, unless the border is a custom one.
const BORDER_COLOR: Setting<SpaceLook> = Setting {
    id: field::BORDER_COLOR,
    label: "Custom border color",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.show_border && look.theme.border_source == BorderSource::Custom,
    control: Control::Color {
        get: |look, env| look.theme.palette(env.system_dark).border.with_alpha(255),
        set: |look, color, _| look.theme.border_color = color.with_alpha(255),
    },
};

const BORDER_OPACITY: Setting<SpaceLook> = Setting {
    id: field::BORDER_OPACITY,
    label: "Border opacity",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.show_border,
    control: Control::Range {
        range: (BORDER_OPACITY_RANGE.0 as i32, BORDER_OPACITY_RANGE.1 as i32),
        get: |look, _| look.theme.border_opacity.into(),
        set: |look, value, _| look.theme.border_opacity = value as u8,
        suffix: "%",
        editable: false,
        marks: &[],
    },
};

const SHADOW: Setting<SpaceLook> = Setting {
    id: field::SHADOW,
    label: "Show shadow",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |look, _| look.theme.show_shadow,
        set: |look, on, _| look.theme.show_shadow = on,
    },
};

const SHADOW_SIZE: Setting<SpaceLook> = Setting {
    id: field::SHADOW_SIZE,
    label: "Shadow size",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.show_shadow,
    control: Control::Range {
        range: (SHADOW_SIZE_RANGE.0 as i32, SHADOW_SIZE_RANGE.1 as i32),
        get: |look, _| look.theme.shadow_size.into(),
        set: |look, value, _| look.theme.shadow_size = value as u8,
        suffix: " px",
        editable: false,
        marks: &[],
    },
};

const SHADOW_OPACITY: Setting<SpaceLook> = Setting {
    id: field::SHADOW_OPACITY,
    label: "Shadow opacity",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.show_shadow,
    control: Control::Range {
        range: (SHADOW_OPACITY_RANGE.0 as i32, SHADOW_OPACITY_RANGE.1 as i32),
        get: |look, _| look.theme.shadow_opacity.into(),
        set: |look, value, _| look.theme.shadow_opacity = value as u8,
        suffix: "%",
        editable: false,
        marks: &[],
    },
};

/// Explorer's display, while matched, sets the icon size.
const ICON_SIZE: Setting<SpaceLook> = Setting {
    id: field::ICON_SIZE,
    label: "Icon size (%)",
    effect: FieldEffect::Layout,
    enabled: |look, _| !look.theme.match_explorer(),
    control: Control::Range {
        range: (ICON_SIZE_RANGE.0 as i32, ICON_SIZE_RANGE.1 as i32),
        get: |look, _| look.theme.icon_size.into(),
        set: |look, value, _| look.theme.icon_size = value as u8,
        suffix: "%",
        editable: true,
        marks: &[
            (ICON_SIZE_RANGE.0 as i32, "Small"),
            (100, "Default"),
            (ICON_SIZE_RANGE.1 as i32, "Large"),
        ],
    },
};

/// Matching Explorer's display also takes its icon size and spacing, so the
/// grid re-flows rather than only restyling.
const PRESET: Setting<SpaceLook> = Setting {
    id: field::PRESET,
    label: "Item preset",
    effect: FieldEffect::Layout,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&PRESETS),
        get: |look, _| index_of(&PRESETS, look.theme.preset),
        set: |look, index, _| look.theme.preset = PRESETS[index].0,
    },
};

/// Explorer's display, while matched, sets the spacing.
const GRID_GAP: Setting<SpaceLook> = Setting {
    id: field::GRID_GAP,
    label: "Icon spacing",
    effect: FieldEffect::Layout,
    enabled: |look, _| !look.theme.match_explorer(),
    control: Control::Range {
        range: GAP_RANGE,
        get: |look, _| look.gap,
        set: |look, value, _| look.gap = value,
        suffix: " px",
        editable: false,
        marks: &[],
    },
};

/// Explorer's display, while matched, sets the padding.
const GRID_PADDING: Setting<SpaceLook> = Setting {
    id: field::GRID_PADDING,
    label: "Edge padding",
    effect: FieldEffect::Layout,
    enabled: |look, _| !look.theme.match_explorer(),
    control: Control::Range {
        range: GAP_RANGE,
        get: |look, _| look.padding,
        set: |look, value, _| look.padding = value,
        suffix: " px",
        editable: false,
        marks: &[],
    },
};

/// A stored count outside one or two lines shows as the nearer.
const LABEL_LINES: Setting<SpaceLook> = Setting {
    id: field::LABEL_LINES,
    label: "Label lines",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&LABEL_LINES_OPTIONS),
        get: |look, _| index_of(&LABEL_LINES_OPTIONS, look.theme.label_lines.clamp(1, 2)),
        set: |look, index, _| look.theme.label_lines = LABEL_LINES_OPTIONS[index].0,
    },
};

const LABEL_SIZE: Setting<SpaceLook> = Setting {
    id: field::LABEL_SIZE,
    label: "Label size",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Range {
        range: (LABEL_SIZE_RANGE.0 as i32, LABEL_SIZE_RANGE.1 as i32),
        get: |look, _| look.theme.label_size.into(),
        set: |look, value, _| look.theme.label_size = value as u8,
        suffix: "%",
        editable: false,
        marks: &[],
    },
};

const LABEL_SHADOW: Setting<SpaceLook> = Setting {
    id: field::LABEL_SHADOW,
    label: "Label shadow",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&LABEL_SHADOW_OPTIONS),
        get: |look, _| index_of(&LABEL_SHADOW_OPTIONS, look.theme.label_shadow),
        set: |look, index, _| look.theme.label_shadow = LABEL_SHADOW_OPTIONS[index].0,
    },
};

const OVERLAY_SIZE: Setting<SpaceLook> = Setting {
    id: field::OVERLAY_SIZE,
    label: "Shortcut overlay size (%)",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Range {
        range: (OVERLAY_SIZE_RANGE.0 as i32, OVERLAY_SIZE_RANGE.1 as i32),
        get: |look, _| look.theme.overlay_size.into(),
        set: |look, value, _| look.theme.overlay_size = value as u8,
        suffix: "%",
        editable: true,
        marks: &[
            (OVERLAY_SIZE_RANGE.0 as i32, "Small"),
            (OVERLAY_SIZE_DEFAULT as i32, "Default"),
            (OVERLAY_SIZE_RANGE.1 as i32, "Explorer"),
        ],
    },
};

/// Whether `id` is one of the theme controls, which work before a space is
/// customized.
fn is_theme_field(id: u32) -> bool {
    matches!(id, field::THEMES | field::SAVE_THEME | field::LOAD_THEME)
}

/// Whether `entry` is the look shown now. `ui_mode` is ignored because a
/// theme never changes Plinth's chrome. `typography: None` and the default
/// `Typography::new()` are treated as equivalent so `"Windows 11"` matches the
/// default state.
fn is_current_look(entry: &ThemeFile, look: &SpaceLook) -> bool {
    let mut current = look.theme.clone();
    current.ui_mode = ThemeMode::System;
    let mut candidate = entry.look.theme.clone();
    candidate.ui_mode = ThemeMode::System;
    let default_typo = plinth_core::typography::Typography::new();
    let look_typo = look.typography.as_ref().unwrap_or(&default_typo);
    let entry_typo = entry.look.typography.as_ref().unwrap_or(&default_typo);
    current == candidate
        && entry.look.gap == look.gap
        && entry.look.padding == look.padding
        && entry.look.title_height == look.title_height
        && look_typo == entry_typo
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::setting;

    #[test]
    fn every_look_row_shows_back_what_it_applied() {
        // Every control enabled, so a color shows its own value rather than
        // the color mode's or the border source's.
        let look = || {
            let mut look = SpaceLook::default();
            look.theme.custom_colors = true;
            look.theme.use_accent = false;
            look.theme.show_border = true;
            look.theme.border_source = BorderSource::Custom;
            look.theme.scroll_bar_source = ScrollBarColor::Custom;
            look.theme.scroll_bar_style = plinth_core::ScrollBarStyle::FlatTracked;
            look.theme.title_bar_style = plinth_core::TitleBarStyle::HorizontalGradient;
            look.theme.title_color_source = plinth_core::TitleColorSource::Custom;
            look.theme.title_text_source = plinth_core::TitleTextSource::Custom;
            look.theme.backdrop = Backdrop::Acrylic;
            look.theme.show_shadow = true;
            look.theme.preset = Preset::Custom;
            look
        };
        let env = Env {
            system_dark: true,
            ..Env::default()
        };
        for row in LOOK_SETTINGS {
            assert!(row.field(&look(), &env).enabled, "{}", row.label);
        }
        setting::check_rows_show_back_what_they_apply(LOOK_SETTINGS, look, &env);
    }

    #[test]
    fn custom_colors_start_from_the_colors_on_screen() {
        for system_dark in [false, true] {
            let env = Env {
                system_dark,
                ..Env::default()
            };
            let mut look = SpaceLook::default();
            let on_screen = look.theme.palette(system_dark);
            CUSTOM_COLORS.apply(&mut look, &FieldValue::Toggle(true), &env);
            assert_eq!(look.theme.tint, on_screen.tint.with_alpha(255));
            assert_eq!(look.theme.text, on_screen.title_text);
        }
    }

    #[test]
    fn a_custom_border_starts_from_the_border_on_screen() {
        for system_dark in [false, true] {
            let env = Env {
                system_dark,
                ..Env::default()
            };
            let mut look = SpaceLook::default();
            let on_screen = look.theme.palette(system_dark).border.with_alpha(255);
            let custom = index_of(&BORDER_SOURCES, BorderSource::Custom);
            BORDER_SOURCE.apply(&mut look, &FieldValue::Choice(custom), &env);
            assert_eq!(look.theme.border_source, BorderSource::Custom);
            assert_eq!(look.theme.border_color, on_screen);

            look.theme.border_color = Color::rgb(9, 8, 7);
            BORDER_SOURCE.apply(&mut look, &FieldValue::Choice(custom), &env);
            assert_eq!(
                look.theme.border_color,
                Color::rgb(9, 8, 7),
                "choosing it again keeps the chosen color"
            );
        }
    }

    #[test]
    fn a_custom_scroll_bar_starts_from_the_bar_on_screen() {
        let env = Env {
            system_dark: true,
            ..Env::default()
        };
        let mut look = SpaceLook::default();
        let on_screen = look.theme.palette(true).scroll_bar.with_alpha(255);
        let custom = index_of(&SCROLL_BAR_SOURCES, ScrollBarColor::Custom);
        SCROLL_BAR_SOURCE.apply(&mut look, &FieldValue::Choice(custom), &env);
        assert_eq!(look.theme.scroll_bar_source, ScrollBarColor::Custom);
        assert_eq!(look.theme.scroll_bar_color, on_screen);
        assert_eq!(
            look.theme.palette(true).scroll_bar,
            Theme::default().palette(true).scroll_bar,
            "the bar looks the same until a color is picked"
        );
    }

    #[test]
    fn the_shadow_rows_are_the_shadow_fields() {
        let ids = SHADOW_SETTINGS.map(|row| row.id);
        assert_eq!(
            ids,
            [field::SHADOW, field::SHADOW_SIZE, field::SHADOW_OPACITY]
        );
    }

    #[test]
    fn turning_custom_colors_on_again_keeps_the_chosen_ones() {
        let env = Env::default();
        let mut look = SpaceLook::default();
        look.theme.custom_colors = true;
        look.theme.tint = Color::rgb(9, 8, 7);
        CUSTOM_COLORS.apply(&mut look, &FieldValue::Toggle(true), &env);
        assert_eq!(look.theme.tint, Color::rgb(9, 8, 7));
    }

    #[test]
    fn the_colors_grey_until_custom_colors_are_on_and_the_box_until_the_accent_is_off() {
        let env = Env::default();
        let mut look = SpaceLook::default();
        look.theme.custom_colors = false;
        look.theme.use_accent = true;
        for row in [&TINT, &TEXT, &MARQUEE_COLOR] {
            assert!(!row.field(&look, &env).enabled, "{}", row.label);
        }
        look.theme.custom_colors = true;
        look.theme.use_accent = false;
        for row in [&TINT, &TEXT, &MARQUEE_COLOR] {
            assert!(row.field(&look, &env).enabled, "{}", row.label);
        }
    }

    #[test]
    fn default_look_matches_builtin_windows_11_entry() {
        let builtins = ThemeFile::builtins();
        assert_eq!(builtins[0].header.name, "Windows 11");
        assert!(is_current_look(&builtins[0], &SpaceLook::default()));
        let win98 = builtins
            .iter()
            .find(|t| t.header.name == "Windows 95–98")
            .unwrap();
        assert!(!is_current_look(win98, &SpaceLook::default()));
    }
}
