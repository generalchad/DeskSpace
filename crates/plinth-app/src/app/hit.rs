//! `App` hit-testing: the `surface_*` accessors and item lookup.

use std::collections::HashMap;
use std::path::PathBuf;

use plinth_core::geometry::{Point, Rect};
use plinth_core::layout::GridSpec;
use plinth_core::{Item, ItemId, Palette, Space, SpaceId, Theme, ViewLayout};
use plinth_platform::{
    CheckBoxAnchor, CheckBoxMode, ItemLayout, ItemMetrics, item_check_box_hit, layer_dpi,
    virtual_desktop_rect,
};

use super::{App, Surface};
use crate::storage::path_key;

/// Clip before scrolling. Otherwise a row above or below the viewport can
/// take a click on the title bar, fixed column header or status bar.
pub(super) fn space_item_at(
    space: &Space,
    content: Rect,
    layout: &ViewLayout,
    scroll: i32,
    point: Point,
) -> Option<ItemId> {
    if !content.contains(point) || point.y < content.y + layout.header_height() {
        return None;
    }
    let local = Point::new(point.x - content.x, point.y - content.y);
    let index = layout.index_at(layout.layout_point(local, scroll))?;
    space.items().get(index).map(|item| item.id)
}

impl App {
    /// The space's scroll offset, clamped to its current content.
    pub(super) fn scroll_of(&self, id: SpaceId) -> i32 {
        let max = self
            .config
            .desktop
            .space(id)
            .and_then(|space| {
                self.view_layout(id)
                    .map(|layout| layout.max_scroll(self.space_content_rect(space).size()))
            })
            .unwrap_or(0);
        self.view_cache.scroll_of(id).clamp(0, max)
    }

    /// The items a surface shows, in display order: a grouped space's folded
    /// groups are left out, since nothing may select them (D18).
    pub(super) fn surface_shown_items(&self, surface: Surface) -> Vec<&Item> {
        let items = self.surface_items(surface);
        let Surface::Space(id) = surface else {
            return items.iter().collect();
        };
        let Some(layout) = self.view_layout(id) else {
            return items.iter().collect();
        };
        layout
            .shown()
            .filter_map(|index| items.get(index))
            .collect()
    }

    /// A surface's items, in model order.
    pub(super) fn surface_items(&self, surface: Surface) -> &[Item] {
        match surface {
            Surface::Space(id) => self
                .config
                .desktop
                .space(id)
                .map_or(&[][..], |space| space.items()),
            Surface::Desktop => self.config.desktop.layer().items(),
        }
    }

    /// The item with `id` on `surface`, when it is there.
    pub(super) fn surface_item(&self, surface: Surface, id: ItemId) -> Option<&Item> {
        self.surface_items(surface)
            .iter()
            .find(|item| item.id == id)
    }

    /// The content-area origin of a surface in desktop coordinates: a space's
    /// content area, or the virtual-desktop origin for the layer, whose item
    /// positions are already absolute.
    pub(super) fn surface_content_origin(&self, surface: Surface) -> Point {
        match surface {
            Surface::Space(id) => self
                .config
                .desktop
                .space(id)
                .map_or(Point::ZERO, |space| self.space_content_rect(space).origin()),
            Surface::Desktop => Point::ZERO,
        }
    }

    /// The rect a surface's window occupies on screen.
    pub(super) fn surface_window_rect(&self, surface: Surface) -> Option<Rect> {
        match surface {
            Surface::Space(id) => self
                .config
                .desktop
                .space(id)
                .map(|space| self.effective_visible_rect(space)),
            Surface::Desktop => Some(virtual_desktop_rect()),
        }
    }

    /// The area a rubber-band selection clamps to, in desktop coordinates.
    pub(super) fn surface_content(&self, surface: Surface) -> Option<Rect> {
        match surface {
            Surface::Space(id) => self
                .config
                .desktop
                .space(id)
                .map(|space| self.space_content_rect(space)),
            Surface::Desktop => Some(virtual_desktop_rect()),
        }
    }

    /// A surface's scroll offset; the layer never scrolls.
    pub(super) fn surface_scroll(&self, surface: Surface) -> i32 {
        match surface {
            Surface::Space(id) => self.scroll_of(id),
            Surface::Desktop => 0,
        }
    }

    /// The scaled grid a surface lays out on.
    pub(super) fn surface_layout(&self, surface: Surface) -> GridSpec {
        match surface {
            Surface::Space(id) => self.layout_for(id),
            Surface::Desktop => self.layer_layout(),
        }
    }

    /// Scaled icon, label, and check-box sizes for a surface.
    pub(super) fn surface_metrics(&self, surface: Surface) -> ItemMetrics {
        match surface {
            Surface::Space(id) => self.metrics_for(id),
            Surface::Desktop => ItemMetrics {
                check_box_anchor: CheckBoxAnchor::Icon,
                ..ItemMetrics::for_scale(self.icon_scale(&self.config.theme))
                    .on_display(layer_dpi())
                    .with_label_font_size(self.item_label_font_size())
            },
        }
    }

    /// The theme a surface is drawn with: a space's own look while customized,
    /// else the global theme.
    pub(super) fn surface_theme(&self, surface: Surface) -> &Theme {
        match surface {
            Surface::Space(id) => self.theme_for(id),
            Surface::Desktop => &self.config.theme,
        }
    }

    /// The concrete colors for a surface, with the Windows accent when asked.
    pub(super) fn surface_palette(&self, surface: Surface) -> Palette {
        self.surface_theme(surface)
            .palette_with_accent(self.system.dark(), self.system.accent())
    }

    /// Whether a surface mirrors Explorer's display settings.
    pub(super) fn surface_match_explorer(&self, surface: Surface) -> bool {
        self.surface_theme(surface).match_explorer()
    }

    /// How a surface shows item check boxes, honoring its `match_explorer`.
    pub(super) fn surface_check_box_mode(&self, surface: Surface) -> CheckBoxMode {
        if self.surface_match_explorer(surface) {
            self.system.shell().check_boxes
        } else {
            CheckBoxMode::Hidden
        }
    }

    /// The rect of an item's cell on `surface`, in desktop coordinates.
    pub(super) fn surface_cell(&self, surface: Surface, item: &Item) -> Rect {
        let origin = self.surface_content_origin(surface);
        match surface {
            Surface::Space(id) => {
                let Some(space) = self.config.desktop.space(id) else {
                    return Rect::ZERO;
                };
                let Some(index) = space.items().iter().position(|entry| entry.id == item.id) else {
                    return Rect::ZERO;
                };
                let Some(layout) = self.view_layout(id) else {
                    return Rect::ZERO;
                };
                let scroll = self.scroll_of(id);
                let cell = layout.scrolled(index, scroll);
                Rect::new(
                    origin.x + cell.x,
                    origin.y + cell.y,
                    cell.width,
                    cell.height,
                )
            }
            Surface::Desktop => {
                let cell = self.surface_layout(surface).cell();
                Rect::new(
                    origin.x + item.position.x,
                    origin.y + item.position.y,
                    cell.width,
                    cell.height,
                )
            }
        }
    }

    /// Every item's cell on `surface`, in desktop coordinates.
    pub(super) fn surface_cells(&self, surface: Surface) -> Vec<(ItemId, Rect)> {
        let origin = self.surface_content_origin(surface);
        match surface {
            Surface::Space(id) => {
                let Some(space) = self.config.desktop.space(id) else {
                    return Vec::new();
                };
                let Some(layout) = self.view_layout(id) else {
                    return Vec::new();
                };
                let scroll = self.scroll_of(id);
                layout
                    .shown()
                    .filter_map(|index| Some((index, space.items().get(index)?)))
                    .map(|(index, item)| {
                        let cell = layout.scrolled(index, scroll);
                        (
                            item.id,
                            Rect::new(
                                origin.x + cell.x,
                                origin.y + cell.y,
                                cell.width,
                                cell.height,
                            ),
                        )
                    })
                    .collect()
            }
            Surface::Desktop => {
                let cell = self.surface_layout(surface).cell();
                self.surface_items(surface)
                    .iter()
                    .map(|item| {
                        (
                            item.id,
                            Rect::new(
                                origin.x + item.position.x,
                                origin.y + item.position.y,
                                cell.width,
                                cell.height,
                            ),
                        )
                    })
                    .collect()
            }
        }
    }

    pub(super) fn scroll_bar_at(
        &self,
        surface: Surface,
        point: Point,
    ) -> Option<crate::scene::ScrollBar> {
        let Surface::Space(id) = surface else {
            return None;
        };
        self.view_cache.scroll_bars.get(&id)?.at(point)
    }

    /// The item whose cell contains `point` (desktop coordinates).
    pub(super) fn surface_item_at(&self, surface: Surface, point: Point) -> Option<ItemId> {
        if self.scroll_bar_at(surface, point).is_some() {
            return None;
        }
        match surface {
            Surface::Space(id) => {
                let space = self.config.desktop.space(id)?;
                let layout = self.view_layout(id)?;
                let content = self.space_content_rect(space);
                space_item_at(space, content, &layout, self.scroll_of(id), point)
            }
            Surface::Desktop => {
                let cell = self.surface_layout(surface).cell();
                self.config.desktop.layer().item_at(point, cell)
            }
        }
    }

    /// How a surface's cells place their icon and label.
    pub(super) fn surface_item_layout(&self, surface: Surface) -> ItemLayout {
        match surface {
            Surface::Space(id) => self
                .config
                .desktop
                .space(id)
                .map_or(ItemLayout::Grid, |space| {
                    crate::scene::item_layout(space.view().mode)
                }),
            Surface::Desktop => ItemLayout::Grid,
        }
    }

    /// The item whose Explorer-style check box contains `point`, when check
    /// boxes are shown. `point` is in desktop coordinates.
    pub(super) fn checkbox_at(&self, surface: Surface, point: Point) -> Option<ItemId> {
        if self.surface_check_box_mode(surface) == CheckBoxMode::Hidden {
            return None;
        }
        let item = self.surface_item_at(surface, point)?;
        let entry = self.surface_item(surface, item)?;
        let cell = self.surface_cell(surface, entry);
        // A Details row's box moves with Name's column as it scrolls sideways.
        let details = match surface {
            Surface::Space(id) => self.details_header(id),
            Surface::Desktop => None,
        };
        let cell = details.map_or(cell, |details| details.row_contents(cell));
        item_check_box_hit(
            cell,
            self.surface_metrics(surface),
            self.surface_item_layout(surface),
        )
        .contains(point)
        .then_some(item)
    }

    /// The file each item Plinth owns is keyed by (`path_key`), so a batch
    /// of paths can be looked up at once, comparing identity rather than the
    /// literal string. A lens's items belong to its folder, so they are left
    /// out: to any other space, a lens's file is an ordinary file.
    pub(super) fn item_index(&self) -> HashMap<PathBuf, ItemId> {
        self.config
            .desktop
            .spaces()
            .iter()
            .filter(|space| !space.is_lens())
            .flat_map(Space::items)
            .map(|item| (path_key(&item.path), item.id))
            .collect()
    }

    /// Whether `point` (desktop coordinates) is still over the surface's own
    /// content, as opposed to another window such as a space on top of the
    /// desktop layer.
    pub(super) fn surface_contains(&self, surface: Surface, point: Point) -> bool {
        match surface {
            Surface::Space(id) => self
                .config
                .desktop
                .space(id)
                .is_some_and(|space| self.effective_visible_rect(space).contains(point)),
            Surface::Desktop => self.config.desktop.space_at(point).is_none(),
        }
    }

    /// The path of each of `ids` on `surface` and the top-left of its cell in
    /// desktop coordinates, where it is drawn now (off the visible area when
    /// scrolled out), in `ids` order.
    pub(super) fn item_cells(&self, surface: Surface, ids: &[ItemId]) -> Vec<(PathBuf, Point)> {
        ids.iter()
            .filter_map(|id| {
                let item = self.surface_item(surface, *id)?;
                let cell = self.surface_cell(surface, item);
                Some((item.path.clone(), Point::new(cell.x, cell.y)))
            })
            .collect()
    }

    pub(super) fn space_center(&self, id: SpaceId) -> Point {
        self.config
            .desktop
            .space(id)
            .map_or(Point::ZERO, |space| space.rect().center())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::fixtures;

    use plinth_config::{Config, ConfigStore};
    use plinth_core::Command;
    use plinth_core::item::ItemKind;
    use plinth_core::source::FolderEntry;
    use plinth_platform::ShellDisplay;

    #[test]
    fn the_item_index_skips_lens_items() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let desktop = &mut app.config.desktop;
        let lens = fixtures::create_lens(desktop, "L", Rect::new(0, 0, 240, 120), "C:/x");
        let entry = FolderEntry {
            path: "C:/x/a.txt".into(),
            label: String::new(),
            kind: ItemKind::Other,
            size: None,
            modified: None,
            created: None,
            hidden: false,
            cloud_status: Default::default(),
        };
        fixtures::sync_lens(desktop, lens, vec![entry]);
        let key = path_key(Path::new("C:/x/a.txt"));
        assert_eq!(app.item_index().get(&key), None, "only the lens lists it");

        let desktop = &mut app.config.desktop;
        let space = fixtures::create_space(desktop, "S", Rect::new(300, 0, 240, 120));
        let item = fixtures::add_item(desktop, space, "C:/x/a.txt");
        assert_eq!(app.item_index().get(&key), Some(&item));
    }

    #[test]
    fn checkbox_hit_test_matches_the_highlight_corner() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id =
            fixtures::create_space(&mut app.config.desktop, "S", Rect::new(100, 100, 240, 200));
        let item = fixtures::add_item(&mut app.config.desktop, id, "C:/missing/a.txt");
        app.system.set_shell(ShellDisplay {
            check_boxes: CheckBoxMode::Selection,
            ..ShellDisplay::default()
        });
        let layout = app.config.desktop.layout;
        let space = app.config.desktop.space(id).unwrap();
        let content = space.content_rect();
        let position = space.item(item).unwrap().position;
        let cell = Rect::new(
            content.x + position.x,
            content.y + position.y,
            layout.cell_width,
            layout.cell_height,
        );
        let checkbox = item_check_box_hit(cell, app.metrics_for(id), ItemLayout::Grid);
        assert_eq!(
            app.checkbox_at(
                Surface::Space(id),
                Point::new(checkbox.x + 3, checkbox.y + 3)
            ),
            Some(item)
        );
        assert_eq!(
            app.checkbox_at(Surface::Space(id), Point::new(cell.x + 60, cell.y + 60)),
            None
        );
    }

    #[test]
    fn small_icons_hit_the_whole_inline_cell_and_its_left_box() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id =
            fixtures::create_space(&mut app.config.desktop, "S", Rect::new(100, 100, 240, 200));
        let item = fixtures::add_item(&mut app.config.desktop, id, "C:/missing/a.txt");
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: plinth_core::SpaceView::default()
                    .with_mode(plinth_core::ViewMode::SmallIcons),
            },
        );
        app.system.set_shell(ShellDisplay {
            check_boxes: CheckBoxMode::Selection,
            ..ShellDisplay::default()
        });
        let content = app.config.desktop.space(id).unwrap().content_rect();
        let cell = Rect::new(content.x + 12, content.y + 12, 200, 22);
        assert_eq!(
            app.surface_item_at(Surface::Space(id), Point::new(cell.x + 100, cell.y + 10)),
            Some(item),
            "the label is part of the cell"
        );
        assert_eq!(
            app.surface_item_at(Surface::Space(id), Point::new(cell.x + 250, cell.y + 10)),
            None
        );
        let checkbox = item_check_box_hit(cell, app.metrics_for(id), ItemLayout::Inline);
        assert_eq!(
            app.checkbox_at(
                Surface::Space(id),
                Point::new(checkbox.x + 2, checkbox.y + 2)
            ),
            Some(item)
        );
    }

    #[test]
    fn a_details_check_box_moves_with_name_as_the_columns_scroll() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id =
            fixtures::create_space(&mut app.config.desktop, "S", Rect::new(100, 100, 240, 200));
        fixtures::apply(&mut app.config.desktop, Command::KeepSize { id });
        let item = fixtures::add_item(&mut app.config.desktop, id, "C:/missing/a.txt");
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: plinth_core::SpaceView::default().with_mode(plinth_core::ViewMode::Details),
            },
        );
        app.system.set_shell(ShellDisplay {
            check_boxes: CheckBoxMode::Selection,
            ..ShellDisplay::default()
        });
        let surface = Surface::Space(id);
        let row = app.surface_cell(surface, app.config.desktop.item(item).unwrap());
        let still = item_check_box_hit(row, app.metrics_for(id), ItemLayout::Details);
        let y = still.center().y;
        assert_eq!(
            app.checkbox_at(surface, Point::new(still.right() - 2, y)),
            Some(item)
        );

        let shift = 4;
        assert!(
            app.details_scroll_limit(id) >= shift,
            "the columns pass the edge"
        );
        app.view_cache.set_scroll_x(id, shift);
        assert_eq!(
            app.checkbox_at(surface, Point::new(still.right() - 2, y)),
            None,
            "the box has moved left with Name"
        );
        let moved = still.center().x - shift;
        assert!(moved >= row.x, "still on the row");
        assert_eq!(app.checkbox_at(surface, Point::new(moved, y)), Some(item));
    }

    #[test]
    fn scrolled_lens_rows_cannot_take_clicks_on_the_title_header_or_status_bar() {
        use plinth_core::{ItemFacts, ViewMode};

        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let desktop = &mut app.config.desktop;
        let id = fixtures::create_lens(
            desktop,
            "Downloads",
            Rect::new(100, 200, 360, 240),
            "C:/Downloads",
        );
        let view = desktop
            .space(id)
            .unwrap()
            .view()
            .with_mode(ViewMode::Details);
        fixtures::apply(desktop, Command::SetSpaceView { id, view });
        let items = (1..=40)
            .map(|n| {
                Item::new(
                    ItemId(n),
                    format!("C:/Downloads/{n}.txt"),
                    ItemFacts::default(),
                )
            })
            .collect();
        fixtures::apply(desktop, Command::SyncLens { id, items });

        let surface = Surface::Space(id);
        let space = app.config.desktop.space(id).unwrap();
        let content = app.space_content_rect(space);
        let x = content.x + 50;
        let title = space.title_bar().center();
        let status = Point::new(x, content.bottom());
        assert!(space.rect().contains(status));
        let layout = app.view_layout(id).unwrap();
        let first = content.y + layout.header_height();
        let header = Point::new(x, first - 1);
        for rows in [0, 5] {
            app.view_cache.set_scroll(id, rows * layout.scroll_step());
            assert_eq!(app.surface_item_at(surface, title), None, "title bar");
            assert_eq!(app.surface_item_at(surface, status), None, "status bar");
            assert_eq!(app.surface_item_at(surface, header), None, "column header");
            assert_eq!(app.details_header_column(surface, header), Some(0));
            assert_eq!(
                app.surface_item_at(surface, Point::new(x, first)),
                Some(ItemId(rows as u64 + 1))
            );
            assert!(
                app.surface_item_at(surface, Point::new(x, content.bottom() - 1))
                    .is_some()
            );
        }
    }

    #[test]
    fn both_details_tracks_take_hits_before_the_rows_beneath_them() {
        use crate::scene::{SurfaceLook, space_scene_with_details};
        use plinth_core::{SpaceView, ViewMode};
        use plinth_platform::IconCache;

        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let desktop = &mut app.config.desktop;
        let id = fixtures::create_space(desktop, "S", Rect::new(100, 200, 240, 200));
        fixtures::apply(desktop, Command::KeepSize { id });
        fixtures::apply(
            desktop,
            Command::SetSpaceView {
                id,
                view: SpaceView::default().with_mode(ViewMode::Details),
            },
        );
        for index in 0..40 {
            fixtures::add_item(desktop, id, &format!("C:/missing/{index}.txt"));
        }
        let surface = Surface::Space(id);
        let space = app.config.desktop.space(id).unwrap();
        let (scene, bars) = space_scene_with_details(
            space,
            SurfaceLook {
                theme: app.theme_for(id),
                palette: &app.palette_for(id),
                layout: app.layout_for(id),
                metrics: app.metrics_for(id),
                scale: 1.0,
            },
            app.view_for(surface),
            None,
            &mut IconCache::new(),
            None,
        );
        let screen = |rect: Rect| rect.offset(space.rect().x, space.rect().y);
        let horizontal = screen(scene.scroll_thumb_x.unwrap());
        let vertical = screen(scene.scroll_thumb.unwrap());
        let grab = horizontal.center();
        let track = Point::new(horizontal.right() + 1, grab.y);
        assert!(app.surface_item_at(surface, grab).is_some());
        app.view_cache.scroll_bars.insert(id, bars);
        for point in [grab, track, vertical.center()] {
            assert!(app.scroll_bar_at(surface, point).is_some());
            assert_eq!(app.surface_item_at(surface, point), None);
        }
        assert!(
            app.surface_item_at(surface, Point::new(grab.x, horizontal.y - 1))
                .is_some()
        );
        let columns = bars.columns.unwrap();
        let rows = bars.view.unwrap();
        let page = columns.page_at(track).unwrap();
        app.view_cache.scroll_to(id, columns.target, page);
        assert_eq!(app.view_cache.scroll_x_of(id), page);
        assert_eq!(app.scroll_of(id), 0);
        let down = rows.drag_to(vertical.center(), Point::new(0, 1000));
        assert!(down > 0);
        app.view_cache.scroll_to(id, rows.target, down);
        assert_eq!(app.scroll_of(id), down);
        assert_eq!(app.view_cache.scroll_x_of(id), page);
    }

    #[test]
    fn a_list_space_hits_columns_and_scrolls_sideways() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id =
            fixtures::create_space(&mut app.config.desktop, "S", Rect::new(100, 100, 240, 200));
        fixtures::apply(&mut app.config.desktop, Command::KeepSize { id });
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: plinth_core::SpaceView::default().with_mode(plinth_core::ViewMode::List),
            },
        );
        let items: Vec<ItemId> = (0..8)
            .map(|index| {
                fixtures::add_item(
                    &mut app.config.desktop,
                    id,
                    &format!("C:/missing/{index}.txt"),
                )
            })
            .collect();
        let content = app.config.desktop.space(id).unwrap().content_rect();
        // Seven rows fit the content height, so the eighth item starts the
        // second column, one column step (200 + 2 px) to the right.
        let second = Point::new(content.x + 202 + 5, content.y + 5);
        assert_eq!(
            app.surface_item_at(Surface::Space(id), second),
            Some(items[7])
        );
        let layout = app.view_layout(id).unwrap();
        let max = layout.max_scroll(content.size());
        app.view_cache.set_scroll(id, max);
        let cell = layout.scrolled(7, max);
        let scrolled = Point::new(content.x + cell.x + 5, content.y + cell.y + 5);
        assert_eq!(
            app.surface_item_at(Surface::Space(id), scrolled),
            Some(items[7]),
            "scrolling sideways moves the column under the point"
        );
    }

    #[test]
    fn checked_boxes_use_the_windows_accent() {
        use plinth_core::Color;

        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id =
            fixtures::create_space(&mut app.config.desktop, "S", Rect::new(100, 100, 240, 200));
        // A registry accent often carries alpha 0; the box forces it opaque.
        app.system
            .set_accent(Some(Color::rgba(0x00, 0x78, 0xD4, 0x00)));
        assert!(
            !app.config.theme.use_accent,
            "the default selection is not the accent"
        );
        let palette = app.surface_palette(Surface::Space(id));
        assert_eq!(palette.check_fill, Color::rgb(0x00, 0x78, 0xD4));
        // Without a known accent, the Windows-blue fallback stands.
        app.system.set_accent(None);
        assert_eq!(
            app.surface_palette(Surface::Space(id)).check_fill,
            plinth_core::theme::CHECK_ACCENT
        );
    }
}
