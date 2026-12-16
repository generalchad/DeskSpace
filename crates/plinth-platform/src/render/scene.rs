use plinth_core::geometry::Rect;
use plinth_core::theme::{
    Backdrop, Color, ControlStyle, CornerRounding, EditColors, FrameStyle, ScrollBarShape,
    ScrollBarStyle, TitleAlignment, TitleBarStyle, TitleTextEffect,
};
use plinth_core::typography::Typography;
use plinth_core::view::ViewMode;
use plinth_core::{CloudStatus, TabOrientation};

use crate::edit::TextEdit;

use super::{Icon, ItemMetrics};

/// Window-level appearance of a space. DWM applies what it can (material,
/// native 4 and 8 px corners); the painter draws the rest, the border
/// included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpaceStyle {
    pub backdrop: Backdrop,
    pub corner_radius: i32,
    pub dark: bool,
    pub border: bool,
    /// The border's thickness in pixels at 96 DPI; the window scales it to
    /// its own DPI.
    pub border_width: i32,
    /// Whether the window has space chrome: a title bar and a border. The
    /// desktop layer sets it false, so it reuses the space window and painter
    /// with neither.
    pub chrome: bool,
    /// The shadow the space casts, `None` for none. The window draws it
    /// only where Windows draws none (ROADMAP D15).
    pub shadow: Option<ShadowStyle>,
    pub title_bar_style: TitleBarStyle,
    pub title_alignment: TitleAlignment,
    pub title_text_effect: TitleTextEffect,
    pub title_divider: bool,
    pub frame_style: FrameStyle,
    pub corner_rounding: CornerRounding,
    pub surface_sheen: u8,
    pub control_style: ControlStyle,
    pub item_highlight_radius: i32,
}

impl Default for SpaceStyle {
    fn default() -> Self {
        Self {
            backdrop: Backdrop::default(),
            corner_radius: 8,
            dark: true,
            border: true,
            border_width: 1,
            chrome: true,
            shadow: None,
            title_bar_style: TitleBarStyle::default(),
            title_alignment: TitleAlignment::default(),
            title_text_effect: TitleTextEffect::default(),
            title_divider: false,
            frame_style: FrameStyle::default(),
            corner_rounding: CornerRounding::default(),
            surface_sheen: 0,
            control_style: ControlStyle::default(),
            item_highlight_radius: 4,
        }
    }
}

/// A space's shadow, as its settings give it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShadowStyle {
    /// How far the blur reaches past the space, in pixels at 96 DPI; the
    /// window scales it to its own DPI.
    pub size: i32,
    /// The shadow's opacity at its darkest, in percent.
    pub opacity: u8,
}

impl SpaceStyle {
    /// Whether DWM can draw these corners and the border itself. It only has
    /// square, 4 px, and 8 px all-corner rounding, and its corners and border
    /// come with window chrome that would show on clear (invisible) spaces.
    /// Top-only corner rounding (e.g. XP Luna) is clipped by Direct2D instead.
    pub fn dwm_draws_frame(&self) -> bool {
        self.chrome
            && self.corner_rounding == CornerRounding::All
            && !matches!(self.backdrop, Backdrop::Clear | Backdrop::Wallpaper)
            && matches!(self.corner_radius, 0 | 4 | 8)
    }
}

/// What a title icon shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TitlePicture {
    /// A picture: a folder's shell icon or an icon set's glyph.
    Image(Icon),
    /// A code point of Segoe Fluent Icons, or of Segoe MDL2 Assets where
    /// that font is missing (both have it), drawn in the title's color.
    Symbol(u16),
}

impl TitlePicture {
    /// The picture's pixels, when it has any.
    pub fn image(&self) -> Option<&Icon> {
        match self {
            Self::Image(icon) => Some(icon),
            Self::Symbol(_) => None,
        }
    }
}

/// A space's title icon: the picture drawn left of the title, at `rect` in
/// window-local pixels. `picture` stays `None` while the picture is not
/// ready (for example while a set loads), so the title keeps its room and
/// does not jump when the picture arrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleIcon {
    pub rect: Rect,
    pub picture: Option<TitlePicture>,
    /// Whether the icon is a button: while the space's title is being renamed
    /// (D16, D26). A button with no image draws a placeholder, so a space
    /// without an icon still has something to click.
    pub button: bool,
    /// Whether the pointer is over the button, which shows a hover fill.
    pub hovered: bool,
}

/// An active inline title rename: its outer box in window-local pixels
/// (shared by hit-testing and painting) and its edit buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleEdit {
    pub rect: Rect,
    pub text: TextEdit,
}

/// What Privacy mode hides in a space (ROADMAP D34): the parts the user
/// chose, while the space is masked. The default hides nothing. A hidden
/// text arrives already replaced by placeholders of the same word lengths,
/// so the real names never reach the painter, which draws them as bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Masking {
    /// The items' icons are drawn blurred.
    pub icons: bool,
    /// The items' names, Details cells, tile and Content lines, and the
    /// group headers are hidden.
    pub names: bool,
    /// The title and the names of the title bar's tabs and of the tab strip
    /// are hidden.
    pub titles: bool,
}

/// What a drop on a window lands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DropInto {
    /// A normal space (or the desktop layer, which opens one), which holds
    /// shortcuts in its store (ROADMAP D3).
    #[default]
    Space,
    /// A real folder (a lens), which only holds the files moved or copied
    /// into it.
    Folder,
}

/// Everything drawn inside one space window. Coordinates are relative to the
/// window's client area.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceScene {
    /// Whether to draw space chrome: the title bar and the border. The desktop
    /// layer sets it false, so its items fill the whole window.
    pub chrome: bool,
    pub title: String,
    /// When the title is too long, cut it from the start (`… › Sub`) rather
    /// than the end, so a lens browsed into a subfolder keeps the folder it
    /// shows in view.
    pub title_keeps_end: bool,
    /// The small icon drawn left of the title text, if the space has one. A
    /// lens shows its folder's shell icon; another space shows the glyph its
    /// icon setting resolves to.
    pub title_icon: Option<TitleIcon>,
    /// The Back button's square at the left of the title bar, in the space's
    /// coordinates, while a lens shows a subfolder (D18); `None` otherwise.
    /// The icon and the text start after it.
    pub back_button: Option<Rect>,
    /// The title-bar fold chevron button (`^` / `v`), when visible (D35).
    pub fold_button: Option<FoldButton>,
    pub title_height: i32,
    pub style: SpaceStyle,
    pub tint: Color,
    pub title_fill: Color,
    pub title_fill_end: Color,
    pub title_text: Color,
    pub item_text: Color,
    pub hover_fill: Color,
    pub selected_fill: Color,
    pub selected_text: Color,
    /// Optional interior content well fill (used by classic 95–98 / XP frames).
    pub content_well: Option<Color>,
    /// Optional per-space typography (`None` uses the global font set).
    pub typography: Option<Typography>,
    /// The rubber-band selection box's color, opaque; the painter derives the
    /// translucent fill and the border alpha from it.
    pub marquee_color: Color,
    /// Whether the rubber-band selection box draws its border.
    pub show_marquee_border: bool,
    /// The fill of a checked item check box, the Windows accent.
    pub check_fill: Color,
    /// Drawn only where DWM does not draw the border (desktop-hosted spaces
    /// and radii DWM cannot draw); transparent for no border.
    pub border: Color,
    /// A shadow behind text so labels stay legible over a nearly
    /// transparent space, like desktop icon labels. `None` for no shadow.
    pub text_shadow: Option<Color>,
    /// Item label lines (1 or 2).
    pub label_lines: u8,
    /// Item label font size as a percent of the default (100).
    pub label_size: u8,
    pub locked: bool,
    pub folded: bool,
    /// Draws a highlight outline just inside the frame, following the corner
    /// radius, to point out the space selected in the settings window.
    pub highlight: bool,
    /// Whether the highlight fades in and out rather than switching: off
    /// while Windows' "Animation effects" is off.
    pub highlight_fades: bool,
    /// What Privacy mode hides while it masks the space (ROADMAP D34).
    pub masked: Masking,
    /// Keep this space's windows out of screenshots and screen shares
    /// (ROADMAP D34, F-98) while the user still sees them.
    pub exclude_capture: bool,
    /// What a drop on this window lands in, which decides the modifiers and
    /// menu entries the drop target offers.
    pub drop_into: DropInto,
    /// Text drawn centered in the item area in place of items, in the label
    /// color at about 60 % opacity; a lens whose folder is unavailable says
    /// so here. `None` draws nothing.
    pub placeholder: Option<String>,
    /// A short message drawn along the bottom of the item area, over the
    /// items, in the placeholder's faded label color and shadow; a lens that
    /// followed its moved folder says where it went. The app clears it after a
    /// few seconds.
    pub notice: Option<String>,
    /// The item with keyboard focus, drawn with a dotted focus rectangle. Only
    /// the current space's scene sets it.
    pub focused_item: Option<u64>,
    /// The Details header and its columns, set only in Details. The
    /// header stays put while the rows scroll beneath it.
    pub details: Option<DetailsView>,
    /// Explorer's status bar along the bottom edge, while the space shows one.
    pub status: Option<StatusBar>,
    /// Per-space tab strip chrome along an edge of the body, while tabs are enabled.
    pub tab_strip: Option<TabStripVisual>,
    /// The title bar's tabs, one per member, while the space is a tab of a
    /// group (D45). The active tab is this space: its icon and label are
    /// `title_icon` and `title`, placed in its tab, so a rename edits it there.
    pub title_tabs: Option<TitleTabs>,
    /// While another space's title is dragged over this one's title bar, the
    /// x (in the space's coordinates) where a release would put its tab: the
    /// bar is washed and a mark drawn there (D45).
    pub title_drop: Option<i32>,
    /// Inline search/filter bar in the title bar, while open (D33).
    pub filter_bar: Option<FilterBarVisual>,
    /// While set, the painter draws this text field in the title bar instead of
    /// `title`, with the selection highlight and a caret.
    pub editing: Option<TitleEdit>,
    /// While set, item `id`'s label is drawn as an editable buffer instead,
    /// with the selection highlight and a caret.
    pub editing_item: Option<(u64, TextEdit)>,
    /// Colors of the rename field drawn while `editing` or `editing_item` is
    /// set, matching Explorer's editable box.
    pub edit: EditColors,
    /// Whether the caret is currently visible, so it can blink while editing.
    pub caret_visible: bool,
    /// Scaled item sizes (icon, label gap, check box) the painter draws with;
    /// the app's hit tests use the same metrics.
    pub metrics: ItemMetrics,
    /// How each item cell places its icon and label. The painter's icon,
    /// label, and rename-box positions and the check-box hit test both read it.
    pub item_layout: ItemLayout,
    /// Items are clipped to the area below the title bar, so the app can
    /// place scrolled items partly outside it.
    pub items: Vec<ItemVisual>,
    /// The header rows of a grouped space's groups in the scroll window.
    pub group_headers: Vec<GroupHeaderVisual>,
    /// Draw a check box on every item, as Explorer does when its "item check
    /// boxes" view option is on. Display only.
    pub show_check_boxes: bool,
    /// Show the check boxes always (independent item check boxes) rather than
    /// only on hover and while checked (auto-check-select).
    pub check_boxes_persistent: bool,
    /// The rubber-band selection rectangle, in window-local coordinates, while
    /// the user drags over empty space. Drawn translucent above the items.
    pub marquee: Option<Rect>,
    /// The scroll position indicator, when the content overflows.
    pub scroll_thumb: Option<Rect>,
    /// The sideways indicator of a Details space whose columns pass its edge.
    pub scroll_thumb_x: Option<Rect>,
    /// How both indicators are filled.
    pub scroll_thumb_style: ScrollThumbStyle,
    /// Styled vertical scroll bar visual (track, thumb, and optional arrow buttons).
    pub scroll_bar_v: Option<ScrollBarVisual>,
    /// Styled horizontal scroll bar visual (Details columns or List overflow).
    pub scroll_bar_h: Option<ScrollBarVisual>,
}

/// Complete geometry and styling for one painted scroll bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollBarVisual {
    pub track: Rect,
    pub thumb: Rect,
    pub dec_button: Option<Rect>,
    pub inc_button: Option<Rect>,
    pub vertical: bool,
    pub style: ScrollBarStyle,
    pub shape: ScrollBarShape,
    pub track_color: Color,
    pub thumb_color: Color,
    pub border_color: Color,
    pub opacity: u8,
    pub hover_dec: bool,
    pub hover_inc: bool,
    pub hover_thumb: bool,
    pub pressed_dec: bool,
    pub pressed_inc: bool,
    pub pressed_thumb: bool,
}

/// How a space's scroll indicators are filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollThumbStyle {
    /// The fill, its opacity included.
    pub color: Color,
    /// Round ends; square ones otherwise.
    pub rounded: bool,
}

/// How an item cell places its icon and label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ItemLayout {
    /// The icon grid: the icon centered at the top, with its label below it.
    #[default]
    Grid,
    /// One row of a list: the icon at the left and one label line beside it.
    Inline,
    /// One Details row: the icon at the left, the name beside it, then the
    /// other column texts.
    Details,
    /// One tile: a 48 px icon at the left and three lines beside it.
    Tiles,
    /// One content row: the icon and name at the left, details at the right,
    /// with a separator between rows.
    Content,
}

/// The Details header and its columns. Rects are relative to the content
/// area's top-left corner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailsView {
    /// The header row's height; the rows scroll beneath it.
    pub header_height: i32,
    /// The gap between a column's text and its edges.
    pub cell_pad: i32,
    /// One per column, in display order. Name is first, takes the width left
    /// over, and always shows.
    pub columns: Vec<DetailsColumnVisual>,
    /// The column whose header shows Explorer's sort arrow, and whether it
    /// points up (ascending).
    pub sorted: Option<(usize, bool)>,
    /// Where a dragged header would land: the insertion mark's x, relative to
    /// the content area.
    pub drop_mark: Option<i32>,
    /// How far the columns are scrolled sideways, clamped to what they need
    /// (ROADMAP D24). A row's check box, icon, and name move with Name's
    /// column (`row_contents`); its highlight stays across the visible row.
    pub scroll_x: i32,
    /// The left and right edges between which the columns show, relative to
    /// the content area: the content inside its padding. The header and the
    /// rows are clipped to them, so a column scrolled sideways stops at the
    /// padding instead of running under the space's border.
    pub visible: (i32, i32),
}

impl DetailsView {
    /// Where a Details row at `row` lays out its check box, icon, and name:
    /// moved left with Name's column as the columns scroll sideways. The
    /// painter and the check-box hit test both place them from it. Any
    /// coordinate system, since it only moves the rect.
    pub fn row_contents(&self, row: Rect) -> Rect {
        row.offset(-self.scroll_x, 0)
    }
}

/// One group's header row: its name and count, a chevron, and a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupHeaderVisual {
    pub rect: Rect,
    pub label: String,
    pub folded: bool,
}

/// How a Details column draws its cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetailsColumnKind {
    /// Formatted text in `ItemVisual::cells`.
    #[default]
    Text,
    /// OneDrive cloud availability glyph from `ItemVisual::cloud_status`.
    CloudStatus,
}

/// One Details column's header rect, label, value alignment, and cell kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailsColumnVisual {
    /// The column's x range, relative to the content area, and the header row.
    pub rect: Rect,
    pub label: String,
    pub align: ColumnAlign,
    pub kind: DetailsColumnKind,
}

/// How a Details column's values sit in their cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColumnAlign {
    #[default]
    Left,
    Right,
}

/// Explorer's status bar: the item counts on the left and its view
/// buttons on the right.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusBar {
    /// The bar's height and its rect in window coordinates.
    pub height: i32,
    pub rect: Rect,
    /// The counts, in order: items, selection, then the selected size.
    pub segments: Vec<String>,
    pub buttons: Vec<StatusButtonVisual>,
}

/// One view button at the right of the status bar.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusButtonVisual {
    /// The button's rect in window coordinates.
    pub rect: Rect,
    /// The view the button switches to.
    pub mode: ViewMode,
    /// The Segoe Fluent Icons / Segoe MDL2 Assets glyph, from the app's table.
    pub glyph: &'static [u16],
    /// Whether the space is already in this view.
    pub checked: bool,
    pub hovered: bool,
}

/// The title-bar fold chevron button (D35).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoldButton {
    /// Button bounds in window-local coordinates.
    pub rect: Rect,
    /// `true` when visually folded (`v` unfold), `false` when open (`^` fold).
    pub folded: bool,
    pub hovered: bool,
}

/// Visual state for the inline search/filter bar inside a space's title bar (D33).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterBarVisual {
    /// Bar input box in window-local coordinates.
    pub rect: Rect,
    /// Clear (`×`) button box inside `rect`, in window-local coordinates.
    pub clear_rect: Rect,
    /// Whether the filter box spans the title slot instead of sitting beside it.
    pub replaces_title: bool,
    pub text: TextEdit,
    pub focused: bool,
    pub clear_hovered: bool,
}

/// One tab button in a space's tab strip, in window-local coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabVisual {
    pub rect: Rect,
    pub label: String,
    pub active: bool,
    pub hovered: bool,
}

/// A grouped space's title bar: a tab per member of its group (D45).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleTabs {
    /// The part of the title bar the tabs share, in the space's coordinates.
    /// Tabs that do not fit run past it and are cut off there.
    pub bar: Rect,
    pub tabs: Vec<TitleTab>,
}

impl TitleTabs {
    /// The tab this space shows, whose label is the scene's own title.
    pub fn active(&self) -> Option<&TitleTab> {
        self.tabs.iter().find(|tab| tab.active)
    }
}

/// One tab of a grouped space's title bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleTab {
    /// The whole tab, in the space's coordinates.
    pub rect: Rect,
    /// Where its icon goes.
    pub icon_rect: Rect,
    /// Where its label goes.
    pub text: Rect,
    /// The member's title. Unused for the active tab, which draws the
    /// scene's title instead.
    pub label: String,
    /// The member's icon. Unused for the active tab, which draws the scene's
    /// title icon instead.
    pub icon: Option<TitlePicture>,
    pub active: bool,
    pub hovered: bool,
    /// The pill drawn behind the active tab, in its member's tint.
    pub fill: Color,
    /// Subtle border around the active tab's pill (`Color::TRANSPARENT` for
    /// inactive tabs).
    pub border: Color,
    /// The label's color.
    pub text_color: Color,
}

/// Visual state for a space's tab strip along one edge of the body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabStripVisual {
    pub rect: Rect,
    pub orientation: TabOrientation,
    pub tabs: Vec<TabVisual>,
}

impl SpaceScene {
    /// Window-local left edge of the content area (`> 0` when a `Left` tab
    /// strip occupies that edge).
    pub(crate) fn content_left(&self) -> f32 {
        self.tab_strip
            .as_ref()
            .filter(|strip| strip.orientation == TabOrientation::Left)
            .map_or(0.0, |strip| strip.rect.right() as f32)
    }

    /// Window-local horizontal content bounds `(left, right)` after subtracting
    /// any `Left` or `Right` tab strip.
    pub(crate) fn content_x_bounds(&self, window_width: f32) -> (f32, f32) {
        let Some(strip) = &self.tab_strip else {
            return (0.0, window_width);
        };
        match strip.orientation {
            TabOrientation::Left => (strip.rect.right() as f32, window_width),
            TabOrientation::Right => (0.0, strip.rect.x as f32),
            TabOrientation::Top | TabOrientation::Bottom => (0.0, window_width),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ItemState {
    #[default]
    Normal,
    Hovered,
    Selected,
    /// Being dragged within its space: its slot is drawn faded while the
    /// drag image follows the pointer, as Explorer does.
    Dragged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemVisual {
    pub id: u64,
    pub rect: Rect,
    pub label: String,
    pub icon: Option<Icon>,
    pub state: ItemState,
    /// Whether the pointer is over the item, independent of `state` (an item
    /// can be both selected and hovered). Drives the check box's hover reveal.
    pub hovered: bool,
    /// Whether the item's check box is ticked; only drawn when the scene shows
    /// check boxes.
    pub checked: bool,
    /// Whether the item was cut; drawn ghosted until it is pasted, as Explorer
    /// dims the items awaiting a move.
    pub cut: bool,
    /// An override for the label color (Explorer's compressed/encrypted
    /// colors); `None` uses the scene's item text color.
    pub label_color: Option<Color>,
    /// OneDrive cloud availability state for a Details Status column.
    pub cloud_status: CloudStatus,
    /// The text for the view's secondary lines: Details column texts after
    /// Name, a tile's type and size, or a content row's right-hand
    /// texts. Empty outside those views.
    pub cells: Vec<String>,
}
