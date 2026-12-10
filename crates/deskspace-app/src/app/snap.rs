//! Interactive space-to-space alignment and auto-gap snapping while moving or
//! resizing a space.

use deskspace_core::geometry::{Point, Rect};
use deskspace_core::layout::clamp_to_bounds;
use deskspace_core::{
    ResizeEdges, SnapGuides, SnapOptions, Space, SpaceId, ViewMetrics, fit_resized_rect,
    measure_guides, resize_min_size, snap_move, snap_resize,
};
use deskspace_platform::{monitor_dpi_at, scale_for, work_area_at};

use super::App;

pub(super) struct SnappedPlacement {
    pub(super) rect: Rect,
    pub(super) guides: SnapGuides,
    pub(super) bounds: Rect,
    pub(super) dpi: u32,
}

#[derive(Clone, Copy)]
pub(super) struct MonitorFrame {
    bounds: Rect,
    dpi: u32,
}

impl App {
    /// Visible rectangles of every other shown space on the desktop (skipping
    /// hidden tabs and peers in the same tab group).
    pub(super) fn other_space_rects(&self, exclude: SpaceId) -> Vec<Rect> {
        let exclude_group = self
            .config
            .desktop
            .space(exclude)
            .and_then(Space::tab)
            .map(|tab| tab.group);
        self.config
            .desktop
            .spaces()
            .iter()
            .filter(|space| {
                space.id != exclude
                    && !space.is_hidden_tab()
                    && exclude_group
                        .is_none_or(|group| space.tab().is_none_or(|t| t.group != group))
            })
            .map(|space| self.effective_visible_rect(space))
            .collect()
    }

    /// Computes monitor-DPI-scaled snap options for `id` at `point`.
    pub(super) fn snap_options_for(&self, id: SpaceId, dpi: u32, bypass: bool) -> SnapOptions {
        let scale = scale_for(dpi);
        let grid_step = if bypass {
            0
        } else {
            self.grid_for(id).scaled_with_title(scale, scale).snap
        };
        let space_snap = !bypass && self.config.window.snap_to_spaces;
        SnapOptions::for_scale(grid_step, space_snap, scale)
    }

    /// Computes the snapped placement and live guides for moving space `id`
    /// held at offset `grab` to pointer `point`.
    pub(super) fn snap_drag_space(
        &self,
        id: SpaceId,
        grab: Point,
        point: Point,
        bypass: bool,
    ) -> Option<SnappedPlacement> {
        let monitor = MonitorFrame {
            bounds: work_area_at(point),
            dpi: monitor_dpi_at(point),
        };
        self.snap_drag_space_in(id, grab, point, bypass, monitor)
    }

    pub(super) fn snap_drag_space_in(
        &self,
        id: SpaceId,
        grab: Point,
        point: Point,
        bypass: bool,
        monitor: MonitorFrame,
    ) -> Option<SnappedPlacement> {
        let space = self.config.desktop.space(id)?;
        let visible = self.effective_visible_rect(space);
        let stored = space.rect();
        let pill_dx = visible.x - stored.x;
        let pill_dy = visible.y - stored.y;
        let raw_visible = Rect::new(
            point.x - grab.x + pill_dx,
            point.y - grab.y + pill_dy,
            visible.width,
            visible.height,
        );
        if bypass {
            let rect = clamp_to_bounds(
                Rect::from_point_size(
                    Point::new(point.x - grab.x, point.y - grab.y),
                    stored.size(),
                ),
                monitor.bounds,
            );
            return Some(SnappedPlacement {
                rect,
                guides: SnapGuides::default(),
                bounds: monitor.bounds,
                dpi: monitor.dpi,
            });
        }

        let others = self.other_space_rects(id);
        let opts = self.snap_options_for(id, monitor.dpi, false);
        let result = snap_move(raw_visible, &others, monitor.bounds, opts);
        let rect = clamp_to_bounds(
            Rect::from_point_size(
                Point::new(result.rect.x - pill_dx, result.rect.y - pill_dy),
                stored.size(),
            ),
            monitor.bounds,
        );
        Some(SnappedPlacement {
            rect,
            guides: result.guides,
            bounds: monitor.bounds,
            dpi: monitor.dpi,
        })
    }

    /// Computes the snapped placement and live guides for resizing space `id`
    /// along `edges` to `to`.
    pub(super) fn snap_resize_space(
        &self,
        id: SpaceId,
        edges: ResizeEdges,
        to: Point,
        metrics: ViewMetrics,
        bypass: bool,
    ) -> Option<SnappedPlacement> {
        let monitor = MonitorFrame {
            bounds: work_area_at(to),
            dpi: monitor_dpi_at(to),
        };
        self.snap_resize_space_in(id, edges, to, metrics, bypass, monitor)
    }

    pub(super) fn snap_resize_space_in(
        &self,
        id: SpaceId,
        edges: ResizeEdges,
        to: Point,
        metrics: ViewMetrics,
        bypass: bool,
        monitor: MonitorFrame,
    ) -> Option<SnappedPlacement> {
        let space = self.config.desktop.space(id)?;
        let layout = self.layout_for(id);
        let min = resize_min_size(space, metrics, layout);
        if bypass {
            let rect = deskspace_core::layout::resize_rect(
                space.rect(),
                edges,
                to,
                min,
                0,
                monitor.bounds,
            );
            return Some(SnappedPlacement {
                rect,
                guides: SnapGuides::default(),
                bounds: monitor.bounds,
                dpi: monitor.dpi,
            });
        }

        let others = self.other_space_rects(id);
        let opts = self.snap_options_for(id, monitor.dpi, false);
        let result = snap_resize(space.rect(), edges, to, min, &others, monitor.bounds, opts);
        let (rect, guides) = if layout.fit_to_grid {
            let fitted = fit_resized_rect(space, result.rect, edges, metrics, monitor.bounds);
            let guides = measure_guides(
                fitted,
                &others,
                monitor.bounds,
                result.auto_gap,
                opts.max_measure_gap,
            );
            (fitted, guides)
        } else {
            (result.rect, result.guides)
        };
        Some(SnappedPlacement {
            rect,
            guides,
            bounds: monitor.bounds,
            dpi: monitor.dpi,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use deskspace_config::{Config, ConfigStore};
    use deskspace_core::{Command, Desktop, GroupId, GuideAxis, SpaceIcon, SpaceView};

    const BOUNDS: Rect = Rect::new(0, 0, 1920, 1040);

    fn app_with_spaces(rects: &[Rect]) -> (App, Vec<SpaceId>) {
        let mut config = Config::new();
        let mut ids = Vec::new();
        for (i, &rect) in rects.iter().enumerate() {
            let id = config.desktop.next_space_id();
            config.desktop.apply(
                Command::CreateSpace {
                    title: format!("Space {}", i + 1),
                    at: rect.origin(),
                    size: rect.size(),
                    locked: false,
                    icon: SpaceIcon::None,
                    view: SpaceView::default(),
                },
                BOUNDS,
            );
            config.desktop.apply(
                Command::PlaceSpace {
                    id,
                    rect,
                    resized: false,
                },
                BOUNDS,
            );
            ids.push(id);
        }
        let app = App::new(
            config,
            ConfigStore::with_path("C:/nowhere/deskspace.toml"),
            false,
            false,
        );
        (app, ids)
    }

    #[test]
    fn drag_snap_aligns_edges_and_auto_matches_existing_gutter() {
        // Spaces 1 and 2 establish a 20 px gutter; Space 3 starts elsewhere.
        let (app, ids) = app_with_spaces(&[
            Rect::new(100, 100, 200, 160),
            Rect::new(320, 100, 200, 160),
            Rect::new(600, 400, 220, 160),
        ]);
        let monitor = MonitorFrame {
            bounds: BOUNDS,
            dpi: 96,
        };
        // Grab at origin (0,0) and drag Space 3 near (540, 100) -> 520 + 20 = 540, y = 100.
        let snapped = app
            .snap_drag_space_in(ids[2], Point::ZERO, Point::new(545, 104), false, monitor)
            .unwrap();
        assert_eq!(snapped.rect, Rect::new(540, 100, 220, 160));
        assert!(
            snapped
                .guides
                .gaps
                .iter()
                .any(|g| g.axis == GuideAxis::Horizontal && g.pixels == 20 && g.equal_to_others)
        );

        // Bypass ignores grid and sibling snapping completely.
        let bypassed = app
            .snap_drag_space_in(ids[2], Point::ZERO, Point::new(545, 104), true, monitor)
            .unwrap();
        assert_eq!(bypassed.rect, Rect::new(545, 104, 220, 160));
        assert!(bypassed.guides.is_empty());
    }

    #[test]
    fn other_space_rects_skips_hidden_tabs_and_uses_visible_rect_for_folded_spaces() {
        let (mut app, ids) = app_with_spaces(&[
            Rect::new(100, 100, 200, 200),
            Rect::new(400, 100, 200, 200),
            Rect::new(700, 100, 200, 200),
        ]);
        app.config
            .desktop
            .apply(Command::ToggleFold { id: ids[0] }, BOUNDS);
        app.config.desktop.apply(
            Command::MergeSpaces {
                source: ids[1],
                target: ids[2],
                index: 1,
            },
            BOUNDS,
        );

        let visible_folded = app.config.desktop.space(ids[0]).unwrap().visible_rect();
        assert!(visible_folded.height < 200);
        // Dragging ids[2] sees folded visible_rect of ids[0], skips hidden peer ids[1].
        let others = app.other_space_rects(ids[2]);
        assert_eq!(others, vec![visible_folded]);
        assert_eq!(
            app.config
                .desktop
                .space(ids[2])
                .unwrap()
                .tab()
                .map(|t| t.group),
            Some(GroupId(1))
        );
        let _ = Desktop::default();
    }

    #[test]
    fn resize_snap_matches_sibling_width_when_fit_to_grid_is_off() {
        let (mut app, ids) =
            app_with_spaces(&[Rect::new(100, 100, 240, 180), Rect::new(100, 320, 180, 160)]);
        app.config.desktop.layout.fit_to_grid = false;
        let metrics = app.metrics_of(ids[1]);
        let monitor = MonitorFrame {
            bounds: BOUNDS,
            dpi: 96,
        };
        let snapped = app
            .snap_resize_space_in(
                ids[1],
                ResizeEdges {
                    left: false,
                    right: true,
                    top: false,
                    bottom: false,
                },
                Point::new(344, 400),
                metrics,
                false,
                monitor,
            )
            .unwrap();
        assert_eq!(snapped.rect.width, 240);
        assert!(
            snapped
                .guides
                .alignments
                .iter()
                .any(|a| a.axis == GuideAxis::Vertical && a.position == 340)
        );

        // Bypass allows non-grid arbitrary width cleanly.
        let free = app
            .snap_resize_space_in(
                ids[1],
                ResizeEdges {
                    left: false,
                    right: true,
                    top: false,
                    bottom: false,
                },
                Point::new(345, 400),
                metrics,
                true,
                monitor,
            )
            .unwrap();
        assert_eq!(free.rect.width, 245);
        assert!(free.guides.is_empty());
    }
}
