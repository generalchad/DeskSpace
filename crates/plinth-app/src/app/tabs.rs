//! `App` per-space tab pagination and strip interaction (D45).

use std::sync::Arc;

use plinth_core::geometry::Point;
use plinth_core::grouping::Grouping;
use plinth_core::{
    Command, FilterProjection, Paginate, ResizeEdges, SpaceId, clamp_page, group_page_count,
    group_page_labels, group_page_projection, page_count, page_grouping, page_labels,
    page_projection, page_range,
};
use plinth_platform::{TabStripVisual, Ui, space_dpi, work_area_at};

use super::{App, RESIZE_BORDER, Surface, WHEEL_DELTA};

/// Resolved pagination state for one tabbed space on its current page.
pub(super) struct SpacePageInfo {
    pub(super) page_count: usize,
    pub(super) current_page: usize,
    pub(super) labels: Vec<String>,
    pub(super) projection: Arc<FilterProjection>,
    pub(super) grouping: Option<Arc<Grouping>>,
    pub(super) is_fit: bool,
}

impl App {
    /// Returns pagination details for space `id`, or `None` when tabs are off.
    pub(super) fn space_page_info(&self, id: SpaceId) -> Option<SpacePageInfo> {
        let space = self.config.desktop.space(id)?;
        let tabs = space.tabs();
        if !tabs.enabled {
            return None;
        }
        let content = self.space_content_rect(space).size();
        let metrics = self.metrics_of(id);
        let mode = space.view().mode;
        let base_filter = self.filter.projection(id);
        let base_grouping = self.shown_grouping(space);
        if tabs.paginate == Paginate::ByGroup
            && space.view().group.is_some()
            && let Some(grouping) = base_grouping
        {
            let pages = group_page_count(Some(&grouping)).unwrap_or(1);
            let current_page = clamp_page(space.current_page(), pages);
            let labels = group_page_labels(&grouping);
            let projection = Arc::new(group_page_projection(
                &grouping,
                space.items().len(),
                current_page,
            ));
            return Some(SpacePageInfo {
                page_count: pages,
                current_page,
                labels,
                projection,
                grouping: None,
                is_fit: false,
            });
        }
        let shown = base_grouping.as_ref().map_or_else(
            || {
                base_filter
                    .as_ref()
                    .map_or(space.items().len(), |proj| proj.matched_count())
            },
            |grouping| grouping.shown(),
        );
        let pages = page_count(tabs.paginate, mode, content, metrics, shown);
        let current_page = clamp_page(space.current_page(), pages);
        let (projection, grouping) = if let Some(grouping) = base_grouping {
            let range = page_range(tabs.paginate, mode, content, metrics, shown, current_page);
            let paged_grouping =
                Arc::new(page_grouping(&grouping, range.clone(), space.items().len()));
            let indices: Vec<usize> = range.filter_map(|pos| grouping.item_at(pos)).collect();
            let proj = Arc::new(FilterProjection::from_indices(space.items().len(), indices));
            (proj, Some(paged_grouping))
        } else {
            let proj = Arc::new(page_projection(
                tabs.paginate,
                mode,
                content,
                metrics,
                space.items().len(),
                base_filter.as_deref(),
                current_page,
            ));
            (proj, None)
        };
        Some(SpacePageInfo {
            page_count: pages,
            current_page,
            labels: page_labels(pages),
            projection,
            grouping,
            is_fit: true,
        })
    }

    /// Window-local tab strip visual for `id`, or `None` when tabs are off.
    pub(super) fn tab_strip_for(&self, id: SpaceId) -> Option<TabStripVisual> {
        let space = self.config.desktop.space(id)?;
        let info = self.space_page_info(id)?;
        let hovered = self
            .pointer
            .tab_hover
            .filter(|(owner, _)| *owner == id)
            .map(|(_, index)| index);
        crate::scene::tab_strip_visual(
            space,
            self.is_effectively_folded(id),
            &info.labels,
            info.current_page,
            hovered,
            space_dpi(id.0),
        )
    }

    /// Hit-tests `point` (desktop coordinates) against `id`'s tab strip,
    /// yielding to any resize border underneath.
    pub(super) fn tab_at_point(&self, id: SpaceId, point: Point) -> Option<usize> {
        let space = self.config.desktop.space(id)?;
        if !space.tabs().enabled
            || (!self.is_effectively_folded(id)
                && space.resize_edges_at(point, RESIZE_BORDER) != ResizeEdges::NONE)
        {
            return None;
        }
        let info = self.space_page_info(id)?;
        crate::scene::tab_at(
            space,
            self.is_effectively_folded(id),
            info.page_count,
            point,
            space_dpi(id.0),
        )
    }

    /// Clamps `space.current_page` back into bounds when items or geometry shrink
    /// the page count.
    pub(super) fn clamp_space_page_to_fit(&mut self, ui: &mut Ui, id: SpaceId) {
        let Some(info) = self.space_page_info(id) else {
            return;
        };
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        if space.current_page() != info.current_page {
            let bounds = work_area_at(space.rect().center());
            self.config.desktop.apply(
                Command::SetSpacePage {
                    id,
                    page: info.current_page,
                },
                bounds,
            );
            self.schedule_save(ui);
        }
    }

    /// Updates `space.current_page` (clamped), resets per-page scroll offsets,
    /// and prunes off-page selection without driving `Ui`.
    pub(super) fn apply_space_page(&mut self, id: SpaceId, page: usize) -> bool {
        let Some(info) = self.space_page_info(id) else {
            return false;
        };
        let target = clamp_page(page, info.page_count);
        let Some(space) = self.config.desktop.space(id) else {
            return false;
        };
        if space.current_page() == target {
            return false;
        }
        let bounds = work_area_at(space.rect().center());
        self.config
            .desktop
            .apply(Command::SetSpacePage { id, page: target }, bounds);
        self.view_cache.set_scroll(id, 0);
        self.view_cache.set_scroll_x(id, 0);
        self.prune_off_page_selection(id);
        true
    }

    /// Switches space `id` to `page` (clamped), resets per-page scroll offsets,
    /// drops selection items that are no longer on the active page, and saves.
    pub(super) fn set_space_page(&mut self, ui: &mut Ui, id: SpaceId, page: usize) {
        if self.apply_space_page(id, page) {
            self.schedule_save(ui);
            self.refresh_space(ui, id);
        }
    }

    /// Drops selected/focused/checked items that are not shown on `id`'s active
    /// page so subsequent keyboard actions only touch visible items.
    fn prune_off_page_selection(&mut self, id: SpaceId) {
        if self.selection.surface != Some(Surface::Space(id)) {
            return;
        }
        let Some(info) = self.space_page_info(id) else {
            return;
        };
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        let visible = |item_id| {
            space
                .items()
                .iter()
                .position(|item| item.id == item_id)
                .is_some_and(|index| info.projection.contains(index))
        };
        self.selection.items.retain(|item_id| visible(*item_id));
        if let Some(focused) = self.selection.focused
            && !visible(focused)
        {
            self.selection.focused = self.selection.items.last().copied();
        }
        self.selection.checked.retain(|item_id| visible(*item_id));
    }

    /// Steps space `id` forward (`+1`) or backward (`-1`) by `delta` pages.
    pub(super) fn step_space_page_state(&mut self, id: SpaceId, delta: isize) -> bool {
        let Some(info) = self.space_page_info(id) else {
            return false;
        };
        let next = if delta < 0 {
            info.current_page.saturating_sub((-delta) as usize)
        } else {
            info.current_page
                .saturating_add(delta as usize)
                .min(info.page_count.saturating_sub(1))
        };
        self.apply_space_page(id, next)
    }

    /// Steps space `id` forward (`+1`) or backward (`-1`) by one page.
    pub(super) fn step_space_page(&mut self, ui: &mut Ui, id: SpaceId, delta: isize) -> bool {
        if !self.step_space_page_state(id, delta) {
            return false;
        }
        self.schedule_save(ui);
        self.refresh_space(ui, id);
        true
    }

    /// Press handler in `SPACE_PRESS_TARGETS`: switches pages when clicking a
    /// tab button on `id`'s tab strip.
    pub(super) fn tab_clicked(&mut self, ui: &mut Ui, id: SpaceId, point: Point) -> bool {
        let Some(page) = self.tab_at_point(id, point) else {
            return false;
        };
        if let Some(previous) = self.selection.enter(Surface::Space(id)) {
            self.refresh_surface(ui, previous);
        }
        self.set_space_page(ui, id, page);
        true
    }

    /// Returns the page delta if vertical wheel at desktop `point` should
    /// switch pages rather than scroll.
    fn vertical_wheel_page_delta(&self, id: SpaceId, point: Point, delta: i32) -> Option<isize> {
        if delta == 0 {
            return None;
        }
        let space = self.config.desktop.space(id)?;
        if !space.tabs().enabled {
            return None;
        }
        let on_strip = space
            .tab_strip_rect()
            .is_some_and(|strip| strip.contains(point));
        let non_scrolling_fit = self.space_page_info(id).is_some_and(|info| {
            info.is_fit
                && info.page_count > 1
                && self.view_layout(id).is_some_and(|layout| {
                    layout.max_scroll(self.space_content_rect(space).size()) == 0
                })
        });
        if on_strip || non_scrolling_fit {
            let steps = (delta.abs() / WHEEL_DELTA).max(1) as isize;
            Some(if delta > 0 { -steps } else { steps })
        } else {
            None
        }
    }

    /// Handles vertical mouse wheel on space `id`: switches pages when the
    /// pointer is over the tab strip or when the space uses a non-scrolling
    /// `Fit` page; otherwise scrolls items normally.
    pub(super) fn on_space_vertical_wheel(
        &mut self,
        ui: &mut Ui,
        id: SpaceId,
        point: Point,
        delta: i32,
    ) {
        if let Some(dir) = self.vertical_wheel_page_delta(id, point, delta) {
            self.step_space_page(ui, id, dir);
            return;
        }
        self.scroll_by(ui, id, point, delta);
    }
}

#[cfg(test)]
mod tests {
    use plinth_config::{Config, ConfigStore};
    use plinth_core::geometry::Rect;
    use plinth_core::{TabOrientation, TabSettings};

    use crate::fixtures::{add_item, apply, create_space};

    use super::*;

    fn tabbed_app(count: usize, orientation: TabOrientation) -> (App, SpaceId) {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = create_space(&mut app.config.desktop, "Tabs", Rect::new(0, 0, 260, 260));
        apply(&mut app.config.desktop, Command::KeepSize { id });
        for n in 0..count {
            add_item(
                &mut app.config.desktop,
                id,
                &format!("C:/missing/file{n}.txt"),
            );
        }
        apply(
            &mut app.config.desktop,
            Command::SetSpaceTabs {
                id,
                tabs: TabSettings {
                    enabled: true,
                    size: 28,
                    orientation,
                    ..TabSettings::default()
                },
            },
        );
        (app, id)
    }

    #[test]
    fn clicking_a_tab_switches_page_and_updates_shown_items_and_selection() {
        let (mut app, id) = tabbed_app(10, TabOrientation::Top);
        let info = app.space_page_info(id).unwrap();
        assert!(info.page_count > 1);
        let page0_items = app.surface_shown_items(Surface::Space(id));
        let first_item = page0_items[0].id;
        app.selection
            .select_items(Surface::Space(id), vec![first_item]);

        let strip_visual = app.tab_strip_for(id).unwrap();
        assert_eq!(strip_visual.tabs.len(), info.page_count);
        let tab2_center = strip_visual.tabs[1].rect.center();
        let hit_page = app.tab_at_point(id, tab2_center).unwrap();
        assert_eq!(hit_page, 1);
        assert!(app.apply_space_page(id, hit_page));

        assert_eq!(app.config.desktop.space(id).unwrap().current_page(), 1);
        assert!(
            app.selection.items.is_empty(),
            "off-page selection is pruned when switching tabs"
        );
        let page1_items = app.surface_shown_items(Surface::Space(id));
        assert_ne!(page1_items[0].id, first_item);
        assert_eq!(
            app.surface_cells(Surface::Space(id)).len(),
            page1_items.len()
        );
    }

    #[test]
    fn wheel_on_strip_or_fit_body_switches_pages() {
        let (mut app, id) = tabbed_app(10, TabOrientation::Bottom);
        let space = app.config.desktop.space(id).unwrap().clone();
        let strip_pt = space.tab_strip_rect().unwrap().center();
        let body_pt = space.content_rect().center();

        let dir = app
            .vertical_wheel_page_delta(id, strip_pt, -WHEEL_DELTA)
            .unwrap();
        assert!(app.step_space_page_state(id, dir));
        assert_eq!(app.config.desktop.space(id).unwrap().current_page(), 1);

        let dir = app
            .vertical_wheel_page_delta(id, body_pt, WHEEL_DELTA)
            .unwrap();
        assert!(app.step_space_page_state(id, dir));
        assert_eq!(app.config.desktop.space(id).unwrap().current_page(), 0);
    }

    #[test]
    fn left_tab_strip_shifts_content_and_filter_bar_without_overlap() {
        let (mut app, id) = tabbed_app(4, TabOrientation::Left);
        let (strip, content) = {
            let space = app.config.desktop.space(id).unwrap();
            let strip = space.tab_strip_rect().unwrap();
            let content = space.content_rect();
            assert_eq!(content.x, strip.right());
            (strip, space.rect().origin())
        };

        app.open_filter_state(id);
        let space = app.config.desktop.space(id).unwrap();
        let filter_rect = app.filter_bar_layout_for(id).unwrap().rect;
        assert!(filter_rect.bottom() <= space.title_height);
        assert!(!filter_rect.intersects(Rect::new(
            strip.x - content.x,
            strip.y - content.y,
            strip.width,
            strip.height,
        )));
    }

    #[test]
    fn by_group_pagination_names_tabs_after_groups_and_scrolls_overflowing_body() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = create_space(
            &mut app.config.desktop,
            "Grouped",
            Rect::new(0, 0, 260, 180),
        );
        apply(&mut app.config.desktop, Command::KeepSize { id });
        for name in [
            "apple.txt",
            "apricot.txt",
            "avocado.txt",
            "acorn.txt",
            "zebra.txt",
        ] {
            add_item(&mut app.config.desktop, id, &format!("C:/missing/{name}"));
        }
        apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: plinth_core::SpaceView {
                    group: Some(plinth_core::GroupBy {
                        key: plinth_core::SortKey::Name,
                        descending: false,
                    }),
                    ..plinth_core::SpaceView::default().with_mode(plinth_core::ViewMode::Details)
                },
            },
        );
        apply(
            &mut app.config.desktop,
            Command::SetSpaceTabs {
                id,
                tabs: TabSettings {
                    enabled: true,
                    size: 28,
                    orientation: TabOrientation::Top,
                    paginate: Paginate::ByGroup,
                },
            },
        );
        app.sync_grouping(id);

        let info = app.space_page_info(id).unwrap();
        assert_eq!(info.labels, vec!["A - H", "Q - Z"]);
        assert!(!info.is_fit);
        assert_eq!(app.surface_shown_items(Surface::Space(id)).len(), 4);

        let space = app.config.desktop.space(id).unwrap().clone();
        assert_eq!(
            app.vertical_wheel_page_delta(id, space.content_rect().center(), -WHEEL_DELTA),
            None,
            "ByGroup body wheel scrolls items instead of switching tabs"
        );
        assert_eq!(
            app.vertical_wheel_page_delta(
                id,
                space.tab_strip_rect().unwrap().center(),
                -WHEEL_DELTA
            ),
            Some(1),
            "strip wheel still switches tabs under ByGroup"
        );

        assert!(app.apply_space_page(id, 1));
        let page1_items = app.surface_shown_items(Surface::Space(id));
        assert_eq!(page1_items.len(), 1);
        assert!(page1_items[0].path.ends_with("zebra.txt"));

        // Ungrouping falls back to Fit and clamps current_page cleanly.
        apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: plinth_core::SpaceView::default().with_mode(plinth_core::ViewMode::Details),
            },
        );
        app.sync_grouping(id);
        let fallback = app.space_page_info(id).unwrap();
        assert!(fallback.is_fit);
        assert_eq!(fallback.labels[0], "1");
    }
}
