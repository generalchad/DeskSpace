//! Data descriptions of native UI: popup menus and the settings window. The
//! app builds these; `win32` turns them into controls. Nothing here touches
//! the OS.

use plinth_core::Glyph;
use plinth_core::theme::Color;

/// The mouse pointer shown over a space window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CursorShape {
    #[default]
    Arrow,
    /// Left or right edge.
    SizeWestEast,
    /// Top or bottom edge.
    SizeNorthSouth,
    /// Top-left or bottom-right corner.
    SizeNorthWestSouthEast,
    /// Top-right or bottom-left corner.
    SizeNorthEastSouthWest,
    /// A clickable control, such as a space's icon while its title is renamed.
    Hand,
    /// An editable text box, such as the inline title rename box.
    IBeam,
}

/// One icon set the icon picker offers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickerSet<'a> {
    /// The set's prefix, as an `IconRef` names it.
    pub prefix: &'a str,
    /// The set's label.
    pub label: &'a str,
    /// The set's glyphs, or `None` while it does not load.
    pub set: Option<&'a plinth_core::icon_set::IconSet>,
    /// The set's curated search words.
    pub words: &'a [(&'a str, &'a str)],
    /// Why the set has no glyphs, or a note to show under the search box.
    pub note: Option<&'a str>,
}

/// What the icon picker is asked to show.
#[derive(Debug, Clone, PartialEq)]
pub struct IconPickerRequest<'a> {
    pub title: &'a str,
    pub sets: Vec<PickerSet<'a>>,
    /// The icon to open on, selected and scrolled to when its set is offered.
    pub current: Option<&'a plinth_core::IconRef>,
}

/// What the icon picker returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconChoice {
    /// Match the title automatically.
    Automatic,
    /// Show no icon.
    None,
    /// Show this icon.
    Icon(plinth_core::IconRef),
}

/// What a custom shortcut opens (the "Custom shortcut" dialog, F-53).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutTarget {
    /// A file, folder, or program; written as a `.lnk`.
    Path(std::path::PathBuf),
    /// A web address or other URL (`https:`, `mailto:`, `steam:`, ...);
    /// written as a `.url` Internet shortcut.
    Url(String),
}

/// A shortcut described by hand: the target, its command-line arguments
/// (ignored for a URL), and the name it is listed under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomShortcut {
    pub target: ShortcutTarget,
    pub arguments: String,
    pub name: String,
}

impl ShortcutTarget {
    /// Reads what the user typed as a target: a URL when it starts with a
    /// scheme (two or more letters, so `C:` stays a drive) or with `www.`,
    /// otherwise a path, still unresolved. Surrounding quotes and spaces are
    /// dropped. `None` for empty text.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_matches('"').trim();
        if text.is_empty() {
            return None;
        }
        if has_url_scheme(text) {
            return Some(Self::Url(text.to_string()));
        }
        if text.len() > 4 && text[..4].eq_ignore_ascii_case("www.") {
            return Some(Self::Url(format!("https://{text}")));
        }
        Some(Self::Path(std::path::PathBuf::from(text)))
    }

    /// The name a shortcut to this target gets unless the user types one:
    /// a path's file stem (a folder's or drive's own name), or a URL's host.
    pub fn suggested_name(&self) -> String {
        match self {
            Self::Path(path) => path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string_lossy().trim_end_matches('\\').to_string()),
            Self::Url(url) => {
                let rest = match url.split_once("://") {
                    Some((_, rest)) => rest,
                    None => url.split_once(':').map_or(url.as_str(), |(_, rest)| rest),
                };
                let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
                let host = host.trim_start_matches("www.");
                if host.is_empty() {
                    url.clone()
                } else {
                    host.to_string()
                }
            }
        }
    }

    /// The shortcut file's extension: `url` for a URL, else `lnk`.
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Path(_) => "lnk",
            Self::Url(_) => "url",
        }
    }
}

/// Whether `text` starts with a URL scheme (RFC 3986 section 3.1: a letter,
/// then letters, digits, `+`, `-`, or `.`, then `:`). One letter is a drive.
fn has_url_scheme(text: &str) -> bool {
    let Some((scheme, _)) = text.split_once(':') else {
        return false;
    };
    scheme.len() >= 2
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    Item {
        id: u32,
        label: String,
        checked: bool,
        enabled: bool,
    },
    Separator,
    /// A nested menu. Its own entries carry the ids.
    Submenu {
        label: String,
        entries: Vec<MenuEntry>,
        enabled: bool,
    },
}

impl MenuEntry {
    pub fn item(id: u32, label: impl Into<String>) -> Self {
        Self::Item {
            id,
            label: label.into(),
            checked: false,
            enabled: true,
        }
    }

    pub fn submenu(label: impl Into<String>, entries: Vec<MenuEntry>) -> Self {
        Self::Submenu {
            label: label.into(),
            entries,
            enabled: true,
        }
    }

    pub fn checked(self, value: bool) -> Self {
        match self {
            Self::Item {
                id, label, enabled, ..
            } => Self::Item {
                id,
                label,
                checked: value,
                enabled,
            },
            other => other,
        }
    }

    pub fn enabled(self, value: bool) -> Self {
        match self {
            Self::Item {
                id, label, checked, ..
            } => Self::Item {
                id,
                label,
                checked,
                enabled: value,
            },
            Self::Submenu { label, entries, .. } => Self::Submenu {
                label,
                entries,
                enabled: value,
            },
            Self::Separator => Self::Separator,
        }
    }
}

/// The settings window's navigation: a scopes pane and a categories pane. The
/// platform renders the groups and reports which entry was picked; the app owns
/// what each entry means.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsNav {
    /// Search destinations in preference order, as (scope index, page index).
    /// A shared page has one destination even when many spaces can show it.
    pub search_pages: Vec<(usize, usize)>,
    /// What the settings apply to, in a pane left of the categories (for
    /// example "All spaces", then each space indented under it). Empty leaves the
    /// pane out. Fixed when the window is built: a form that starts without
    /// scopes never gains the pane.
    pub scopes: Vec<SettingsScope>,
    /// The selected scope, an index into `scopes`.
    pub selected_scope: usize,
    /// The categories pane.
    pub groups: Vec<SettingsNavGroup>,
    /// The selected entry, indexing the flattened [`SettingsNav::entries`]
    /// order. Group titles are not selectable.
    pub selected: usize,
    /// A title and an optional button shown above the page.
    pub header: Option<SettingsHeader>,
}

/// One row of the scopes pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsScope {
    pub label: String,
    /// A symbol drawn before the label, from the icon font. `None` draws
    /// nothing and leaves the label where it is.
    pub glyph: Option<char>,
    /// The space's own icon, drawn in `glyph`'s place when it has one.
    pub icon: Option<ScopeIcon>,
    /// Indents the row under the one above it.
    pub indent: bool,
    /// Draws a marker dot, for a space with a look of its own.
    pub marked: bool,
}

/// What a scope row's custom icon slot shows in the scopes pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScopeIcon {
    /// A space's vector glyph, rasterized in the row's text color.
    Glyph(Glyph),
    /// A pre-rendered picture, such as an unavailable lens's stock icon.
    Image(crate::render::Icon),
}

/// The line above the page: the scope's title, which the window follows with
/// the page's, and an optional action button (reported as
/// `SettingsEvent::HeaderButton`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsHeader {
    pub title: String,
    /// Absent hides it, so the same header space can hold a button for one
    /// scope and not another (the page shape is unaffected); see
    /// `SettingsNav::header_button`.
    pub button: Option<SettingsButton>,
    /// What a tooltip says about the button.
    pub button_tip: String,
    /// The slot left of the title; `None` has no slot (All spaces), and the
    /// title stays at the left edge.
    pub icon: Option<HeaderIcon>,
    /// A double-click on the title edits it in place, reported as
    /// `SettingsEvent::HeaderRenamed`.
    pub renamable: bool,
}

/// What the header's icon slot shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderIcon {
    /// The space's icon.
    Glyph(Glyph),
    /// A pre-rendered picture, such as an unavailable lens's stock icon.
    Image(crate::render::Icon),
    /// A space without an icon: an outlined "+", which a double-click opens
    /// the picker from, as it does on an icon.
    Placeholder,
}

/// An action button in the header. The platform reports a press; the app owns
/// what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsButton {
    pub label: String,
}

/// A titled group of rail entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsNavGroup {
    /// Empty leaves out the group's title row.
    pub title: String,
    pub entries: Vec<SettingsNavEntry>,
}

/// One selectable row of the rail. Several entries may point at the same page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsNavEntry {
    pub label: String,
    /// Index into [`SettingsForm::pages`].
    pub page: usize,
    pub banner: SettingsBanner,
}

/// The line between the header and the page: what the page applies to, and
/// an optional button that changes it (`SettingsEvent::BannerButton`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsBanner {
    pub text: String,
    pub button: Option<SettingsButton>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsForm {
    pub title: String,
    pub pages: Vec<SettingsPage>,
    pub apply_enabled: bool,
    /// The navigation rail: the scopes and categories panes.
    pub nav: SettingsNav,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsPage {
    pub title: String,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// Stable id reported back in `SettingsEvent`s. Unique across all pages.
    pub id: u32,
    pub label: String,
    pub kind: FieldKind,
    pub enabled: bool,
}

/// The kind of control a `Field` is. A new kind is a variant plus its builder
/// (`settings_window/build.rs`), its `plan_field` diff (`update.rs`), and its
/// command handling (`commands.rs`); prefer composing the existing kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldKind {
    /// Bold section title; `label` is the text.
    Heading,
    /// Read-only paragraph; `label` is the text.
    Note,
    Choice {
        options: Vec<String>,
        selected: usize,
    },
    Toggle {
        on: bool,
    },
    Slider {
        min: i32,
        max: i32,
        value: i32,
        suffix: String,
        /// When true the value on the right is an editable number box instead
        /// of a static label, so a value can be typed directly.
        editable: bool,
        /// Labeled tick marks under the slider.
        marks: Vec<SliderMark>,
    },
    Color {
        color: Color,
    },
    Text {
        value: String,
        read_only: bool,
    },
    Button {
        caption: String,
    },
    /// A styled picture of one space whose items can be deleted (an X on
    /// each) and added to (a trailing + tile). Clicks are reported as
    /// `SettingsEvent::PreviewRemove` and `SettingsEvent::PreviewAdd`.
    SpacePreview(SpacePreview),
}

/// What a `FieldKind::SpacePreview` shows: the space's title bar and colors,
/// approximated as opaque fills, and its items in grid order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacePreview {
    pub title: String,
    /// The space's body, opaque.
    pub fill: Color,
    /// The title bar, opaque.
    pub title_fill: Color,
    /// Title and label text.
    pub text: Color,
    /// Why the space's folder is unavailable, if it is. Only a lens builds a
    /// Folder page note from it; other scopes and normal spaces leave it `None`.
    pub unavailable: Option<plinth_core::UnavailableReason>,
    pub items: Vec<PreviewItem>,
}

/// One item in a `SpacePreview`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewItem {
    pub label: String,
    pub icon: Option<crate::render::Icon>,
}

impl Default for SpacePreview {
    fn default() -> Self {
        Self {
            title: String::new(),
            fill: Color::rgb(0x20, 0x20, 0x20),
            title_fill: Color::rgb(0x18, 0x18, 0x18),
            text: Color::rgb(0xFF, 0xFF, 0xFF),
            unavailable: None,
            items: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliderMark {
    pub value: i32,
    pub label: String,
}

impl SliderMark {
    pub fn new(value: i32, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldValue {
    Choice(usize),
    Toggle(bool),
    Slider(i32),
    Color(Color),
    Text(String),
}

impl Field {
    fn new(id: u32, label: impl Into<String>, kind: FieldKind) -> Self {
        Self {
            id,
            label: label.into(),
            kind,
            enabled: true,
        }
    }

    pub fn heading(id: u32, text: impl Into<String>) -> Self {
        Self::new(id, text, FieldKind::Heading)
    }

    pub fn note(id: u32, text: impl Into<String>) -> Self {
        Self::new(id, text, FieldKind::Note)
    }

    pub fn choice(id: u32, label: impl Into<String>, options: &[&str], selected: usize) -> Self {
        Self::new(
            id,
            label,
            FieldKind::Choice {
                options: options.iter().map(ToString::to_string).collect(),
                selected,
            },
        )
    }

    pub fn toggle(id: u32, label: impl Into<String>, on: bool) -> Self {
        Self::new(id, label, FieldKind::Toggle { on })
    }

    pub fn slider(id: u32, label: impl Into<String>, range: (i32, i32), value: i32) -> Self {
        Self::new(
            id,
            label,
            FieldKind::Slider {
                min: range.0,
                max: range.1,
                value,
                suffix: "%".to_string(),
                editable: false,
                marks: Vec::new(),
            },
        )
    }

    /// Sets the unit shown after a slider's value (`%` by default).
    pub fn suffix(mut self, text: impl Into<String>) -> Self {
        if let FieldKind::Slider { suffix, .. } = &mut self.kind {
            *suffix = text.into();
        }
        self
    }

    /// Makes a slider's value an editable number box, so it can be typed.
    pub fn editable(mut self) -> Self {
        if let FieldKind::Slider { editable, .. } = &mut self.kind {
            *editable = true;
        }
        self
    }

    /// Adds labeled tick marks to a slider.
    pub fn marks(mut self, new_marks: Vec<SliderMark>) -> Self {
        if let FieldKind::Slider { marks, .. } = &mut self.kind {
            *marks = new_marks;
        }
        self
    }

    pub fn color(id: u32, label: impl Into<String>, color: Color) -> Self {
        Self::new(id, label, FieldKind::Color { color })
    }

    pub fn text(id: u32, label: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(
            id,
            label,
            FieldKind::Text {
                value: value.into(),
                read_only: false,
            },
        )
    }

    pub fn read_only_text(id: u32, label: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(
            id,
            label,
            FieldKind::Text {
                value: value.into(),
                read_only: true,
            },
        )
    }

    pub fn button(id: u32, label: impl Into<String>, caption: impl Into<String>) -> Self {
        Self::new(
            id,
            label,
            FieldKind::Button {
                caption: caption.into(),
            },
        )
    }

    pub fn space_preview(id: u32, preview: SpacePreview) -> Self {
        Self::new(id, "", FieldKind::SpacePreview(preview))
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl SettingsNav {
    /// Every selectable entry, flattened across groups in list order.
    pub fn entries(&self) -> impl Iterator<Item = &SettingsNavEntry> {
        self.groups.iter().flat_map(|group| group.entries.iter())
    }

    /// The selected entry.
    pub fn selected_entry(&self) -> Option<&SettingsNavEntry> {
        self.entries().nth(self.selected)
    }

    /// The header's title as shown: the scope's and the page's.
    pub fn heading(&self) -> String {
        let scope = self.header.as_ref().map(|header| header.title.as_str());
        let page = self.selected_entry().map(|entry| entry.label.as_str());
        [scope, page]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" \u{203A} ")
    }

    /// The header's button on the selected page. It gives way to a banner's,
    /// so a destructive one is never beside the button that is wanted there.
    pub fn header_button(&self) -> Option<&SettingsButton> {
        let banner = self.selected_entry().map(|entry| &entry.banner);
        if banner.is_some_and(|banner| banner.button.is_some()) {
            return None;
        }
        self.header.as_ref()?.button.as_ref()
    }

    /// The page that the `entry`-th flattened entry points at.
    pub fn page_of(&self, entry: usize) -> Option<usize> {
        self.entries().nth(entry).map(|entry| entry.page)
    }
}

impl SettingsForm {
    pub fn field(&self, id: u32) -> Option<&Field> {
        self.pages
            .iter()
            .flat_map(|page| page.fields.iter())
            .find(|field| field.id == id)
    }

    /// Whether `other` has the same pages and fields in the same order, so the
    /// existing controls can be updated in place instead of rebuilt. The
    /// navigation rail is not part of the shape: its entries change as spaces
    /// are added or reset while the window is open.
    pub fn same_shape(&self, other: &Self) -> bool {
        self.pages.len() == other.pages.len()
            && self.pages.iter().zip(&other.pages).all(|(a, b)| {
                a.fields.len() == b.fields.len()
                    && a.fields.iter().zip(&b.fields).all(|(x, y)| {
                        x.id == y.id
                            && std::mem::discriminant(&x.kind) == std::mem::discriminant(&y.kind)
                    })
            })
    }
}

/// How severe a log line is, most severe first (ROADMAP D14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl LogLevel {
    pub const ALL: [Self; 5] = [
        Self::Error,
        Self::Warn,
        Self::Info,
        Self::Debug,
        Self::Trace,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Warn => "Warn",
            Self::Info => "Info",
            Self::Debug => "Debug",
            Self::Trace => "Trace",
        }
    }
}

/// One line of the debug window's log console.
#[derive(Debug, Clone, PartialEq)]
pub struct LogLine {
    /// Counts from 1 and never repeats, so a reader can ask for what is new.
    pub seq: u64,
    /// Milliseconds since the process started.
    pub millis: u64,
    pub level: LogLevel,
    pub target: String,
    pub message: String,
}

/// The debug window's contents (ROADMAP D14): sections of controls the app
/// describes and the platform builds. Its shape is fixed for a session; only
/// the values change.
#[derive(Debug, Clone, PartialEq)]
pub struct DebugPanel {
    pub sections: Vec<DebugSection>,
    /// The level the console records at, shown in its Level box.
    pub console_level: LogLevel,
}

/// One entry of the debug window's section list and the controls it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct DebugSection {
    pub title: String,
    pub controls: Vec<DebugControl>,
}

/// One row of a debug section. `id` comes back in `DebugEvent`.
#[derive(Debug, Clone, PartialEq)]
pub struct DebugControl {
    pub id: u32,
    pub label: String,
    pub kind: DebugControlKind,
    /// The titled box the control sits in, if any. Neighbouring controls
    /// with the same title share one box.
    pub group: Option<String>,
}

/// What a debug control is, with its current value.
#[derive(Debug, Clone, PartialEq)]
pub enum DebugControlKind {
    /// A push button captioned with the control's label.
    Button {
        enabled: bool,
    },
    Toggle {
        on: bool,
    },
    Choice {
        options: Vec<String>,
        selected: usize,
        /// Greyed when false: the choice does not apply now, but keeps its
        /// row so the section keeps its shape.
        enabled: bool,
    },
    /// Read-only text, one or more lines.
    Readout {
        text: String,
    },
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
}

impl DebugPanel {
    /// Whether `other` has the same sections and controls (ids, labels, and
    /// kinds) in the same order, so the window can update values in place
    /// instead of rebuilding.
    pub fn same_shape(&self, other: &Self) -> bool {
        self.sections.len() == other.sections.len()
            && self.sections.iter().zip(&other.sections).all(|(a, b)| {
                a.title == b.title
                    && a.controls.len() == b.controls.len()
                    && a.controls.iter().zip(&b.controls).all(|(x, y)| {
                        x.id == y.id
                            && x.label == y.label
                            && x.group == y.group
                            && std::mem::discriminant(&x.kind) == std::mem::discriminant(&y.kind)
                    })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(fields: Vec<Field>) -> SettingsForm {
        SettingsForm {
            title: "Settings".into(),
            pages: vec![SettingsPage {
                title: "Page".into(),
                fields,
            }],
            apply_enabled: false,
            nav: SettingsNav {
                groups: vec![SettingsNavGroup {
                    title: "Settings".into(),
                    entries: vec![nav_entry("Page", 0)],
                }],
                ..Default::default()
            },
        }
    }

    fn nav_entry(label: &str, page: usize) -> SettingsNavEntry {
        SettingsNavEntry {
            label: label.into(),
            page,
            banner: SettingsBanner::default(),
        }
    }

    #[test]
    fn same_shape_ignores_values_but_not_kinds() {
        let a = form(vec![Field::toggle(1, "A", true)]);
        let b = form(vec![Field::toggle(1, "A", false).enabled(false)]);
        let c = form(vec![Field::text(1, "A", "x")]);
        assert!(a.same_shape(&b));
        assert!(!a.same_shape(&c));
    }

    #[test]
    fn nav_flattens_entries_across_groups() {
        let nav = SettingsNav {
            groups: vec![
                SettingsNavGroup {
                    title: "Settings".into(),
                    entries: vec![nav_entry("Appearance", 0)],
                },
                SettingsNavGroup {
                    title: "Spaces".into(),
                    entries: vec![nav_entry("Work", 7), nav_entry("Games", 7)],
                },
            ],
            selected: 2,
            ..Default::default()
        };
        let labels: Vec<&str> = nav.entries().map(|entry| entry.label.as_str()).collect();
        assert_eq!(labels, ["Appearance", "Work", "Games"]);
        // Several entries may share a page.
        assert_eq!(nav.page_of(1), Some(7));
        assert_eq!(nav.page_of(2), Some(7));
        assert_eq!(nav.page_of(3), None);
    }

    #[test]
    fn nav_is_not_part_of_the_form_shape() {
        let mut a = form(vec![Field::toggle(1, "A", true)]);
        let mut b = form(vec![Field::toggle(1, "A", true)]);
        a.nav = SettingsNav {
            groups: vec![SettingsNavGroup {
                title: "Spaces".into(),
                entries: vec![nav_entry("Work", 0)],
            }],
            selected: 0,
            ..Default::default()
        };
        b.nav = SettingsNav::default();
        assert!(a.same_shape(&b));
    }

    #[test]
    fn submenus_hold_their_own_entries_and_toggle_state() {
        let submenu = MenuEntry::submenu(
            "Appearance",
            vec![MenuEntry::item(1, "Opaque").checked(true)],
        );
        match &submenu {
            MenuEntry::Submenu {
                label,
                entries,
                enabled,
            } => {
                assert_eq!(label, "Appearance");
                assert_eq!(entries.len(), 1);
                assert!(*enabled);
            }
            other => panic!("expected a submenu, got {other:?}"),
        }
        // `checked` is a no-op on a submenu; `enabled` applies to it.
        assert!(matches!(
            submenu.clone().checked(false),
            MenuEntry::Submenu {
                entries,
                ..
            } if matches!(entries[0], MenuEntry::Item { checked: true, .. })
        ));
        assert!(matches!(
            submenu.enabled(false),
            MenuEntry::Submenu { enabled: false, .. }
        ));
    }

    #[test]
    fn typed_targets_are_urls_or_paths() {
        use std::path::PathBuf;
        assert_eq!(ShortcutTarget::parse("   "), None);
        assert_eq!(
            ShortcutTarget::parse("https://example.com/a"),
            Some(ShortcutTarget::Url("https://example.com/a".into()))
        );
        assert_eq!(
            ShortcutTarget::parse("www.example.com"),
            Some(ShortcutTarget::Url("https://www.example.com".into()))
        );
        assert_eq!(
            ShortcutTarget::parse("mailto:me@example.com"),
            Some(ShortcutTarget::Url("mailto:me@example.com".into()))
        );
        // A drive letter is not a scheme, and quotes are dropped.
        assert_eq!(
            ShortcutTarget::parse("\"C:\\Tools\\app.exe\""),
            Some(ShortcutTarget::Path(PathBuf::from(r"C:\Tools\app.exe")))
        );
        assert_eq!(
            ShortcutTarget::parse("notepad"),
            Some(ShortcutTarget::Path(PathBuf::from("notepad")))
        );
    }

    #[test]
    fn suggested_names_come_from_the_stem_or_the_host() {
        use std::path::PathBuf;
        let name = |target: ShortcutTarget| target.suggested_name();
        assert_eq!(
            name(ShortcutTarget::Path(PathBuf::from(r"C:\Tools\app.exe"))),
            "app"
        );
        assert_eq!(name(ShortcutTarget::Path(PathBuf::from(r"D:\"))), "D:");
        assert_eq!(
            name(ShortcutTarget::Url("https://www.example.com/x?y".into())),
            "example.com"
        );
        assert_eq!(
            name(ShortcutTarget::Url("mailto:me@example.com".into())),
            "me@example.com"
        );
        assert_eq!(ShortcutTarget::Url("a:".into()).extension(), "url");
        assert_eq!(ShortcutTarget::Path(PathBuf::new()).extension(), "lnk");
    }

    #[test]
    fn field_lookup_spans_pages() {
        let mut settings = form(vec![Field::toggle(1, "A", true)]);
        settings.pages.push(SettingsPage {
            title: "Second".into(),
            fields: vec![Field::note(2, "hello")],
        });
        assert_eq!(settings.field(2).map(|f| f.label.as_str()), Some("hello"));
        assert!(settings.field(3).is_none());
    }

    #[test]
    fn log_level_labels_are_unique() {
        let labels: std::collections::HashSet<_> =
            LogLevel::ALL.iter().map(|level| level.label()).collect();
        assert_eq!(labels.len(), LogLevel::ALL.len());
    }

    fn panel(title: &str, id: u32, label: &str, kind: DebugControlKind) -> DebugPanel {
        DebugPanel {
            sections: vec![DebugSection {
                title: title.into(),
                controls: vec![DebugControl {
                    id,
                    label: label.into(),
                    kind,
                    group: None,
                }],
            }],
            console_level: LogLevel::Debug,
        }
    }

    #[test]
    fn debug_same_shape_ignores_values_only() {
        let toggle = |on| DebugControlKind::Toggle { on };
        let a = panel("Windows", 1, "Show spaces", toggle(true));
        assert!(a.same_shape(&panel("Windows", 1, "Show spaces", toggle(false))));
        assert!(!a.same_shape(&panel("Windows", 2, "Show spaces", toggle(true))));
        assert!(!a.same_shape(&panel("Windows", 1, "Hide spaces", toggle(true))));
        assert!(!a.same_shape(&panel("Spaces", 1, "Show spaces", toggle(true))));
        let button = DebugControlKind::Button { enabled: true };
        assert!(!a.same_shape(&panel("Windows", 1, "Show spaces", button)));
        let mut grouped = a.clone();
        grouped.sections[0].controls[0].group = Some("Startup".into());
        assert!(!a.same_shape(&grouped), "a group is part of the shape");
    }
}
