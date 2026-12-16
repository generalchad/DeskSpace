//! Settings rows for OS-era chrome, title bar, frame, scroll bar style, and
//! control styling primitives (`Theme`).

use plinth_core::layout::TITLE_HEIGHT_RANGE;
use plinth_core::space::DEFAULT_TITLE_HEIGHT;
use plinth_core::theme::{ITEM_HIGHLIGHT_RADIUS_RANGE, SURFACE_SHEEN_RANGE};
use plinth_core::{ScrollBarStyle, SpaceLook, TitleBarStyle, TitleColorSource, TitleTextSource};

use super::FieldEffect;
use super::ids::field;
use super::setting::{Control, Setting};
use super::tables::{
    CONTROL_STYLES, CORNER_ROUNDINGS, FRAME_STYLES, SCROLL_BAR_STYLES, TITLE_ALIGNMENTS,
    TITLE_BAR_STYLES, TITLE_COLOR_SOURCES, TITLE_TEXT_EFFECTS, TITLE_TEXT_SOURCES,
};
use super::{index_of, labels};

pub(super) const TITLE_BAR_STYLE: Setting<SpaceLook> = Setting {
    id: field::TITLE_BAR_STYLE,
    label: "Title bar style",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&TITLE_BAR_STYLES),
        get: |look, _| index_of(&TITLE_BAR_STYLES, look.theme.title_bar_style),
        set: |look, index, _| look.theme.title_bar_style = TITLE_BAR_STYLES[index].0,
    },
};

pub(super) const TITLE_COLOR_SOURCE: Setting<SpaceLook> = Setting {
    id: field::TITLE_COLOR_SOURCE,
    label: "Title bar color",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&TITLE_COLOR_SOURCES),
        get: |look, _| index_of(&TITLE_COLOR_SOURCES, look.theme.title_color_source),
        set: |look, index, _| {
            let next = TITLE_COLOR_SOURCES[index].0;
            if next == TitleColorSource::Custom
                && look.theme.title_color_source != TitleColorSource::Custom
            {
                look.theme.title_fill_color = look.theme.palette(false).title_fill.with_alpha(255);
            }
            look.theme.title_color_source = next;
        },
    },
};

pub(super) const TITLE_FILL_COLOR: Setting<SpaceLook> = Setting {
    id: field::TITLE_FILL_COLOR,
    label: "Custom title fill color",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.title_color_source == TitleColorSource::Custom,
    control: Control::Color {
        get: |look, env| {
            look.theme
                .palette(env.system_dark)
                .title_fill
                .with_alpha(255)
        },
        set: |look, color, _| look.theme.title_fill_color = color.with_alpha(255),
    },
};

pub(super) const TITLE_FILL_END: Setting<SpaceLook> = Setting {
    id: field::TITLE_FILL_END,
    label: "Gradient end color",
    effect: FieldEffect::Appearance,
    enabled: |look, _| {
        look.theme.title_color_source == TitleColorSource::Custom
            && matches!(
                look.theme.title_bar_style,
                TitleBarStyle::HorizontalGradient
                    | TitleBarStyle::VerticalGradient
                    | TitleBarStyle::AeroGlass
            )
    },
    control: Control::Color {
        get: |look, env| {
            look.theme
                .palette(env.system_dark)
                .title_fill_end
                .with_alpha(255)
        },
        set: |look, color, _| look.theme.title_fill_end = color.with_alpha(255),
    },
};

pub(super) const TITLE_TEXT_SOURCE: Setting<SpaceLook> = Setting {
    id: field::TITLE_TEXT_SOURCE,
    label: "Title text color source",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&TITLE_TEXT_SOURCES),
        get: |look, _| index_of(&TITLE_TEXT_SOURCES, look.theme.title_text_source),
        set: |look, index, env| {
            let next = TITLE_TEXT_SOURCES[index].0;
            if next == TitleTextSource::Custom
                && look.theme.title_text_source != TitleTextSource::Custom
            {
                look.theme.title_text_color = look
                    .theme
                    .palette(env.system_dark)
                    .title_text
                    .with_alpha(255);
            }
            look.theme.title_text_source = next;
        },
    },
};

pub(super) const TITLE_TEXT_COLOR: Setting<SpaceLook> = Setting {
    id: field::TITLE_TEXT_COLOR,
    label: "Custom title text color",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.title_text_source == TitleTextSource::Custom,
    control: Control::Color {
        get: |look, env| {
            look.theme
                .palette(env.system_dark)
                .title_text
                .with_alpha(255)
        },
        set: |look, color, _| look.theme.title_text_color = color.with_alpha(255),
    },
};

pub(super) const TITLE_ALIGNMENT: Setting<SpaceLook> = Setting {
    id: field::TITLE_ALIGNMENT,
    label: "Title alignment",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&TITLE_ALIGNMENTS),
        get: |look, _| index_of(&TITLE_ALIGNMENTS, look.theme.title_alignment),
        set: |look, index, _| look.theme.title_alignment = TITLE_ALIGNMENTS[index].0,
    },
};

pub(super) const TITLE_TEXT_EFFECT: Setting<SpaceLook> = Setting {
    id: field::TITLE_TEXT_EFFECT,
    label: "Title text effect",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&TITLE_TEXT_EFFECTS),
        get: |look, _| index_of(&TITLE_TEXT_EFFECTS, look.theme.title_text_effect),
        set: |look, index, _| look.theme.title_text_effect = TITLE_TEXT_EFFECTS[index].0,
    },
};

pub(super) const TITLE_DIVIDER: Setting<SpaceLook> = Setting {
    id: field::TITLE_DIVIDER,
    label: "Show title bar divider line",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |look, _| look.theme.title_divider,
        set: |look, on, _| look.theme.title_divider = on,
    },
};

pub(super) const TITLE_HEIGHT: Setting<SpaceLook> = Setting {
    id: field::TITLE_HEIGHT,
    label: "Title bar height",
    effect: FieldEffect::Layout,
    enabled: |_, _| true,
    control: Control::Range {
        range: TITLE_HEIGHT_RANGE,
        get: |look, _| look.title_height,
        set: |look, value, _| look.title_height = value,
        suffix: "px",
        editable: true,
        marks: &[(DEFAULT_TITLE_HEIGHT, "Default")],
    },
};

pub(super) const FRAME_STYLE: Setting<SpaceLook> = Setting {
    id: field::FRAME_STYLE,
    label: "Frame style",
    effect: FieldEffect::Look,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&FRAME_STYLES),
        get: |look, _| index_of(&FRAME_STYLES, look.theme.frame_style),
        set: |look, index, _| look.theme.frame_style = FRAME_STYLES[index].0,
    },
};

pub(super) const CORNER_ROUNDING: Setting<SpaceLook> = Setting {
    id: field::CORNER_ROUNDING,
    label: "Corner rounding",
    effect: FieldEffect::Look,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&CORNER_ROUNDINGS),
        get: |look, _| index_of(&CORNER_ROUNDINGS, look.theme.corner_rounding),
        set: |look, index, _| look.theme.corner_rounding = CORNER_ROUNDINGS[index].0,
    },
};

pub(super) const SURFACE_SHEEN: Setting<SpaceLook> = Setting {
    id: field::SURFACE_SHEEN,
    label: "Surface glass sheen",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Range {
        range: (SURFACE_SHEEN_RANGE.0 as i32, SURFACE_SHEEN_RANGE.1 as i32),
        get: |look, _| look.theme.surface_sheen.into(),
        set: |look, value, _| look.theme.surface_sheen = value as u8,
        suffix: "%",
        editable: true,
        marks: &[],
    },
};

pub(super) const CONTROL_STYLE: Setting<SpaceLook> = Setting {
    id: field::CONTROL_STYLE,
    label: "Control style",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&CONTROL_STYLES),
        get: |look, _| index_of(&CONTROL_STYLES, look.theme.control_style),
        set: |look, index, _| look.theme.control_style = CONTROL_STYLES[index].0,
    },
};

pub(super) const ITEM_HIGHLIGHT_RADIUS: Setting<SpaceLook> = Setting {
    id: field::ITEM_HIGHLIGHT_RADIUS,
    label: "Selection highlight rounding",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Range {
        range: (
            ITEM_HIGHLIGHT_RADIUS_RANGE.0 as i32,
            ITEM_HIGHLIGHT_RADIUS_RANGE.1 as i32,
        ),
        get: |look, _| look.theme.effective_item_highlight_radius().into(),
        set: |look, value, _| look.theme.item_highlight_radius = Some(value as u8),
        suffix: "px",
        editable: true,
        marks: &[(0, "Square")],
    },
};

pub(super) const SCROLL_BAR_STYLE: Setting<SpaceLook> = Setting {
    id: field::SCROLL_BAR_STYLE,
    label: "Scroll bar style",
    effect: FieldEffect::Layout,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&SCROLL_BAR_STYLES),
        get: |look, _| index_of(&SCROLL_BAR_STYLES, look.theme.scroll_bar_style),
        set: |look, index, _| look.theme.scroll_bar_style = SCROLL_BAR_STYLES[index].0,
    },
};

pub(super) const SCROLL_BAR_ARROWS: Setting<SpaceLook> = Setting {
    id: field::SCROLL_BAR_ARROWS,
    label: "Show scroll bar arrow buttons",
    effect: FieldEffect::Layout,
    enabled: |look, _| look.theme.scroll_bar_style != ScrollBarStyle::Floating,
    control: Control::Toggle {
        get: |look, _| look.theme.scroll_bar_arrows,
        set: |look, on, _| look.theme.scroll_bar_arrows = on,
    },
};

pub(super) const SCROLL_BAR_TRACK_COLOR: Setting<SpaceLook> = Setting {
    id: field::SCROLL_BAR_TRACK_COLOR,
    label: "Scroll bar track color",
    effect: FieldEffect::Appearance,
    enabled: |look, _| look.theme.scroll_bar_style != ScrollBarStyle::Floating,
    control: Control::Color {
        get: |look, env| {
            look.theme
                .palette(env.system_dark)
                .scroll_bar_track
                .with_alpha(255)
        },
        set: |look, color, _| look.theme.scroll_bar_track_color = Some(color.with_alpha(255)),
    },
};
