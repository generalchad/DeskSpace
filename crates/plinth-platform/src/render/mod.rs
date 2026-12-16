pub mod ash;
pub(crate) mod black_hole;
pub mod burn;
pub mod burn_smoke;
pub(crate) mod color_picker;
pub mod d2d;
pub mod dissolve;
#[cfg(test)]
mod effect_sheet;
pub mod flames;
pub(crate) mod glyph;
pub mod guides;
pub(crate) mod highlight;
pub(crate) mod lamp;
pub(crate) mod math;
pub mod noise;
pub(crate) mod privacy;
pub mod scene;
pub mod scroll;
pub mod shadow;
pub mod transition;
pub(crate) mod wallpaper;
pub mod zoom_bar;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) use d2d::{BorderStroke, PaintFrame};
pub use d2d::{Painter, PreparedScene};
pub use guides::GuidesVisual;
pub use scene::{
    ColumnAlign, DetailsColumnKind, DetailsColumnVisual, DetailsView, DropInto, FilterBarVisual,
    FoldButton, GroupHeaderVisual, ItemLayout, ItemState, ItemVisual, Masking, ScrollBarVisual,
    ScrollThumbStyle, ShadowStyle, SpaceScene, SpaceStyle, StatusBar, StatusButtonVisual,
    TabStripVisual, TabVisual, TitleEdit, TitleIcon, TitlePicture, TitleTab, TitleTabs,
};
pub use transition::{Content, Geometry, Mask, Play, Side, Transition, TransitionFrame, Way};
pub use zoom_bar::ZoomBar;

use plinth_core::geometry::Rect;
use plinth_core::theme::LABEL_SIZE_RANGE;
use plinth_core::typography::{Font, Role};

/// Icon size within an item cell, at the 96-DPI / 100 % base. 48 px is
/// Windows' default desktop icon size ("Medium icons" at 100 % DPI), so the
/// default icon size setting is 1:1 with Explorer's desktop.
pub const ITEM_ICON_SIZE: i32 = 48;
/// An icon cell's highlight around its icon and label, at the base size, as
/// measured on Explorer's desktop on Windows 11 at 100 % with 40 px icons:
/// the highlight starts 2 px above the icon, Explorer's 15 px label line
/// starts 3 px below the icon, and the highlight ends 2 px below that line.
/// A label line here is 16 px, with its baseline a pixel lower in the line,
/// so a 2 px gap puts the text on Explorer's rows and 2 px below the line
/// ends the highlight on Explorer's.
pub const ITEM_ICON_TOP: i32 = 2;
const ITEM_LABEL_GAP: i32 = 2;
const ITEM_LABEL_BOTTOM: i32 = 2;
/// One label line at 100 % label size and 96 DPI; it grows with the display,
/// as the label font does, but not with the icon size.
const ITEM_LABEL_LINE_HEIGHT: f32 = 16.0;
/// The DPI sizes are given at.
pub(crate) const BASE_DPI: u32 = 96;
/// How far short of the next icon cell, to the right and below, a highlight
/// stops: Explorer's is 74 px wide on its 75 px step.
pub(crate) const ITEM_FRAME_GAP: i32 = 1;
/// How far the highlight and focus rectangle of a row or tile (every view
/// but the icon grids) sit inside its cell.
pub(crate) const ITEM_FRAME_INSET: i32 = 2;
/// Explorer-style item check box, placed as `CheckBoxAnchor` says. As
/// measured in an Explorer window on Windows 11, it is 16 px at 125 % in the
/// icon views, List, Details, Tiles, and Content, with icons from 16 to 256 px,
/// so it grows with the display and not with the icon.
pub const ITEM_CHECK_BOX_SIZE: i32 = 13;
/// How far the check box sits inside the highlight's left and top edges, as
/// measured in the same window: 5 and 3 px at 125 %.
const ITEM_CHECK_BOX_LEFT: i32 = 4;
const ITEM_CHECK_BOX_TOP: i32 = 2;
/// Slack around the drawn box that still counts as a click on it.
const ITEM_CHECK_BOX_SLACK: i32 = 2;
/// Inline cell (Small icons, and List later) at the base size: the inset from
/// the cell's left edge and the gap after the icon. The icon leaves the inset,
/// a check box, and a gap to its left, and the label comes after it.
const INLINE_INSET: i32 = 4;
const INLINE_GAP: i32 = 4;

/// What an icon cell's check box is placed from. Explorer has two answers, and
/// each surface takes the one of what it stands in for. A row's or a tile's box
/// is always at its highlight's left edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckBoxAnchor {
    /// Inside the highlight's top-left corner, wherever the icon is, as in an
    /// Explorer window: a space.
    Highlight,
    /// On the icon's top-left corner, as on Explorer's desktop: the desktop
    /// layer.
    Icon,
}

/// Item sizes scaled for DPI and the icon-size setting. The painter and the
/// app's hit tests share these so they always agree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemMetrics {
    pub icon_size: i32,
    /// From an icon cell's top, where its highlight starts, to the icon.
    pub icon_top: i32,
    /// Gap between the icon and its label.
    pub label_gap: i32,
    /// From the label's last line to the highlight's bottom edge.
    pub label_bottom: i32,
    /// The check box's side. The icon size leaves it alone, as it does
    /// Explorer's.
    pub check_box_size: i32,
    /// From the highlight's left and top edges to the check box.
    pub check_box_left: i32,
    pub check_box_top: i32,
    pub check_box_anchor: CheckBoxAnchor,
    /// The inline cell's left inset and the gap after its icon.
    pub inline_inset: i32,
    pub inline_gap: i32,
    /// The DPI of the display the surface is on, which its text is drawn at.
    /// The icon size leaves it alone, as it does Explorer's labels.
    pub text_dpi: u32,
    /// The 96-DPI font size of `Role::ItemLabel` (`12.0` by default).
    pub label_font_size: f32,
}

/// `value` at `scale`, in whole pixels and never nothing.
fn scaled(value: i32, scale: f32) -> i32 {
    ((value as f32 * scale.max(0.1)).round() as i32).max(1)
}

impl ItemMetrics {
    /// The metrics for a display/icon factor (`1.0` is the 96-DPI base), with
    /// text and check boxes for a 96-DPI display (`on_display`).
    pub fn for_scale(scale: f32) -> Self {
        let scaled = |value| scaled(value, scale);
        Self {
            icon_size: scaled(ITEM_ICON_SIZE),
            icon_top: scaled(ITEM_ICON_TOP),
            label_gap: scaled(ITEM_LABEL_GAP),
            label_bottom: scaled(ITEM_LABEL_BOTTOM),
            check_box_size: ITEM_CHECK_BOX_SIZE,
            check_box_left: ITEM_CHECK_BOX_LEFT,
            check_box_top: ITEM_CHECK_BOX_TOP,
            check_box_anchor: CheckBoxAnchor::Highlight,
            inline_inset: scaled(INLINE_INSET),
            inline_gap: scaled(INLINE_GAP),
            text_dpi: BASE_DPI,
            label_font_size: Font::default_for(Role::ItemLabel).size,
        }
    }

    /// The same metrics with text and check boxes for a display of `scale`
    /// (`1.0` is 96 DPI).
    pub fn on_display(self, scale: f32) -> Self {
        Self {
            check_box_size: scaled(ITEM_CHECK_BOX_SIZE, scale),
            check_box_left: scaled(ITEM_CHECK_BOX_LEFT, scale),
            check_box_top: scaled(ITEM_CHECK_BOX_TOP, scale),
            text_dpi: (scale * BASE_DPI as f32).round().max(1.0) as u32,
            ..self
        }
    }

    /// The same metrics with `Role::ItemLabel`'s 96-DPI font size, so label
    /// lines grow with Settings > Fonts > Item label.
    pub fn with_label_font_size(self, size: f32) -> Self {
        Self {
            label_font_size: size.max(1.0),
            ..self
        }
    }

    /// One label line at `label_size` percent (`LABEL_SIZE_RANGE`), in pixels.
    pub(crate) fn label_line_height(&self, label_size: u8) -> f32 {
        let font_scale = self.label_font_size / Font::default_for(Role::ItemLabel).size;
        let size = label_size.clamp(LABEL_SIZE_RANGE.0, LABEL_SIZE_RANGE.1) as f32 / 100.0;
        ITEM_LABEL_LINE_HEIGHT * font_scale * size * self.text_dpi as f32 / BASE_DPI as f32
    }

    /// How tall an icon cell's highlight is around a label of `label_lines`
    /// lines (one or two) at `label_size` percent (`LABEL_SIZE_RANGE`): the
    /// icon's inset, the icon, the label gap, the lines, and the space below
    /// them. It hugs the item, as Explorer's does, so a one-line name gets a
    /// shorter highlight than a two-line one.
    pub fn grid_frame_height(&self, label_lines: u8, label_size: u8) -> i32 {
        let lines = label_lines.clamp(1, 2) as f32;
        let label = (lines * self.label_line_height(label_size)).ceil() as i32;
        self.icon_top + self.icon_size + self.label_gap + label + self.label_bottom
    }

    /// The height of a grid cell: the tallest highlight an item can have
    /// with `label_lines` lines, and the gap that keeps it off the row below.
    pub fn grid_cell_height(&self, label_lines: u8, label_size: u8) -> i32 {
        self.grid_frame_height(label_lines, label_size) + ITEM_FRAME_GAP
    }

    /// Where an icon cell `width` wide puts its icon's left edge, from the
    /// cell's: centered in the highlight, on a whole pixel.
    pub fn grid_icon_left(&self, width: i32) -> i32 {
        (width - ITEM_FRAME_GAP - self.icon_size).div_euclid(2)
    }
}

/// The check box's rectangle inside an item cell, in the same coordinate
/// system as the cell. The painter draws it here.
pub fn item_check_box(cell: Rect, metrics: ItemMetrics, layout: ItemLayout) -> Rect {
    let (left, top) = match layout {
        // A grid's highlight starts at its cell's corner.
        ItemLayout::Grid => match metrics.check_box_anchor {
            CheckBoxAnchor::Highlight => (
                cell.x + metrics.check_box_left,
                cell.y + metrics.check_box_top,
            ),
            CheckBoxAnchor::Icon => (
                cell.x + metrics.grid_icon_left(cell.width),
                cell.y + metrics.icon_top,
            ),
        },
        ItemLayout::Inline | ItemLayout::Details | ItemLayout::Tiles | ItemLayout::Content => (
            cell.x + ITEM_FRAME_INSET + metrics.check_box_left,
            cell.y + (cell.height - metrics.check_box_size) / 2,
        ),
    };
    Rect::new(left, top, metrics.check_box_size, metrics.check_box_size)
}

/// The region that counts as a click on the check box: the drawn box plus a
/// little slack, so a near miss still toggles it.
pub fn item_check_box_hit(cell: Rect, metrics: ItemMetrics, layout: ItemLayout) -> Rect {
    let drawn = item_check_box(cell, metrics, layout);
    let slack = (ITEM_CHECK_BOX_SLACK as f32
        * (metrics.check_box_size as f32 / ITEM_CHECK_BOX_SIZE as f32))
        .round() as i32;
    let slack = slack.max(ITEM_CHECK_BOX_SLACK);
    Rect::new(
        drawn.x - slack,
        drawn.y - slack,
        drawn.width + slack * 2,
        drawn.height + slack * 2,
    )
}

/// A decoded icon: premultiplied BGRA pixels, cheap to clone. The pixels are
/// owned here rather than borrowed from an `HICON`, so a scene stays valid
/// after `IconCache` evicts the icon it came from. Painters cache GPU bitmaps
/// by `id`, which is never reused within a process.
#[derive(Clone)]
pub struct Icon(Arc<IconImage>);

struct IconImage {
    id: u64,
    width: u32,
    height: u32,
    pixels: Box<[u8]>,
    thumbnail: bool,
    opaque: bool,
}

impl Icon {
    /// `pixels` holds `width * height` premultiplied BGRA pixels, top-down.
    pub fn new(width: u32, height: u32, pixels: Box<[u8]>) -> Self {
        Self::with_kind(width, height, pixels, false, false)
    }

    /// Creates a decoded thumbnail from top-down premultiplied BGRA `pixels`.
    pub fn new_thumbnail(width: u32, height: u32, pixels: Box<[u8]>) -> Self {
        let opaque = pixels.as_chunks::<4>().0.iter().all(|px| px[3] == 255);
        Self::with_kind(width, height, pixels, true, opaque)
    }

    fn with_kind(
        width: u32,
        height: u32,
        pixels: Box<[u8]>,
        thumbnail: bool,
        opaque: bool,
    ) -> Self {
        // Process state: the next icon id. Every `IconImage` needs a unique id
        // without an owner to hold the counter, and it only ever increments.
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        debug_assert_eq!(pixels.len(), width as usize * height as usize * 4);
        Self(Arc::new(IconImage {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            pixels,
            thumbnail,
            opaque,
        }))
    }

    pub fn id(&self) -> u64 {
        self.0.id
    }

    pub fn width(&self) -> u32 {
        self.0.width
    }

    pub fn height(&self) -> u32 {
        self.0.height
    }

    pub fn is_thumbnail(&self) -> bool {
        self.0.thumbnail
    }

    pub fn is_opaque(&self) -> bool {
        self.0.opaque
    }

    pub fn byte_len(&self) -> usize {
        self.0.pixels.len()
    }

    pub(crate) fn pixels(&self) -> &[u8] {
        &self.0.pixels
    }
}

impl PartialEq for Icon {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl Eq for Icon {}

impl std::fmt::Debug for Icon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Icon")
            .field("id", &self.id())
            .field("width", &self.width())
            .field("height", &self.height())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spaces_check_box_sits_in_the_highlights_corner_at_any_icon_size() {
        let cell = Rect::new(100, 200, 344, 400);
        for icon_size in [16, 60, 320] {
            let metrics = ItemMetrics {
                icon_size,
                ..ItemMetrics::for_scale(icon_size as f32 / ITEM_ICON_SIZE as f32).on_display(1.25)
            };
            assert_eq!(
                item_check_box(cell, metrics, ItemLayout::Grid),
                Rect::new(105, 203, 16, 16),
                "Explorer's, with a {icon_size} px icon"
            );
        }
    }

    #[test]
    fn the_layers_check_box_sits_on_the_icons_corner() {
        // Measured on a list view with the desktop's styles at 125 %: a 60 px
        // icon 17 px into its 95 px cell, with the box on its corner.
        let metrics = ItemMetrics {
            check_box_anchor: CheckBoxAnchor::Icon,
            icon_size: 60,
            ..ItemMetrics::for_scale(1.0).on_display(1.25)
        };
        assert_eq!(
            item_check_box(Rect::new(100, 200, 95, 122), metrics, ItemLayout::Grid),
            Rect::new(117, 202, 16, 16)
        );
    }

    #[test]
    fn an_inline_check_box_sits_at_the_left_edge() {
        let cell = Rect::new(100, 200, 200, 22);
        let metrics = ItemMetrics::for_scale(1.0);
        let checkbox = item_check_box(cell, metrics, ItemLayout::Inline);
        assert_eq!(checkbox.x, 100 + ITEM_FRAME_INSET + ITEM_CHECK_BOX_LEFT);
        assert_eq!(checkbox.y, 200 + (22 - ITEM_CHECK_BOX_SIZE) / 2);
        assert_eq!(checkbox.width, ITEM_CHECK_BOX_SIZE);
        let hit = item_check_box_hit(cell, metrics, ItemLayout::Inline);
        assert_eq!(hit.center(), checkbox.center());
    }

    #[test]
    fn a_check_box_grows_with_the_display_and_not_with_the_icon() {
        // Explorer's is 16 px at 125 %, whatever the icon size.
        for icon_scale in [0.25, 1.0, 256.0 / ITEM_ICON_SIZE as f32] {
            let metrics = ItemMetrics::for_scale(icon_scale);
            assert_eq!(metrics.check_box_size, 13);
            assert_eq!(metrics.on_display(1.25).check_box_size, 16);
            assert_eq!(metrics.on_display(1.5).check_box_size, 20);
            assert_eq!(metrics.on_display(2.0).check_box_size, 26);
        }
        let cell = Rect::new(0, 0, 144, 156);
        let metrics = ItemMetrics::for_scale(1.5).on_display(1.5);
        assert_eq!(metrics.icon_size, ITEM_ICON_SIZE * 3 / 2);
        let checkbox = item_check_box(cell, metrics, ItemLayout::Grid);
        assert_eq!(checkbox.width, metrics.check_box_size);
        // The hit region is always at least the drawn box.
        let hit = item_check_box_hit(cell, metrics, ItemLayout::Grid);
        assert!(hit.width >= checkbox.width);
    }

    #[test]
    fn a_one_line_highlight_is_as_tall_as_explorers() {
        // Measured on Explorer's desktop at 100 % with a 40 px icon: the
        // highlight of a one-line name is 62 px tall.
        let metrics = ItemMetrics::for_scale(40.0 / ITEM_ICON_SIZE as f32);
        assert_eq!(metrics.icon_size, 40);
        assert_eq!(metrics.grid_frame_height(1, 100), 62);
        assert_eq!(metrics.grid_frame_height(2, 100), 62 + 16);
        assert_eq!(metrics.grid_frame_height(9, 100), 62 + 16, "two at most");
    }

    #[test]
    fn a_label_line_grows_with_the_display_and_not_with_the_icon() {
        let line = |metrics: ItemMetrics| metrics.label_line_height(100);
        let base = ItemMetrics::for_scale(1.0);
        assert_eq!(line(base), 16.0);
        assert_eq!(line(ItemMetrics::for_scale(2.0)), 16.0, "a larger icon");
        assert_eq!(line(base.on_display(1.25)), 20.0);
        assert_eq!(
            base.on_display(1.5).grid_frame_height(2, 100) - base.grid_frame_height(2, 100),
            16,
            "two lines of 24 rather than 16 px"
        );
    }

    #[test]
    fn a_label_line_grows_with_the_item_label_font_size() {
        let base = ItemMetrics::for_scale(1.0);
        let bigger = base.with_label_font_size(18.0);
        assert_eq!(bigger.label_line_height(100), 24.0);
        assert_eq!(bigger.on_display(1.5).label_line_height(100), 36.0);
        assert!(bigger.grid_frame_height(2, 100) > base.grid_frame_height(2, 100));
    }

    #[test]
    fn a_grid_cell_holds_its_tallest_highlight_and_the_gap_below_it() {
        let metrics = ItemMetrics::for_scale(1.0);
        for (lines, size) in [(1, 100), (2, 100), (2, 150)] {
            assert_eq!(
                metrics.grid_cell_height(lines, size),
                metrics.grid_frame_height(lines, size) + ITEM_FRAME_GAP
            );
        }
        assert!(metrics.grid_cell_height(1, 100) < metrics.grid_cell_height(2, 100));
        assert!(metrics.grid_cell_height(2, 100) < metrics.grid_cell_height(2, 150));
    }

    #[test]
    fn the_icon_is_centered_in_the_highlight() {
        let metrics = ItemMetrics::for_scale(1.0);
        // A 75 px cell has a 74 px highlight, 13 px each side of the icon.
        assert_eq!(metrics.grid_icon_left(75), 13);
        assert_eq!(metrics.grid_icon_left(76), 13);
        // A cell narrower than its icon still centers it.
        assert_eq!(metrics.grid_icon_left(41), -4);
    }

    #[test]
    fn icon_and_thumbnail_metadata_tracks_kind_opacity_and_bytes() {
        let icon = Icon::new(2, 2, vec![255; 16].into_boxed_slice());
        assert!(!icon.is_thumbnail());
        assert!(!icon.is_opaque());
        assert_eq!(icon.byte_len(), 16);

        let opaque_thumb = Icon::new_thumbnail(2, 1, vec![10, 20, 30, 255, 40, 50, 60, 255].into());
        assert!(opaque_thumb.is_thumbnail());
        assert!(opaque_thumb.is_opaque());
        assert_eq!(opaque_thumb.byte_len(), 8);

        let alpha_thumb = Icon::new_thumbnail(2, 1, vec![10, 20, 30, 255, 0, 0, 0, 0].into());
        assert!(alpha_thumb.is_thumbnail());
        assert!(!alpha_thumb.is_opaque());
        assert_eq!(alpha_thumb.byte_len(), 8);
    }
}
