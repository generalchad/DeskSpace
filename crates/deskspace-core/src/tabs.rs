//! Per-space tab chrome settings and rule-free pagination (D45).

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::filter::FilterProjection;
use crate::geometry::{Rect, Size};
use crate::grouping::Grouping;
use crate::id::GroupId;
use crate::layout::columns_for;
use crate::lenient::known_or_default;
use crate::view::ViewMode;
use crate::view_layout::ViewMetrics;

/// Allowed tab strip thickness range in logical pixels at 96 DPI.
pub const TAB_SIZE_RANGE: (u8, u8) = (20, 120);

/// Default tab strip thickness in logical pixels at 96 DPI.
pub const DEFAULT_TAB_SIZE: u8 = 28;

/// Edge of a space's body where the tab strip sits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabOrientation {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl TabOrientation {
    /// Whether tabs stack along a vertical edge (`Left` or `Right`).
    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// How a tabbed space splits its items into pages (D45).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paginate {
    /// Fill each page with as many items as fit without scrolling inside the
    /// space's content area and view metrics.
    #[default]
    Fit,
    /// Show one group per page (labelled by the group name), falling back to
    /// `Fit` when the space is not grouped.
    ByGroup,
}

/// Per-space tab strip settings, stored on `Space` (tabs are space chrome,
/// outside `SpaceLook`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabSettings {
    pub enabled: bool,
    pub size: u8,
    #[serde(deserialize_with = "known_or_default")]
    pub orientation: TabOrientation,
    #[serde(deserialize_with = "known_or_default")]
    pub paginate: Paginate,
}

impl Default for TabSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            size: DEFAULT_TAB_SIZE,
            orientation: TabOrientation::Top,
            paginate: Paginate::Fit,
        }
    }
}

impl TabSettings {
    /// This setting with `size` clamped inside `TAB_SIZE_RANGE`.
    pub fn clamped(mut self) -> Self {
        self.size = self.size.clamp(TAB_SIZE_RANGE.0, TAB_SIZE_RANGE.1);
        self
    }

    /// Whether this matches [`TabSettings::default`], so unchanged spaces omit
    /// `tabs` from `deskspace.toml`.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// A space's place in a tab group (D45 Phase 2), where the members' titles
/// are the tabs. Every member of a group shows one tab; `Desktop` keeps the
/// group whole (`Desktop::repair_tab_groups`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabMembership {
    pub group: GroupId,
    /// The tab's position; members sort by it, then by their place in the
    /// space list.
    #[serde(default)]
    pub order: u16,
    /// The tab shown. Only this member's window is visible.
    #[serde(default)]
    pub active: bool,
}

/// Scales `tabs.size` to the space's title height so zooms leave strip
/// chrome proportional to the title bar.
pub(crate) fn scaled_strip_size(
    tabs: &TabSettings,
    title_height: i32,
    base_title_height: i32,
) -> i32 {
    if !tabs.enabled {
        return 0;
    }
    (tabs.size as f32 * title_height as f32 / base_title_height as f32).round() as i32
}

/// Splits `body` (desktop coordinates between title bar and status bar) into
/// `(tab_strip_rect, content_rect)`.
pub(crate) fn split_body_for_tabs(
    body: Rect,
    tabs: &TabSettings,
    strip_size: i32,
) -> (Option<Rect>, Rect) {
    if !tabs.enabled || body.width <= 0 || body.height <= 0 {
        return (None, body);
    }
    let strip = strip_size.max(0);
    match tabs.orientation {
        TabOrientation::Top => {
            let h = strip.min(body.height);
            (
                Some(Rect::new(body.x, body.y, body.width, h)),
                Rect::new(body.x, body.y + h, body.width, body.height - h),
            )
        }
        TabOrientation::Bottom => {
            let h = strip.min(body.height);
            (
                Some(Rect::new(body.x, body.y + body.height - h, body.width, h)),
                Rect::new(body.x, body.y, body.width, body.height - h),
            )
        }
        TabOrientation::Left => {
            let w = strip.min(body.width);
            (
                Some(Rect::new(body.x, body.y, w, body.height)),
                Rect::new(body.x + w, body.y, body.width - w, body.height),
            )
        }
        TabOrientation::Right => {
            let w = strip.min(body.width);
            (
                Some(Rect::new(body.x + body.width - w, body.y, w, body.height)),
                Rect::new(body.x, body.y, body.width - w, body.height),
            )
        }
    }
}

/// How many items fit on a single page for `mode`, `content`, and `metrics`
/// (always at least 1).
pub fn page_capacity(mode: ViewMode, content: Size, metrics: ViewMetrics) -> usize {
    let available_h = match mode {
        ViewMode::Details => (content.height - metrics.header).max(0),
        _ => content.height.max(0),
    };
    let available_w = content.width.max(0);
    let cols = if mode.rows_fill_width() {
        1
    } else {
        columns_for(
            available_w,
            metrics.cell.width,
            metrics.gap,
            metrics.padding,
        )
    };
    let rows = columns_for(
        available_h,
        metrics.cell.height,
        metrics.gap,
        metrics.padding,
    );
    (cols * rows).max(1) as usize
}

/// Total number of pages for `shown_count` items under `rule` (always at
/// least 1, so empty spaces keep Page 1).
pub fn page_count(
    rule: Paginate,
    mode: ViewMode,
    content: Size,
    metrics: ViewMetrics,
    shown_count: usize,
) -> usize {
    match rule {
        Paginate::Fit | Paginate::ByGroup => {
            let cap = page_capacity(mode, content, metrics);
            shown_count.div_ceil(cap).max(1)
        }
    }
}

/// Clamps `page` into `0..pages.max(1)` when pages shrink.
pub fn clamp_page(page: usize, pages: usize) -> usize {
    page.min(pages.max(1) - 1)
}

/// Display index range `start..end` shown on `page` (clamped) under `rule`.
pub fn page_range(
    rule: Paginate,
    mode: ViewMode,
    content: Size,
    metrics: ViewMetrics,
    shown_count: usize,
    page: usize,
) -> Range<usize> {
    let cap = page_capacity(mode, content, metrics);
    let pages = page_count(rule, mode, content, metrics, shown_count);
    let clamped = clamp_page(page, pages);
    match rule {
        Paginate::Fit | Paginate::ByGroup => {
            let start = (clamped * cap).min(shown_count);
            let end = (start + cap).min(shown_count);
            start..end
        }
    }
}

/// Stored item indices shown on `page` under `rule`, composing cleanly with an
/// active inline `filter` when present.
pub fn page_items(
    rule: Paginate,
    mode: ViewMode,
    content: Size,
    metrics: ViewMetrics,
    item_count: usize,
    filter: Option<&FilterProjection>,
    page: usize,
) -> Vec<usize> {
    let shown = filter.map_or(item_count, FilterProjection::matched_count);
    let range = page_range(rule, mode, content, metrics, shown, page);
    range
        .filter_map(|pos| filter.map_or(Some(pos), |proj| proj.item_at(pos)))
        .collect()
}

/// Projection narrowing `ViewLayout` to only the items on `page`.
pub fn page_projection(
    rule: Paginate,
    mode: ViewMode,
    content: Size,
    metrics: ViewMetrics,
    item_count: usize,
    filter: Option<&FilterProjection>,
    page: usize,
) -> FilterProjection {
    let items = page_items(rule, mode, content, metrics, item_count, filter, page);
    FilterProjection::from_indices(item_count, items)
}

/// Slices a `Grouping` to the display range `range`, preserving only the
/// groups (and their items) belonging to that page.
pub fn page_grouping(grouping: &Grouping, range: Range<usize>, item_count: usize) -> Grouping {
    let mut groups = Vec::new();
    for group in grouping.groups() {
        if group.folded || group.shown() == 0 {
            continue;
        }
        let g_start = group.first();
        let g_end = g_start + group.shown();
        let start = g_start.max(range.start);
        let end = g_end.min(range.end);
        if start < end {
            let items = (start..end)
                .filter_map(|pos| grouping.item_at(pos).map(|idx| idx as u32))
                .collect();
            groups.push((group.name.clone(), items));
        }
    }
    Grouping::new(groups, item_count, |_| false)
}

/// 1-based page tab labels (`"1"`, `"2"`, ...) for `pages` tabs.
pub fn page_labels(pages: usize) -> Vec<String> {
    (1..=pages.max(1)).map(|index| index.to_string()).collect()
}

/// Number of pages under `Paginate::ByGroup` when `grouping` is active (at least
/// 1), or `None` when the space has no grouping so callers fall back to `Fit`.
pub fn group_page_count(grouping: Option<&Grouping>) -> Option<usize> {
    grouping.map(|grouped| grouped.groups().len().max(1))
}

/// Tab labels for `Paginate::ByGroup` (one label per group, falling back to
/// `"1"` if empty).
pub fn group_page_labels(grouping: &Grouping) -> Vec<String> {
    if grouping.groups().is_empty() {
        vec!["1".into()]
    } else {
        grouping
            .groups()
            .iter()
            .map(|group| group.name.clone())
            .collect()
    }
}

/// Stored item indices belonging to group `page` (clamped).
pub fn group_page_items(grouping: &Grouping, page: usize) -> Vec<usize> {
    let groups = grouping.groups();
    if groups.is_empty() {
        return Vec::new();
    }
    let clamped = clamp_page(page, groups.len());
    let group = &groups[clamped];
    (group.first()..group.first() + group.shown())
        .filter_map(|pos| grouping.item_at(pos))
        .collect()
}

/// Projection narrowing `ViewLayout` to the items in group `page`.
pub fn group_page_projection(
    grouping: &Grouping,
    item_count: usize,
    page: usize,
) -> FilterProjection {
    FilterProjection::from_indices(item_count, group_page_items(grouping, page))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::SpaceView;

    fn grid_metrics() -> ViewMetrics {
        let grid = crate::layout::GridSpec::default();
        ViewMetrics::for_view(&SpaceView::default(), grid, 1.0, 100)
    }

    #[test]
    fn defaults_and_clamping_keep_tab_settings_in_range() {
        let defaults = TabSettings::default();
        assert!(!defaults.enabled);
        assert_eq!(defaults.size, DEFAULT_TAB_SIZE);
        assert_eq!(defaults.orientation, TabOrientation::Top);
        assert_eq!(defaults.paginate, Paginate::Fit);
        assert!(defaults.is_default());

        let too_small = TabSettings {
            enabled: true,
            size: 4,
            orientation: TabOrientation::Left,
            paginate: Paginate::Fit,
        }
        .clamped();
        assert_eq!(too_small.size, TAB_SIZE_RANGE.0);
        assert!(too_small.orientation.is_vertical());

        let too_large = TabSettings {
            enabled: true,
            size: 250,
            orientation: TabOrientation::Bottom,
            paginate: Paginate::Fit,
        }
        .clamped();
        assert_eq!(too_large.size, TAB_SIZE_RANGE.1);
        assert!(!too_large.orientation.is_vertical());
    }

    #[test]
    fn serde_defaults_and_unknown_variants_load_cleanly() {
        let parsed: TabSettings = toml::from_str("").unwrap();
        assert_eq!(parsed, TabSettings::default());

        let unknown: TabSettings =
            toml::from_str("enabled = true\nsize = 40\norientation = 'future'\npaginate = 'next'")
                .unwrap();
        assert!(unknown.enabled);
        assert_eq!(unknown.size, 40);
        assert_eq!(unknown.orientation, TabOrientation::Top);
        assert_eq!(unknown.paginate, Paginate::Fit);
    }

    #[test]
    fn fit_pagination_computes_capacity_count_items_and_clamps_shrunk_pages() {
        let metrics = grid_metrics();
        // 2 columns x 2 rows = 4 items per page
        let content = Size::new(
            metrics.padding * 2 + metrics.cell.width * 2 + metrics.gap,
            metrics.padding * 2 + metrics.cell.height * 2 + metrics.gap,
        );
        assert_eq!(page_capacity(ViewMode::Icons, content, metrics), 4);
        assert_eq!(
            page_count(Paginate::Fit, ViewMode::Icons, content, metrics, 0),
            1
        );
        assert_eq!(
            page_count(Paginate::Fit, ViewMode::Icons, content, metrics, 10),
            3
        );

        assert_eq!(
            page_items(
                Paginate::Fit,
                ViewMode::Icons,
                content,
                metrics,
                10,
                None,
                0
            ),
            vec![0, 1, 2, 3]
        );
        assert_eq!(
            page_items(
                Paginate::Fit,
                ViewMode::Icons,
                content,
                metrics,
                10,
                None,
                1
            ),
            vec![4, 5, 6, 7]
        );
        assert_eq!(
            page_items(
                Paginate::Fit,
                ViewMode::Icons,
                content,
                metrics,
                10,
                None,
                2
            ),
            vec![8, 9]
        );
        // Requesting past the end clamps onto the last page.
        assert_eq!(clamp_page(5, 3), 2);
        assert_eq!(
            page_items(
                Paginate::Fit,
                ViewMode::Icons,
                content,
                metrics,
                10,
                None,
                5
            ),
            vec![8, 9]
        );
        assert_eq!(page_labels(3), vec!["1", "2", "3"]);
    }

    #[test]
    fn pagination_handles_details_header_list_flow_and_active_filter() {
        let grid = crate::layout::GridSpec::default();
        let details_view = SpaceView::default().with_mode(ViewMode::Details);
        let details_metrics = ViewMetrics::for_view(&details_view, grid, 1.0, 100);
        // Header + 2 rows fit inside content height.
        let details_content = Size::new(
            300,
            details_metrics.header + details_metrics.padding * 2 + details_metrics.cell.height * 2,
        );
        assert_eq!(
            page_capacity(ViewMode::Details, details_content, details_metrics),
            2
        );

        let list_view = SpaceView::default().with_mode(ViewMode::List);
        let list_metrics = ViewMetrics::for_view(&list_view, grid, 1.0, 100);
        let list_content = Size::new(
            list_metrics.padding * 2 + list_metrics.cell.width * 2 + list_metrics.gap,
            list_metrics.padding * 2 + list_metrics.cell.height * 3 + list_metrics.gap * 2,
        );
        assert_eq!(page_capacity(ViewMode::List, list_content, list_metrics), 6);

        let filter = FilterProjection::from_indices(6, [1, 3, 4]);
        let proj = page_projection(
            Paginate::Fit,
            ViewMode::Details,
            details_content,
            details_metrics,
            6,
            Some(&filter),
            1,
        );
        assert_eq!(proj.matched_count(), 1);
        assert_eq!(proj.item_at(0), Some(4));
    }

    #[test]
    fn page_grouping_slices_grouped_items_across_page_range() {
        let grouping = Grouping::new(
            vec![("A".into(), vec![0, 1, 2]), ("B".into(), vec![3, 4])],
            5,
            |_| false,
        );
        let page0 = page_grouping(&grouping, 0..4, 5);
        assert_eq!(page0.groups().len(), 2);
        assert_eq!(page0.groups()[0].len, 3);
        assert_eq!(page0.groups()[1].len, 1);
        assert_eq!(page0.item_at(3), Some(3));

        let page1 = page_grouping(&grouping, 4..8, 5);
        assert_eq!(page1.groups().len(), 1);
        assert_eq!(page1.groups()[0].name, "B");
        assert_eq!(page1.item_at(0), Some(4));
    }

    #[test]
    fn by_group_pagination_labels_and_clamps_by_group() {
        assert_eq!(group_page_count(None), None);
        let grouping = Grouping::new(
            vec![
                ("Docs".into(), vec![2, 0]),
                ("Images".into(), vec![3]),
                ("Other".into(), vec![1]),
            ],
            4,
            |_| false,
        );
        assert_eq!(group_page_count(Some(&grouping)), Some(3));
        assert_eq!(
            group_page_labels(&grouping),
            vec!["Docs", "Images", "Other"]
        );
        assert_eq!(group_page_items(&grouping, 0), vec![2, 0]);
        assert_eq!(group_page_items(&grouping, 1), vec![3]);
        assert_eq!(group_page_items(&grouping, 9), vec![1]);

        let proj = group_page_projection(&grouping, 4, 0);
        assert_eq!(proj.matched_count(), 2);
        assert_eq!(proj.item_at(0), Some(2));
        assert_eq!(proj.item_at(1), Some(0));

        // Falling back cleanly when no grouping is active uses Fit.
        let metrics = grid_metrics();
        let content = Size::new(
            metrics.padding * 2 + metrics.cell.width,
            metrics.padding * 2 + metrics.cell.height,
        );
        assert_eq!(
            page_count(Paginate::ByGroup, ViewMode::Icons, content, metrics, 3),
            3
        );
        assert_eq!(
            page_items(
                Paginate::ByGroup,
                ViewMode::Icons,
                content,
                metrics,
                3,
                None,
                1
            ),
            vec![1]
        );
    }
}
