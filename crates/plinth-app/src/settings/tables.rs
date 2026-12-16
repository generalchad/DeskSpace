//! The settings tables: option lists, the item-display presets, the
//! navigation options, the global hotkey bindings, and the animation cards.

use super::ids::field;
use super::*;

pub(super) const MODES: [(ThemeMode, &str); 3] = [
    (ThemeMode::System, "Use Windows setting"),
    (ThemeMode::Dark, "Dark"),
    (ThemeMode::Light, "Light"),
];
pub(super) const BACKDROPS: [(Backdrop, &str); 5] = [
    (Backdrop::Acrylic, "Acrylic (frosted)"),
    (Backdrop::Blur, "Blur"),
    (Backdrop::Wallpaper, "Mica"),
    (Backdrop::Clear, "Clear glass (no blur)"),
    (Backdrop::Solid, "Solid"),
];
pub(super) const FOLD_OPEN_MODES: [(FoldOpenMode, &str); 3] = [
    (FoldOpenMode::Manual, "Double-click or button"),
    (FoldOpenMode::Hover, "Hover"),
    (FoldOpenMode::Click, "Single click"),
];
pub(super) const FOLD_ANCHORS: [(FoldAnchor, &str); 3] = [
    (FoldAnchor::Left, "Left"),
    (FoldAnchor::Center, "Center"),
    (FoldAnchor::Right, "Right"),
];
pub(super) const FOLD_BUTTON_VISIBILITIES: [(FoldButtonVisibility, &str); 3] = [
    (FoldButtonVisibility::OnHover, "On hover"),
    (FoldButtonVisibility::Always, "Always"),
    (FoldButtonVisibility::Hidden, "Hidden"),
];
pub(super) const LABEL_LINES_OPTIONS: [(u8, &str); 2] = [(1, "One line"), (2, "Two lines")];
pub(super) const LABEL_SHADOW_OPTIONS: [(LabelShadow, &str); 3] = [
    (LabelShadow::Auto, "Automatic (when nearly transparent)"),
    (LabelShadow::On, "Always"),
    (LabelShadow::Off, "Never"),
];

/// Whether an icon set may be downloaded, in dropdown order.
pub(super) const ICON_DOWNLOAD_OPTIONS: [(IconDownloads, &str); 3] = [
    (IconDownloads::Ask, "Ask first"),
    (IconDownloads::Allowed, "Allowed"),
    (IconDownloads::Declined, "Never"),
];

/// The icon a new space starts with, in dropdown order.
pub(super) const NEW_SPACE_ICON_OPTIONS: [(NewSpaceIcon, &str); 2] = [
    (NewSpaceIcon::Automatic, "Automatic"),
    (NewSpaceIcon::None, "No icon"),
];

/// How a lens's title follows its folder, in dropdown order (D17).
pub(super) const LENS_TITLES: [(LensTitle, &str); 4] = [
    (LensTitle::FolderName, "Folder name"),
    (LensTitle::ProfilePath, "Path from your user folder"),
    (LensTitle::FullPath, "Full path"),
    (LensTitle::Custom, "Custom"),
];

/// A lens's "Show at most" choices, in dropdown order; `0` lists every entry.
pub(super) const LENS_LIMITS: [u32; 6] = [0, 10, 20, 50, 100, 500];
/// A lens's "Modified" choices in days, in dropdown order; `0` is any age.
pub(super) const LENS_WINDOWS: [u32; 5] = [0, 1, 7, 30, 365];

/// A dropdown's values: `presets`, with `current` put in order when it is
/// not one of them, so a hand-edited value shows as itself.
pub(super) fn values_with(presets: &[u32], current: u32) -> Vec<u32> {
    let mut values = presets.to_vec();
    if let Err(at) = values.binary_search(&current) {
        values.insert(at, current);
    }
    values
}

/// The "Show at most" label for `limit`.
pub(super) fn limit_label(limit: u32) -> String {
    match limit {
        0 => "All items".into(),
        1 => "1 item".into(),
        n => format!("{n} items"),
    }
}

/// The "Modified" label for a window of `days`.
pub(super) fn window_label(days: u32) -> String {
    match days {
        0 => "Any time".into(),
        1 => "In the last day".into(),
        n => format!("In the last {n} days"),
    }
}

/// Where the border's color comes from, in dropdown order.
pub(super) const BORDER_SOURCES: [(BorderSource, &str); 3] = [
    (
        BorderSource::Mode,
        "Automatic (white in dark mode, black in light)",
    ),
    (BorderSource::Accent, "Windows accent color"),
    (BorderSource::Custom, "Custom"),
];

/// The scroll bar's styles, thicknesses, ends, and color sources, in dropdown order.
pub(super) const SCROLL_BAR_STYLES: [(plinth_core::ScrollBarStyle, &str); 5] = [
    (plinth_core::ScrollBarStyle::Floating, "Floating pill"),
    (plinth_core::ScrollBarStyle::FlatTracked, "Flat tracked"),
    (plinth_core::ScrollBarStyle::Aero, "Aero glass"),
    (plinth_core::ScrollBarStyle::Luna, "Luna (Windows XP)"),
    (plinth_core::ScrollBarStyle::Classic3D, "Classic 3D"),
];
pub(super) const SCROLL_BAR_WIDTHS: [(ScrollBarWidth, &str); 4] = [
    (ScrollBarWidth::Thin, "Thin"),
    (ScrollBarWidth::Medium, "Medium"),
    (ScrollBarWidth::Wide, "Wide"),
    (ScrollBarWidth::Classic, "Classic"),
];
pub(super) const SCROLL_BAR_SHAPES: [(ScrollBarShape, &str); 2] = [
    (ScrollBarShape::Rounded, "Rounded"),
    (ScrollBarShape::Square, "Square"),
];
pub(super) const SCROLL_BAR_SOURCES: [(ScrollBarColor, &str); 3] = [
    (ScrollBarColor::Text, "Text color"),
    (ScrollBarColor::Accent, "Windows accent color"),
    (ScrollBarColor::Custom, "Custom"),
];

pub(super) const TITLE_BAR_STYLES: [(plinth_core::TitleBarStyle, &str); 5] = [
    (plinth_core::TitleBarStyle::Shaded, "Shaded overlay"),
    (plinth_core::TitleBarStyle::Solid, "Solid"),
    (
        plinth_core::TitleBarStyle::HorizontalGradient,
        "Horizontal gradient",
    ),
    (
        plinth_core::TitleBarStyle::VerticalGradient,
        "Vertical gradient",
    ),
    (plinth_core::TitleBarStyle::AeroGlass, "Aero glass"),
];
pub(super) const TITLE_COLOR_SOURCES: [(plinth_core::TitleColorSource, &str); 3] = [
    (plinth_core::TitleColorSource::Auto, "Automatic"),
    (
        plinth_core::TitleColorSource::Accent,
        "Windows accent color",
    ),
    (plinth_core::TitleColorSource::Custom, "Custom"),
];
pub(super) const TITLE_TEXT_SOURCES: [(plinth_core::TitleTextSource, &str); 3] = [
    (plinth_core::TitleTextSource::Body, "Body text color"),
    (
        plinth_core::TitleTextSource::AutoContrast,
        "Automatic contrast",
    ),
    (plinth_core::TitleTextSource::Custom, "Custom"),
];
pub(super) const TITLE_ALIGNMENTS: [(plinth_core::TitleAlignment, &str); 2] = [
    (plinth_core::TitleAlignment::Left, "Left"),
    (plinth_core::TitleAlignment::Center, "Center"),
];
pub(super) const TITLE_TEXT_EFFECTS: [(plinth_core::TitleTextEffect, &str); 3] = [
    (plinth_core::TitleTextEffect::None, "None"),
    (plinth_core::TitleTextEffect::DropShadow, "Drop shadow"),
    (plinth_core::TitleTextEffect::GlassGlow, "Glass glow"),
];
pub(super) const FRAME_STYLES: [(plinth_core::FrameStyle, &str); 4] = [
    (plinth_core::FrameStyle::Flat, "Flat line"),
    (plinth_core::FrameStyle::Bevel3D, "Classic 3D bevel"),
    (plinth_core::FrameStyle::GlassBevel, "Aero glass bevel"),
    (plinth_core::FrameStyle::Luna, "Luna blue frame"),
];
pub(super) const CORNER_ROUNDINGS: [(plinth_core::CornerRounding, &str); 2] = [
    (plinth_core::CornerRounding::All, "All corners"),
    (plinth_core::CornerRounding::TopOnly, "Top corners only"),
];
pub(super) const CONTROL_STYLES: [(plinth_core::ControlStyle, &str); 5] = [
    (plinth_core::ControlStyle::Fluent, "Fluent (Windows 11)"),
    (plinth_core::ControlStyle::Flat, "Flat (Windows 8 / 10)"),
    (plinth_core::ControlStyle::Aero, "Aero (Windows Vista)"),
    (plinth_core::ControlStyle::Luna, "Luna (Windows XP)"),
    (
        plinth_core::ControlStyle::Classic,
        "Classic (Windows 95–98)",
    ),
];

/// The item-display presets the Icons & labels page offers, in dropdown order.
/// "Match Explorer's display" mirrors Explorer's icon size, spacing, check
/// boxes, and extensions; "Custom" uses the fields below.
pub(super) const PRESETS: [(Preset, &str); 2] = [
    (Preset::MatchExplorer, "Match Explorer's display"),
    (Preset::Custom, "Custom"),
];

/// Edges along a space body where per-space tabs can sit, in dropdown order.
pub(super) const TAB_ORIENTATIONS: [(TabOrientation, &str); 4] = [
    (TabOrientation::Top, "Top"),
    (TabOrientation::Bottom, "Bottom"),
    (TabOrientation::Left, "Left"),
    (TabOrientation::Right, "Right"),
];

/// How per-space tabs split items into pages, in dropdown order.
pub(super) const TAB_PAGINATE_OPTIONS: [(Paginate, &str); 2] = [
    (Paginate::Fit, "Fit to space"),
    (Paginate::ByGroup, "By group"),
];

/// Explorer's views in menu order, with each one's Ctrl+Shift digit.
pub const VIEW_MODES: [(ViewMode, &str, Option<u8>); 9] = [
    (ViewMode::Icons, "Custom icon size", None),
    (ViewMode::ExtraLargeIcons, "Extra large icons", Some(1)),
    (ViewMode::LargeIcons, "Large icons", Some(2)),
    (ViewMode::MediumIcons, "Medium icons", Some(3)),
    (ViewMode::SmallIcons, "Small icons", Some(4)),
    (ViewMode::List, "List", Some(5)),
    (ViewMode::Details, "Details", Some(6)),
    (ViewMode::Tiles, "Tiles", Some(7)),
    (ViewMode::Content, "Content", Some(8)),
];

/// The view Explorer's Ctrl+Shift digit chooses, or `None` for a digit
/// no view carries yet.
pub fn view_for_digit(digit: u8) -> Option<ViewMode> {
    VIEW_MODES
        .iter()
        .find(|(.., shortcut)| *shortcut == Some(digit))
        .map(|(mode, ..)| *mode)
}

/// A space's file name extension choices: Explorer's own option under
/// `Automatic`, or its own answer.
pub const EXTENSIONS_OPTIONS: [(Extensions, &str); 3] = [
    (Extensions::Automatic, "Automatic"),
    (Extensions::Show, "Show"),
    (Extensions::Hide, "Hide"),
];

/// A space's thumbnail choices: Explorer's own option under `Automatic`, or
/// its own answer (D51).
pub const THUMBNAILS_OPTIONS: [(Thumbnails, &str); 3] = [
    (Thumbnails::Automatic, "Automatic"),
    (Thumbnails::Show, "Show"),
    (Thumbnails::Hide, "Hide"),
];

/// Explorer's Sort by keys, in its order and words. `Status` is last so
/// callers outside a OneDrive lens can slice it off with `sort_keys(false)`.
pub const SORT_KEYS: [(SortKey, &str); 6] = [
    (SortKey::Name, "Name"),
    (SortKey::Modified, "Date modified"),
    (SortKey::Kind, "Type"),
    (SortKey::Size, "Size"),
    (SortKey::Created, "Date created"),
    (SortKey::Status, "Status"),
];

/// The Sort by / Group by keys offered to a user: all six inside a OneDrive
/// lens, or the five general keys everywhere else.
pub fn sort_keys(include_status: bool) -> &'static [(SortKey, &'static str)] {
    if include_status {
        &SORT_KEYS
    } else {
        &SORT_KEYS[..SORT_KEYS.len() - 1]
    }
}

/// The Group by menu's and pages' first choice.
pub const GROUP_NONE: &str = "(None)";

/// The Group by choices the pages offer: (None), then the keys.
pub(super) fn group_labels(include_status: bool) -> Vec<&'static str> {
    std::iter::once(GROUP_NONE)
        .chain(sort_keys(include_status).iter().map(|(_, label)| *label))
        .collect()
}

/// The page choice showing `group`.
pub(super) fn group_choice(group: Option<GroupBy>, include_status: bool) -> usize {
    group
        .and_then(|group| {
            sort_keys(include_status)
                .iter()
                .position(|(key, _)| *key == group.key)
        })
        .map_or(0, |index| index + 1)
}

/// The grouping a page's choice `index` makes from `current`, which gives it
/// its direction. `None` for a choice past the list.
pub(super) fn group_from_choice(
    index: usize,
    current: Option<GroupBy>,
    include_status: bool,
) -> Option<Option<GroupBy>> {
    if index == 0 {
        return Some(None);
    }
    let (key, _) = sort_keys(include_status).get(index - 1)?;
    Some(Some(GroupBy {
        key: *key,
        descending: current.is_some_and(|group| group.descending),
    }))
}

/// `current` with the direction a page's choice `index` names; no grouping stays
/// none.
pub(super) fn group_with_order(current: Option<GroupBy>, index: usize) -> Option<GroupBy> {
    current.map(|group| GroupBy {
        descending: index == 1,
        ..group
    })
}

/// Explorer's Details columns: which column it is, its header label,
/// the sort key a click on the header uses, its default width at 96 DPI, and
/// how its values align. A space's `SpaceView.columns` says which it shows and
/// in what order. Name takes the width left over, down to `NAME_MIN_WIDTH`.
/// Widths are provisional until the Details view's on-screen check measures Explorer's own.
pub struct DetailsColumn {
    pub id: Column,
    pub label: &'static str,
    pub key: SortKey,
    pub width: i32,
    pub align: ColumnAlign,
    pub onedrive_only: bool,
}

pub const DETAILS_COLUMNS: [DetailsColumn; 6] = [
    DetailsColumn {
        id: Column::Name,
        label: "Name",
        key: SortKey::Name,
        width: 0,
        align: ColumnAlign::Left,
        onedrive_only: false,
    },
    DetailsColumn {
        id: Column::Status,
        label: "Status",
        key: SortKey::Status,
        width: 72,
        align: ColumnAlign::Left,
        onedrive_only: true,
    },
    DetailsColumn {
        id: Column::Modified,
        label: "Date modified",
        key: SortKey::Modified,
        width: 130,
        align: ColumnAlign::Left,
        onedrive_only: false,
    },
    DetailsColumn {
        id: Column::Kind,
        label: "Type",
        key: SortKey::Kind,
        width: 100,
        align: ColumnAlign::Left,
        onedrive_only: false,
    },
    DetailsColumn {
        id: Column::Size,
        label: "Size",
        key: SortKey::Size,
        width: 80,
        align: ColumnAlign::Right,
        onedrive_only: false,
    },
    DetailsColumn {
        id: Column::Created,
        label: "Date created",
        key: SortKey::Created,
        width: 130,
        align: ColumnAlign::Left,
        onedrive_only: false,
    },
];

/// The Details columns `view` shows, in its order, each with its width at
/// 96 DPI. Name is always first; OneDrive-only columns appear only when
/// `include_status` is set.
pub fn shown_details_columns(
    view: &SpaceView,
    include_status: bool,
) -> impl Iterator<Item = (&'static DetailsColumn, i32)> + '_ {
    view.columns.iter().filter_map(move |spec| {
        let column = DETAILS_COLUMNS
            .iter()
            .find(|row| row.id == spec.id && (!row.onedrive_only || include_status))?;
        Some((column, spec.width.map_or(column.width, i32::from)))
    })
}

/// The narrowest Name column, so a small space keeps a readable name.
pub const NAME_MIN_WIDTH: i32 = 120;

/// Explorer's Sort by directions, in the View page's order.
pub const VIEW_ORDERS: [&str; 2] = ["Ascending", "Descending"];

/// A view button in Explorer's status bar: the view it switches to, its
/// glyph, and Explorer's tip. The tip gains its Ctrl+Shift digit from
/// `VIEW_MODES`.
pub struct StatusButton {
    pub mode: ViewMode,
    pub glyph: &'static [u16],
    pub tip: &'static str,
}

/// Explorer's two status-bar view buttons, Details and Large icons. The glyphs
/// are Segoe Fluent Icons / Segoe MDL2 Assets "BulletedList" and "ViewAll",
/// which both fonts have.
/// https://learn.microsoft.com/en-us/windows/apps/design/style/segoe-fluent-icons-font
pub const STATUS_BUTTONS: [StatusButton; 2] = [
    StatusButton {
        mode: ViewMode::Details,
        glyph: &[0xE8FD],
        tip: "Displays information about each item in the window.",
    },
    StatusButton {
        mode: ViewMode::LargeIcons,
        glyph: &[0xE8A9],
        tip: "Displays items by using large thumbnails.",
    },
];

/// The corner radius slider's marks.
pub(super) const CORNER_MARKS: &[(i32, &str)] = &[
    (corner::SQUARE as i32, "None"),
    (corner::WINDOWS as i32, "Windows 11"),
    (corner::ROUND as i32, "Round"),
    (corner::MAX as i32, "Max"),
];

pub(super) const HOTKEY_HINT: &str = "These work in any program. Combine Ctrl, Alt, Shift, or Win with a \
     letter, digit, or F1-F24, for example Ctrl+Alt+D. Empty leaves the action unbound.";

/// What a global hotkey does when pressed. The app matches on it, so a new
/// action cannot be added without a handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyAction {
    ToggleSpaces,
    NewSpace,
    OpenSettings,
    Peek,
    TogglePrivacy,
    QuickHide,
}

/// A global hotkey the Hotkeys page can bind: what it does, the field that
/// edits it, the note field below it, its label, and where its text is
/// stored. Its position in `HOTKEY_BINDINGS` is its registration index.
#[derive(Clone, Copy, Debug)]
pub struct HotkeyBinding {
    pub action: HotkeyAction,
    pub field: u32,
    pub note: u32,
    pub label: &'static str,
    stored: fn(&WindowSettings) -> &String,
    stored_mut: fn(&mut WindowSettings) -> &mut String,
}

impl HotkeyBinding {
    /// The binding's saved text, for example "Ctrl+Alt+D"; empty is unbound.
    pub fn text(self, window: &WindowSettings) -> &str {
        (self.stored)(window)
    }

    pub fn set_text(self, window: &mut WindowSettings, text: String) {
        *(self.stored_mut)(window) = text;
    }
}

/// The global hotkeys, in registration order. A new binding is one entry here,
/// its `WindowSettings` field, its two `field::` ids, and (for a new action)
/// a `HotkeyAction` variant; the app registers, applies, and dispatches every
/// binding from this table.
pub const HOTKEY_BINDINGS: [HotkeyBinding; 6] = [
    HotkeyBinding {
        action: HotkeyAction::ToggleSpaces,
        field: field::HOTKEY,
        note: field::HOTKEY_NOTE,
        label: "Show or hide spaces",
        stored: |window| &window.toggle_hotkey,
        stored_mut: |window| &mut window.toggle_hotkey,
    },
    HotkeyBinding {
        action: HotkeyAction::NewSpace,
        field: field::HOTKEY_NEW_SPACE,
        note: field::HOTKEY_NEW_SPACE_NOTE,
        label: "Create a new space",
        stored: |window| &window.new_space_hotkey,
        stored_mut: |window| &mut window.new_space_hotkey,
    },
    HotkeyBinding {
        action: HotkeyAction::OpenSettings,
        field: field::HOTKEY_SETTINGS,
        note: field::HOTKEY_SETTINGS_NOTE,
        label: "Open settings",
        stored: |window| &window.settings_hotkey,
        stored_mut: |window| &mut window.settings_hotkey,
    },
    HotkeyBinding {
        action: HotkeyAction::Peek,
        field: field::HOTKEY_PEEK,
        note: field::HOTKEY_PEEK_NOTE,
        label: "Peek spaces",
        stored: |window| &window.peek_hotkey,
        stored_mut: |window| &mut window.peek_hotkey,
    },
    HotkeyBinding {
        action: HotkeyAction::TogglePrivacy,
        field: field::HOTKEY_PRIVACY,
        note: field::HOTKEY_PRIVACY_NOTE,
        label: "Turn privacy mode on or off",
        stored: |window| &window.privacy_hotkey,
        stored_mut: |window| &mut window.privacy_hotkey,
    },
    HotkeyBinding {
        action: HotkeyAction::QuickHide,
        field: field::HOTKEY_QUICK_HIDE,
        note: field::HOTKEY_QUICK_HIDE_NOTE,
        label: "Quick-hide spaces and desktop icons",
        stored: |window| &window.quick_hide_hotkey,
        stored_mut: |window| &mut window.quick_hide_hotkey,
    },
];

pub(super) fn is_hotkey_field(id: u32) -> bool {
    HOTKEY_BINDINGS.iter().any(|binding| binding.field == id)
}

/// The labels of `plinth_core::animation::EFFECTS`, in its order.
pub(super) const EFFECT_LABELS: [(AnimationEffect, &str); 13] = [
    (AnimationEffect::None, "None"),
    (AnimationEffect::Roll, "Roll"),
    (AnimationEffect::Fade, "Fade"),
    (AnimationEffect::Pixelate, "Pixelate"),
    (AnimationEffect::Gradient, "Gradient"),
    (AnimationEffect::Dissolve, "Dissolve"),
    (AnimationEffect::Fly, "Fly"),
    (AnimationEffect::Crt, "CRT"),
    (AnimationEffect::Burn, "Burn"),
    (AnimationEffect::Bounce, "Bounce"),
    (AnimationEffect::Scroll, "Scroll"),
    (AnimationEffect::MagicLamp, "Magic lamp"),
    (AnimationEffect::BlackHole, "Black hole"),
];
pub const EDGES: [(Edge, &str); 5] = [
    (Edge::Auto, "Automatic"),
    (Edge::Top, "Top"),
    (Edge::Bottom, "Bottom"),
    (Edge::Left, "Left"),
    (Edge::Right, "Right"),
];
pub const STARTUP_ORDERS: [(StartupOrder, &str); 2] = [
    (StartupOrder::OneAfterAnother, "One after another"),
    (StartupOrder::AllAtOnce, "All at once"),
];

/// One animation kind's settings card (ROADMAP D12): its title, the name a
/// "Same as" choice uses for it, and its field ids. The card shows the
/// options its kind offers (`KindSpec`), greying those the chosen effect does
/// not use. A new kind is a row here, its `KINDS` row, and its ids.
#[derive(Clone, Copy, Debug)]
pub struct AnimationCard {
    pub kind: Kind,
    pub title: &'static str,
    pub heading: &'static str,
    /// How a "Same as" choice names this kind ("Same as startup").
    pub name: &'static str,
    pub heading_id: u32,
    pub effect: u32,
    pub duration: u32,
    pub detail: u32,
    pub direction: u32,
}

/// The Animations page's cards, in `KINDS` order.
pub(super) const ANIMATION_CARDS: [AnimationCard; 3] = [
    AnimationCard {
        kind: Kind::Startup,
        title: "Startup",
        heading: "When spaces come and go",
        name: "startup",
        heading_id: field::ANIM_STARTUP_HEADING,
        effect: field::ANIM_STARTUP_EFFECT,
        duration: field::ANIM_STARTUP_DURATION,
        detail: field::ANIM_STARTUP_DETAIL,
        direction: field::ANIM_STARTUP_DIRECTION,
    },
    AnimationCard {
        kind: Kind::Delete,
        title: "Delete",
        heading: "When a space is deleted",
        name: "delete",
        heading_id: field::ANIM_DELETE_HEADING,
        effect: field::ANIM_DELETE_EFFECT,
        duration: field::ANIM_DELETE_DURATION,
        detail: field::ANIM_DELETE_DETAIL,
        direction: field::ANIM_DELETE_DIRECTION,
    },
    AnimationCard {
        kind: Kind::Fold,
        title: "Fold",
        heading: "When a space folds and unfolds",
        name: "fold",
        heading_id: field::ANIM_FOLD_HEADING,
        effect: field::ANIM_FOLD_EFFECT,
        duration: field::ANIM_FOLD_DURATION,
        detail: field::ANIM_FOLD_DETAIL,
        direction: field::ANIM_FOLD_DIRECTION,
    },
];

impl AnimationCard {
    pub fn of(kind: Kind) -> &'static AnimationCard {
        ANIMATION_CARDS
            .iter()
            .find(|page| page.kind == kind)
            .expect("every kind has an animation card")
    }

    /// The choices the Effect dropdown lists, in order: "Same as" first when
    /// the kind can follow another, then its effects.
    pub fn choices(self) -> Vec<EffectChoice> {
        let spec = self.kind.spec();
        spec.follows
            .map(EffectChoice::SameAs)
            .into_iter()
            .chain(spec.offers.effects().map(EffectChoice::Effect))
            .collect()
    }

    pub fn choice_label(choice: EffectChoice) -> String {
        match choice {
            EffectChoice::Effect(effect) => EFFECT_LABELS[index_of(&EFFECT_LABELS, effect)]
                .1
                .to_string(),
            EffectChoice::SameAs(kind) => format!("Same as {}", AnimationCard::of(kind).name),
            EffectChoice::Unknown => String::new(),
        }
    }
}

/// The page Windows' "Animation effects" switch is on: Accessibility >
/// Visual effects on Windows 11 (build 22000 and later, and when the build is
/// unknown), Ease of Access > Display on Windows 10.
/// https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings-app
pub fn windows_animation_settings_uri(build: Option<u32>) -> &'static str {
    const WINDOWS_11: u32 = 22000;
    match build {
        Some(build) if build < WINDOWS_11 => "ms-settings:easeofaccess-display",
        _ => "ms-settings:easeofaccess-visualeffects",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_number_outside_the_presets_shows_as_itself_in_order() {
        assert_eq!(values_with(&LENS_LIMITS, 20), LENS_LIMITS);
        assert_eq!(values_with(&LENS_LIMITS, 37), [0, 10, 20, 37, 50, 100, 500]);
        assert_eq!(values_with(&LENS_WINDOWS, 9_000).last(), Some(&9_000));
        assert_eq!(limit_label(37), "37 items");
        assert_eq!(limit_label(0), "All items");
        assert_eq!(window_label(1), "In the last day");
        assert_eq!(window_label(14), "In the last 14 days");
    }

    #[test]
    fn the_smart_lens_presets_are_sorted_and_start_with_off() {
        for presets in [&LENS_LIMITS[..], &LENS_WINDOWS[..]] {
            assert_eq!(presets[0], 0);
            assert!(presets.windows(2).all(|pair| pair[0] < pair[1]));
        }
    }

    #[test]
    fn a_page_choice_round_trips_through_every_key() {
        for include_status in [false, true] {
            let keys = sort_keys(include_status);
            assert_eq!(group_labels(include_status).len(), keys.len() + 1);
            assert_eq!(group_choice(None, include_status), 0);
            assert_eq!(group_from_choice(0, None, include_status), Some(None));
            for index in 1..=keys.len() {
                let group = group_from_choice(index, None, include_status).unwrap();
                assert_eq!(group_choice(group, include_status), index);
            }
            assert_eq!(
                group_from_choice(keys.len() + 1, None, include_status),
                None
            );
        }
        assert!(
            !sort_keys(false)
                .iter()
                .any(|(key, _)| *key == SortKey::Status)
        );
        assert!(
            sort_keys(true)
                .iter()
                .any(|(key, _)| *key == SortKey::Status)
        );
    }

    #[test]
    fn a_key_keeps_the_direction_and_a_direction_needs_a_key() {
        let down = group_with_order(group_from_choice(1, None, false).unwrap(), 1);
        assert!(down.unwrap().descending);
        assert!(
            group_from_choice(2, down, false)
                .unwrap()
                .unwrap()
                .descending
        );
        assert_eq!(group_with_order(None, 1), None);
        assert_eq!(group_from_choice(0, down, false), Some(None));
    }

    #[test]
    fn shown_details_columns_filters_onedrive_only_columns() {
        let view = SpaceView::default().with_column_after_name(Column::Status);
        let general: Vec<_> = shown_details_columns(&view, false)
            .map(|(col, _)| col.id)
            .collect();
        let onedrive: Vec<_> = shown_details_columns(&view, true)
            .map(|(col, _)| col.id)
            .collect();
        assert!(!general.contains(&Column::Status));
        assert_eq!(onedrive[..2], [Column::Name, Column::Status]);
    }

    fn setup() -> (Config, Session) {
        let config = Config::new();
        let session = Session::new(&config);
        (config, session)
    }

    #[test]
    fn every_hotkey_binding_has_an_editable_field() {
        let (config, session) = setup();
        let form = build_form(
            &config,
            &session,
            true,
            true,
            Path::new("x"),
            plinth_platform::SpacePreview::default(),
        );
        assert_eq!(session.hotkey_texts.len(), HOTKEY_BINDINGS.len());
        for binding in HOTKEY_BINDINGS {
            let field = form.field(binding.field).expect("its text field");
            assert!(field.enabled);
            assert!(form.field(binding.note).is_some(), "its hint note");
        }
    }

    #[test]
    fn each_binding_stores_its_own_setting() {
        let mut window = WindowSettings::default();
        for (slot, binding) in HOTKEY_BINDINGS.iter().enumerate() {
            binding.set_text(&mut window, format!("Ctrl+F{}", slot + 1));
        }
        assert_eq!(window.toggle_hotkey, "Ctrl+F1");
        assert_eq!(window.new_space_hotkey, "Ctrl+F2");
        assert_eq!(window.settings_hotkey, "Ctrl+F3");
        assert_eq!(window.peek_hotkey, "Ctrl+F4");
        assert_eq!(window.privacy_hotkey, "Ctrl+F5");
        assert_eq!(window.quick_hide_hotkey, "Ctrl+F6");
        for (slot, binding) in HOTKEY_BINDINGS.iter().enumerate() {
            assert_eq!(binding.text(&window), format!("Ctrl+F{}", slot + 1));
        }
    }

    #[test]
    fn each_view_shortcut_digit_names_one_view() {
        assert_eq!(view_for_digit(1), Some(ViewMode::ExtraLargeIcons));
        assert_eq!(view_for_digit(2), Some(ViewMode::LargeIcons));
        assert_eq!(view_for_digit(3), Some(ViewMode::MediumIcons));
        assert_eq!(view_for_digit(4), Some(ViewMode::SmallIcons));
        assert_eq!(view_for_digit(5), Some(ViewMode::List));
        assert_eq!(view_for_digit(0), None);

        let mut digits: Vec<u8> = VIEW_MODES.iter().filter_map(|(.., digit)| *digit).collect();
        let count = digits.len();
        digits.sort_unstable();
        digits.dedup();
        assert_eq!(digits.len(), count, "one view per shortcut digit");
    }

    #[test]
    fn every_effect_and_kind_has_its_row() {
        use plinth_core::animation::{EFFECTS, KINDS};
        let effects: Vec<AnimationEffect> = EFFECTS.iter().map(|spec| spec.effect).collect();
        let labelled: Vec<AnimationEffect> =
            EFFECT_LABELS.iter().map(|(effect, _)| *effect).collect();
        assert_eq!(labelled, effects, "EFFECT_LABELS follows EFFECTS");
        let kinds: Vec<Kind> = KINDS.iter().map(|spec| spec.kind).collect();
        let cards: Vec<Kind> = ANIMATION_CARDS.iter().map(|card| card.kind).collect();
        assert_eq!(cards, kinds, "ANIMATION_CARDS follows KINDS");
    }

    #[test]
    fn delete_offers_same_as_startup_first() {
        let choices = AnimationCard::of(Kind::Delete).choices();
        assert_eq!(choices[0], EffectChoice::SameAs(Kind::Startup));
        assert_eq!(AnimationCard::choice_label(choices[0]), "Same as startup");
        assert_eq!(
            AnimationCard::of(Kind::Fold).choices(),
            [
                EffectChoice::Effect(AnimationEffect::None),
                EffectChoice::Effect(AnimationEffect::Roll),
                EffectChoice::Effect(AnimationEffect::Scroll),
                EffectChoice::Effect(AnimationEffect::MagicLamp),
            ]
        );
    }

    #[test]
    fn the_animation_switch_is_on_its_own_page_per_version() {
        assert_eq!(
            windows_animation_settings_uri(Some(19045)),
            "ms-settings:easeofaccess-display"
        );
        assert_eq!(
            windows_animation_settings_uri(Some(26300)),
            "ms-settings:easeofaccess-visualeffects"
        );
        assert_eq!(
            windows_animation_settings_uri(None),
            "ms-settings:easeofaccess-visualeffects"
        );
    }

    #[test]
    fn each_action_has_one_binding() {
        for action in [
            HotkeyAction::ToggleSpaces,
            HotkeyAction::NewSpace,
            HotkeyAction::OpenSettings,
            HotkeyAction::Peek,
            HotkeyAction::TogglePrivacy,
            HotkeyAction::QuickHide,
        ] {
            let count = HOTKEY_BINDINGS
                .iter()
                .filter(|binding| binding.action == action)
                .count();
            assert_eq!(count, 1, "{action:?}");
        }
    }
}
