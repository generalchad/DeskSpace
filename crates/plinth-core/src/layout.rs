use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::geometry::{Point, Rect, Size};
use crate::grouping::Grouping;
use crate::space::{DEFAULT_TITLE_HEIGHT, ResizeEdges, Space};
use crate::view_layout::{ScrollAxis, ViewLayout, ViewMetrics};

/// The bounds grid `gap` and `padding` are clamped to, in logical pixels.
pub const GAP_RANGE: (i32, i32) = (0, 24);
/// The bounds grid `snap` is clamped to, in logical pixels.
pub const SNAP_RANGE: (i32, i32) = (0, 64);
/// The bounds a grid cell's width and height are clamped to, in logical
/// pixels. No setting changes them; the range keeps a hand-edited or shared
/// file from overflowing the layout math.
pub const CELL_SIZE_RANGE: (i32, i32) = (16, 512);
/// The bounds a grid's title bar height is clamped to, in logical pixels.
pub const TITLE_HEIGHT_RANGE: (i32, i32) = (16, 96);
/// The bounds a grid's column count is clamped to.
pub const COLUMNS_RANGE: (i32, i32) = (1, 64);
/// Maximum percentage of a monitor's usable work area used by auto-fit
/// operations without prompting (D23) and when fitting a detached tab.
pub const FIT_AREA_LIMIT_PERCENT: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GridSpec {
    /// One item's cell, icon and label, before the gap (`CELL_SIZE_RANGE`).
    pub cell_width: i32,
    /// See `cell_width`.
    pub cell_height: i32,
    /// The icon spacing between cells (`GAP_RANGE`).
    pub gap: i32,
    /// The edge padding inside a space's content area.
    pub padding: i32,
    /// A space's title bar height (`TITLE_HEIGHT_RANGE`).
    pub title_height: i32,
    /// The maximum columns of a space that sizes itself to its items
    /// (`COLUMNS_RANGE`).
    pub columns: i32,
    /// The step that moved and resized spaces snap to (`SNAP_RANGE`).
    pub snap: i32,
    /// Round a user-sized space's width and height to whole grid columns and
    /// rows when it is resized, so its edge padding stays even. Off keeps the
    /// exact dragged size (still snapped to `snap`).
    pub fit_to_grid: bool,
}

impl Default for GridSpec {
    fn default() -> Self {
        Self {
            cell_width: 96,
            cell_height: 104,
            gap: 10,
            padding: 12,
            title_height: DEFAULT_TITLE_HEIGHT,
            columns: 4,
            snap: 16,
            fit_to_grid: true,
        }
    }
}

impl GridSpec {
    /// This grid scaled by `scale` for a display or icon-size factor. The
    /// stored spec is the logical 96-DPI / 100 % base; the app scales it for
    /// the monitor's DPI and the icon-size setting, so no persisted value has
    /// to carry a scale.
    pub fn scaled(&self, scale: f32) -> Self {
        Self {
            cell_width: scale_length(self.cell_width, scale),
            cell_height: scale_length(self.cell_height, scale),
            gap: scale_length(self.gap, scale),
            padding: scale_length(self.padding, scale),
            title_height: scale_length(self.title_height, scale),
            columns: self.columns,
            snap: scale_snap(self.snap, scale),
            fit_to_grid: self.fit_to_grid,
        }
    }

    /// Like `scaled`, but the title bar and window snap step take
    /// `title_scale` instead. Both belong to window geometry on the monitor
    /// rather than item size, so spaces of different icon sizes or views
    /// align on the same monitor.
    pub fn scaled_with_title(&self, scale: f32, title_scale: f32) -> Self {
        Self {
            title_height: scale_length(self.title_height, title_scale),
            snap: scale_snap(self.snap, title_scale),
            ..self.scaled(scale)
        }
    }

    pub const fn cell(&self) -> Size {
        Size::new(self.cell_width, self.cell_height)
    }

    /// This grid with every length and count brought into its range, so a
    /// hand-edited config or a shared settings file loads within bounds.
    pub fn clamped(self) -> Self {
        let clamp = |value: i32, range: (i32, i32)| value.clamp(range.0, range.1);
        Self {
            cell_width: clamp(self.cell_width, CELL_SIZE_RANGE),
            cell_height: clamp(self.cell_height, CELL_SIZE_RANGE),
            gap: clamp(self.gap, GAP_RANGE),
            padding: clamp(self.padding, GAP_RANGE),
            title_height: clamp(self.title_height, TITLE_HEIGHT_RANGE),
            columns: clamp(self.columns, COLUMNS_RANGE),
            snap: clamp(self.snap, SNAP_RANGE),
            fit_to_grid: self.fit_to_grid,
        }
    }

    pub fn grid_position(&self, index: usize) -> Point {
        self.grid_position_in(index, self.columns)
    }

    pub fn grid_position_in(&self, index: usize, columns: i32) -> Point {
        let columns = columns.max(1) as usize;
        let column = (index % columns) as i32;
        let row = (index / columns) as i32;
        Point::new(
            self.padding + column * (self.cell_width + self.gap),
            self.padding + row * (self.cell_height + self.gap),
        )
    }

    /// How many cell columns fit in a space `width` pixels wide (at least 1).
    pub fn columns_for(&self, width: i32) -> i32 {
        columns_for(width, self.cell_width, self.gap, self.padding)
    }

    /// The width that holds `columns` whole columns with equal edge padding.
    pub fn width_for_columns(&self, columns: i32) -> i32 {
        let columns = columns.max(1);
        self.padding * 2 + columns * (self.cell_width + self.gap) - self.gap
    }

    /// `width` rounded down to whole columns, so a user-sized space has the
    /// same padding on both sides instead of the remainder on the right.
    pub fn fit_width(&self, width: i32) -> i32 {
        fit_length(width, self.cell_width, self.gap, self.padding)
    }

    /// How many cell rows fit in a space `height` pixels tall, below the title
    /// bar (at least 1).
    pub fn rows_for(&self, height: i32) -> i32 {
        let step = (self.cell_height + self.gap).max(1);
        ((height - self.title_height - self.padding * 2 + self.gap) / step).max(1)
    }

    /// The height that holds `rows` whole rows below the title bar with equal
    /// top and bottom padding.
    pub fn height_for_rows(&self, rows: i32) -> i32 {
        let rows = rows.max(1);
        self.title_height + self.padding * 2 + rows * (self.cell_height + self.gap) - self.gap
    }

    /// `height` rounded down to whole rows, so a user-sized space has the same
    /// padding above and below the grid instead of the remainder at the bottom.
    pub fn fit_height(&self, height: i32) -> i32 {
        self.title_height
            + fit_length(
                height - self.title_height,
                self.cell_height,
                self.gap,
                self.padding,
            )
    }

    /// The smallest space a user can resize to: one cell plus padding.
    pub fn min_space_size(&self) -> Size {
        Size::new(
            self.padding * 2 + self.cell_width,
            self.title_height + self.padding * 2 + self.cell_height,
        )
    }

    /// The pixels one mouse-wheel notch scrolls: one row of cells.
    pub fn scroll_step(&self) -> i32 {
        self.cell_height + self.gap
    }
}

/// `value` scaled by `scale` and rounded, at least 1 pixel.
fn scale_length(value: i32, scale: f32) -> i32 {
    ((value as f32 * scale.max(0.1)).round() as i32).max(1)
}

/// `value` scaled by `scale` and rounded, preserving `0` (snapping off).
fn scale_snap(value: i32, scale: f32) -> i32 {
    if value <= 0 {
        0
    } else {
        scale_length(value, scale)
    }
}

/// Moves the `edges` of `rect` to `point`, snapped to `snap`, keeping the
/// opposite edges fixed. The result is at least `min` and stays inside
/// `bounds`.
pub fn resize_rect(
    rect: Rect,
    edges: ResizeEdges,
    point: Point,
    min: Size,
    snap: i32,
    bounds: Rect,
) -> Rect {
    let mut left = rect.left();
    let mut top = rect.top();
    let mut right = rect.right();
    let mut bottom = rect.bottom();
    if edges.left {
        left = snap_to_grid(point.x, snap)
            .max(bounds.left())
            .min(right - min.width);
    }
    if edges.right {
        right = snap_to_grid(point.x, snap)
            .min(bounds.right())
            .max(left + min.width);
    }
    if edges.top {
        top = snap_to_grid(point.y, snap)
            .max(bounds.top())
            .min(bottom - min.height);
    }
    if edges.bottom {
        bottom = snap_to_grid(point.y, snap)
            .min(bounds.bottom())
            .max(top + min.height);
    }
    Rect::new(left, top, right - left, bottom - top)
}

/// How many cells of `cell` px with `gap` and `padding` fit along `length`
/// (at least 1). Shared by the icon grid and the order-placed views, which use
/// it on the width or the height according to their flow.
pub(crate) fn columns_for(length: i32, cell: i32, gap: i32, padding: i32) -> i32 {
    let step = (cell + gap).max(1);
    ((length - padding * 2 + gap) / step).max(1)
}

/// `length` rounded down to whole `cell` steps with `padding` at both ends,
/// the last step without a trailing `gap` (at least one cell).
pub(crate) fn fit_length(length: i32, cell: i32, gap: i32, padding: i32) -> i32 {
    padding * 2 + columns_for(length, cell, gap, padding) * (cell + gap) - gap
}

/// Sizes the space to fit its items (unless it keeps its size) and lays the
/// items out. Locked spaces are left alone, and a view that places items by
/// order keeps the space's size and `Item.position` (D17).
pub fn arrange_space(space: &mut Space, spec: GridSpec) {
    if space.locked {
        return;
    }
    // The title height follows the grid even for user-sized spaces, so an icon
    // or DPI change reaches every space.
    space.title_height = spec.title_height;
    if space.view().places_by_order() {
        return;
    }
    if space.keeps_size() {
        position_items(space, spec);
    } else {
        let size = grid_size(space, spec);
        space.rect.width = size.width;
        space.rect.height = size.height;
        place_in_columns(space, spec, spec.columns);
    }
}

/// The requested size before capping the scrolling axis, shared by the
/// confirmation and the command. Wrap at the monitor's available width (or
/// height for List), even for a space that came from a larger display.
pub fn fit_size(
    space: &Space,
    metrics: ViewMetrics,
    grouping: Option<Arc<Grouping>>,
    grid: GridSpec,
    bounds: Rect,
) -> Size {
    let chrome = space.unfolded_chrome();
    if !space.view().places_by_order() {
        let columns = grid
            .columns
            .min(grid.columns_for(bounds.width - chrome.width));
        return grid_size(space, GridSpec { columns, ..grid });
    }
    let mut rect = space.rect();
    rect.width = rect.width.min(bounds.width);
    rect.height = rect.height.min(bounds.height);
    let content = Size::new(
        (rect.width - chrome.width).max(0),
        (rect.height - chrome.height).max(0),
    );
    let mode = space.view().mode;
    let layout =
        ViewLayout::new(mode, content, space.items().len().max(1), metrics).with_grouping(grouping);
    match layout.axis() {
        ScrollAxis::Vertical => Size::new(rect.width, chrome.height + layout.extent()),
        ScrollAxis::Horizontal => Size::new(chrome.width + layout.extent(), rect.height),
    }
}

/// Fits a detached tab to its contents, capped to `bounds` and to
/// `FIT_AREA_LIMIT_PERCENT` of `bounds`'s usable area so a huge folder
/// or large space detaches at a comfortable size and scrolls.
pub fn detach_fit_size(
    space: &Space,
    metrics: ViewMetrics,
    grouping: Option<Arc<Grouping>>,
    grid: GridSpec,
    bounds: Rect,
) -> Size {
    let desired = fit_size(space, metrics, grouping, grid, bounds);
    let min = grid.min_space_size();
    let max_w = bounds.width.max(min.width);
    let max_h = bounds.height.max(min.height);
    let mut width = desired.width.clamp(min.width, max_w);
    let mut height = desired.height.clamp(min.height, max_h);
    let work_area = i64::from(bounds.width.max(1)) * i64::from(bounds.height.max(1));
    let max_area = work_area * FIT_AREA_LIMIT_PERCENT / 100;
    if i64::from(width) * i64::from(height) > max_area {
        if space.view().mode == crate::view::ViewMode::List {
            height = height.min((bounds.height * 60 / 100).max(min.height));
            width = ((max_area / i64::from(height.max(1))) as i32).clamp(min.width, width);
        } else {
            if space.view().places_by_order() {
                width = width.min((bounds.width * 60 / 100).max(min.width));
            }
            height = ((max_area / i64::from(width.max(1))) as i32).clamp(min.height, height);
        }
    }
    Size::new(width, height)
}

pub(crate) fn grid_size(space: &Space, spec: GridSpec) -> Size {
    let columns = (spec.columns.max(1) as usize).min(space.items.len().max(1));
    let rows = space.items.len().div_ceil(columns).max(1) as i32;
    let chrome = space.unfolded_chrome();
    Size::new(
        chrome.width + spec.width_for_columns(columns as i32),
        chrome.height - space.title_height + spec.height_for_rows(rows),
    )
}

/// Places items on the grid. Positions are relative to the space's content
/// area, so moving the space never has to touch its items. Spaces that keep
/// their size use as many columns as their width allows; others use
/// `spec.columns`. A view that places items by order leaves the positions
/// alone (D17).
pub fn position_items(space: &mut Space, spec: GridSpec) {
    if space.view().places_by_order() {
        return;
    }
    let columns = if space.keeps_size() {
        spec.columns_for((space.rect.width - space.unfolded_tab_chrome_width()).max(1))
    } else {
        spec.columns
    };
    place_in_columns(space, spec, columns);
}

fn place_in_columns(space: &mut Space, spec: GridSpec, columns: i32) {
    for (index, item) in space.items.iter_mut().enumerate() {
        item.position = spec.grid_position_in(index, columns);
    }
}

pub fn snap_to_grid(value: i32, grid: i32) -> i32 {
    if grid <= 1 {
        return value;
    }
    (value as f32 / grid as f32).round() as i32 * grid
}

pub fn snap_rect(rect: Rect, grid: i32) -> Rect {
    if grid <= 1 {
        return rect;
    }
    Rect::new(
        snap_to_grid(rect.x, grid),
        snap_to_grid(rect.y, grid),
        rect.width,
        rect.height,
    )
}

pub fn clamp_to_bounds(rect: Rect, bounds: Rect) -> Rect {
    let max_x = (bounds.right() - rect.width).max(bounds.x);
    let max_y = (bounds.bottom() - rect.height).max(bounds.y);
    Rect::new(
        rect.x.clamp(bounds.x, max_x),
        rect.y.clamp(bounds.y, max_y),
        rect.width,
        rect.height,
    )
}

pub fn resolve_collisions(spaces: &mut [Space], gap: i32, bounds: Rect) {
    let mut placed: Vec<Rect> = Vec::with_capacity(spaces.len());
    for space in spaces.iter_mut() {
        // A hidden tab sits under its group's shown one; the group follows
        // that one afterwards.
        if space.is_hidden_tab() {
            continue;
        }
        if space.locked {
            placed.push(space.rect);
            continue;
        }
        let mut candidate = space.rect;
        let mut attempts = 0;
        while placed.iter().any(|other| other.intersects(candidate)) && attempts < 64 {
            candidate.y += candidate.height + gap;
            candidate = clamp_to_bounds(candidate, bounds);
            attempts += 1;
        }
        space.rect = candidate;
        placed.push(candidate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::{ItemId, SpaceId};
    use crate::item::Item;
    use crate::item::ItemFacts;

    fn space_with_items(count: usize) -> Space {
        let mut space = Space::new(SpaceId(1), "Test", Rect::new(0, 0, 10, 10));
        for index in 0..count {
            space.push_item(Item::new(
                ItemId(index as u64 + 1),
                format!("item{index}"),
                ItemFacts::default(),
            ));
        }
        space
    }

    #[test]
    fn arrange_positions_items_inside_content() {
        let spec = GridSpec::default();
        let mut space = space_with_items(5);
        space.rect.x = 100;
        space.rect.y = 200;
        arrange_space(&mut space, spec);

        let content = space.content_rect();
        let local_content = Rect::new(0, 0, content.width, content.height);
        assert_eq!(space.items.len(), 5);
        for item in &space.items {
            assert!(local_content.contains(item.position));
        }
    }

    #[test]
    fn moving_a_space_keeps_item_positions() {
        let spec = GridSpec::default();
        let mut space = space_with_items(3);
        arrange_space(&mut space, spec);
        let before: Vec<Point> = space.items.iter().map(|item| item.position).collect();
        space.set_position(Point::new(500, 400));
        let after: Vec<Point> = space.items.iter().map(|item| item.position).collect();
        assert_eq!(before, after);
    }

    #[test]
    fn scaling_grows_the_grid_but_keeps_columns() {
        let base = GridSpec::default();
        let doubled = base.scaled(2.0);
        assert_eq!(doubled.cell_width, base.cell_width * 2);
        assert_eq!(doubled.cell_height, base.cell_height * 2);
        assert_eq!(doubled.gap, base.gap * 2);
        assert_eq!(doubled.padding, base.padding * 2);
        assert_eq!(doubled.title_height, base.title_height * 2);
        assert_eq!(doubled.columns, base.columns);
        // A scale never collapses a dimension to zero.
        assert!(base.scaled(0.0).cell_width >= 1);
        assert_eq!(base.scaled(1.0), base);
    }

    #[test]
    fn the_title_bar_and_snap_take_their_own_scale() {
        let base = GridSpec::default();
        let zoomed = base.scaled_with_title(2.0, 1.0);
        assert_eq!(zoomed.title_height, base.title_height);
        assert_eq!(zoomed.snap, base.snap);
        assert_eq!(zoomed.cell_width, base.cell_width * 2);
        let high_dpi = base.scaled_with_title(2.0, 1.5);
        assert_eq!(
            high_dpi.title_height,
            (base.title_height as f32 * 1.5).round() as i32
        );
        assert_eq!(high_dpi.snap, (base.snap as f32 * 1.5).round() as i32);

        let no_snap = GridSpec { snap: 0, ..base };
        assert_eq!(no_snap.scaled_with_title(2.0, 1.5).snap, 0);
    }

    #[test]
    fn snap_rounds_to_nearest_multiple() {
        assert_eq!(snap_to_grid(23, 16), 16);
        assert_eq!(snap_to_grid(25, 16), 32);
        assert_eq!(snap_to_grid(7, 0), 7);
    }

    #[test]
    fn clamped_brings_the_grid_into_range() {
        let spec = GridSpec {
            gap: 999,
            padding: -4,
            snap: 500,
            ..GridSpec::default()
        }
        .clamped();
        assert_eq!(spec.gap, GAP_RANGE.1);
        assert_eq!(spec.padding, GAP_RANGE.0);
        assert_eq!(spec.snap, SNAP_RANGE.1);
        assert_eq!(GridSpec::default().clamped(), GridSpec::default());
    }

    #[test]
    fn clamped_bounds_the_lengths_no_setting_shows() {
        let huge = GridSpec {
            cell_width: i32::MAX,
            cell_height: i32::MAX,
            title_height: i32::MAX,
            columns: i32::MAX,
            ..GridSpec::default()
        }
        .clamped();
        assert_eq!(huge.cell(), Size::new(CELL_SIZE_RANGE.1, CELL_SIZE_RANGE.1));
        assert_eq!(huge.title_height, TITLE_HEIGHT_RANGE.1);
        assert_eq!(huge.columns, COLUMNS_RANGE.1);

        let tiny = GridSpec {
            cell_width: i32::MIN,
            cell_height: -1,
            title_height: 0,
            columns: 0,
            ..GridSpec::default()
        }
        .clamped();
        assert_eq!(tiny.cell(), Size::new(CELL_SIZE_RANGE.0, CELL_SIZE_RANGE.0));
        assert_eq!(tiny.title_height, TITLE_HEIGHT_RANGE.0);
        assert_eq!(tiny.columns, COLUMNS_RANGE.0);
    }

    #[test]
    fn clamp_keeps_rect_inside_bounds() {
        let bounds = Rect::new(0, 0, 800, 600);
        let rect = Rect::new(900, 700, 100, 100);
        let clamped = clamp_to_bounds(rect, bounds);
        assert_eq!(clamped, Rect::new(700, 500, 100, 100));
    }

    #[test]
    fn columns_follow_width() {
        let spec = GridSpec::default();
        // 12 + 96 + 12 fits one column; each further column needs 106.
        assert_eq!(spec.columns_for(120), 1);
        assert_eq!(spec.columns_for(225), 1);
        assert_eq!(spec.columns_for(226), 2);
        assert_eq!(spec.columns_for(0), 1);
    }

    #[test]
    fn width_fits_whole_columns() {
        let spec = GridSpec::default();
        // One column is padding + cell + padding; each further column adds 106.
        assert_eq!(spec.width_for_columns(1), 120);
        assert_eq!(spec.width_for_columns(4), 438);
        assert_eq!(spec.fit_width(480), 438);
        assert_eq!(spec.fit_width(438), 438, "already exact");
        assert_eq!(spec.fit_width(437), 332, "rounds down to three columns");
        assert_eq!(spec.fit_width(0), spec.min_space_size().width);
    }

    #[test]
    fn height_fits_whole_rows() {
        let spec = GridSpec::default();
        // Title bar and padding, then rows of 114; the last row has no gap.
        assert_eq!(spec.height_for_rows(1), spec.min_space_size().height);
        assert_eq!(spec.height_for_rows(2), 28 + 24 + 2 * 114 - 10);
        assert_eq!(spec.fit_height(320), 270);
        assert_eq!(spec.fit_height(270), 270, "already exact");
        assert_eq!(spec.fit_height(100), spec.min_space_size().height);
    }

    #[test]
    fn user_sized_spaces_keep_size_and_reflow() {
        let spec = GridSpec::default();
        let mut space = space_with_items(5);
        space.user_sized = true;
        space.rect = Rect::new(0, 0, 226, 150);
        arrange_space(&mut space, spec);
        assert_eq!(space.rect, Rect::new(0, 0, 226, 150));
        assert_eq!(space.items[2].position, Point::new(12, 12 + 104 + 10));
        assert_eq!(space.items[1].position.y, space.items[0].position.y);
    }

    #[test]
    fn resize_moves_only_grabbed_edges_and_respects_minimum() {
        let bounds = Rect::new(0, 0, 1920, 1080);
        let min = Size::new(120, 160);
        let rect = Rect::new(400, 400, 400, 300);
        let bottom_right = ResizeEdges {
            right: true,
            bottom: true,
            ..ResizeEdges::NONE
        };
        let grown = resize_rect(rect, bottom_right, Point::new(1001, 899), min, 16, bounds);
        assert_eq!(grown, Rect::new(400, 400, 608, 496));

        let left = ResizeEdges {
            left: true,
            ..ResizeEdges::NONE
        };
        let squeezed = resize_rect(rect, left, Point::new(790, 500), min, 16, bounds);
        assert_eq!(squeezed, Rect::new(680, 400, 120, 300));

        let clamped = resize_rect(rect, bottom_right, Point::new(5000, 5000), min, 16, bounds);
        assert_eq!((clamped.right(), clamped.bottom()), (1920, 1080));
    }

    #[test]
    fn collisions_push_spaces_down() {
        let bounds = Rect::new(0, 0, 1920, 1080);
        let mut spaces = vec![
            Space::new(SpaceId(1), "A", Rect::new(0, 0, 200, 200)),
            Space::new(SpaceId(2), "B", Rect::new(0, 0, 200, 200)),
        ];
        resolve_collisions(&mut spaces, 10, bounds);
        assert!(!spaces[0].rect.intersects(spaces[1].rect));
    }

    #[test]
    fn detach_fit_size_shrinks_oversized_spaces_and_caps_at_thirty_percent_area() {
        let grid = GridSpec::default();
        let bounds = Rect::new(0, 0, 1920, 1080);
        let max_area =
            i64::from(bounds.width) * i64::from(bounds.height) * FIT_AREA_LIMIT_PERCENT / 100;

        // Oversized space with 1 item shrinks to fit its contents.
        let mut small = space_with_items(1);
        small.rect = Rect::new(0, 0, 900, 700);
        let small_metrics = ViewMetrics::for_view(small.view(), grid, 1.0, 100);
        let fitted = detach_fit_size(&small, small_metrics, None, grid, bounds);
        assert!(fitted.width < 900 && fitted.height < 700);

        // Huge icon grid space is capped to <= 30% of the monitor work area.
        let huge = space_with_items(200);
        let huge_metrics = ViewMetrics::for_view(huge.view(), grid, 1.0, 100);
        let capped_grid = detach_fit_size(&huge, huge_metrics, None, grid, bounds);
        assert!(i64::from(capped_grid.width) * i64::from(capped_grid.height) <= max_area);
        assert!(capped_grid.width <= bounds.width && capped_grid.height <= bounds.height);

        // Huge wide Details space caps both width and area cleanly.
        let mut details = space_with_items(200);
        details.rect = Rect::new(0, 0, 1800, 900);
        details.view.mode = crate::view::ViewMode::Details;
        let details_metrics = ViewMetrics::for_view(details.view(), grid, 1.0, 100);
        let capped_details = detach_fit_size(&details, details_metrics, None, grid, bounds);
        assert!(i64::from(capped_details.width) * i64::from(capped_details.height) <= max_area);
        assert!(capped_details.width <= bounds.width * 60 / 100);

        // Huge List space caps width/height to <= 30% area as well.
        let mut list = space_with_items(200);
        list.rect = Rect::new(0, 0, 400, 900);
        list.view.mode = crate::view::ViewMode::List;
        let list_metrics = ViewMetrics::for_view(list.view(), grid, 1.0, 100);
        let capped_list = detach_fit_size(&list, list_metrics, None, grid, bounds);
        assert!(i64::from(capped_list.width) * i64::from(capped_list.height) <= max_area);

        // Empty space never shrinks below min_space_size.
        let empty = Space::new(SpaceId(9), "Empty", Rect::new(0, 0, 500, 500));
        let empty_metrics = ViewMetrics::for_view(empty.view(), grid, 1.0, 100);
        let empty_fit = detach_fit_size(&empty, empty_metrics, None, grid, bounds);
        let min = grid.min_space_size();
        assert!(empty_fit.width >= min.width && empty_fit.height >= min.height);
    }
}
