//! Inline per-space search/filter bar state and viewport geometry (D33).

use std::collections::HashMap;
use std::sync::Arc;

use deskspace_core::geometry::Rect;
use deskspace_core::{FilterProjection, FilterQuery, Space, SpaceId};
use deskspace_platform::{EditKey, FilterBarVisual, TextEdit, Ui, space_dpi};

use crate::scene::item_label_str;

use super::{App, Surface};

const FILTER_BAR_HEIGHT: i32 = 26;
const FILTER_BAR_GAP: i32 = 4;
const FILTER_BAR_MARGIN_X: i32 = 8;

/// Window-local vertical inset added below the title bar while the filter bar
/// is open.
pub(crate) fn filter_top_inset(scale: f32) -> i32 {
    let height = (FILTER_BAR_HEIGHT as f32 * scale).round().max(1.0) as i32;
    let gap = (FILTER_BAR_GAP as f32 * scale).round().max(1.0) as i32;
    gap + height + gap
}

/// Filter bar box in window-local coordinates directly below `space`'s title
/// bar.
pub(crate) fn filter_bar_rect(space: &Space, scale: f32) -> Rect {
    let height = (FILTER_BAR_HEIGHT as f32 * scale).round().max(1.0) as i32;
    let gap = (FILTER_BAR_GAP as f32 * scale).round().max(1.0) as i32;
    let margin = (FILTER_BAR_MARGIN_X as f32 * scale).round().max(1.0) as i32;
    Rect::new(
        margin,
        space.title_height + gap,
        (space.rect().width - margin * 2).max(1),
        height,
    )
}

/// Clear (`×`) button box inside `bar`, in window-local coordinates.
pub(crate) fn filter_clear_rect(bar: Rect) -> Rect {
    let side = bar.height.min(bar.width).max(1);
    Rect::new(bar.right() - side, bar.y, side, bar.height)
}

/// `space`'s item content rect in desktop coordinates, shifted below the inline
/// filter bar when open and unfolded.
pub(crate) fn filter_content_rect(space: &Space, filter_open: bool, scale: f32) -> Rect {
    let raw = space.content_rect();
    if !filter_open || space.folded() {
        return raw;
    }
    let inset = filter_top_inset(scale);
    Rect::new(raw.x, raw.y + inset, raw.width, (raw.height - inset).max(0))
}

#[derive(Debug, Clone)]
struct SpaceFilter {
    edit: TextEdit,
    query: FilterQuery,
    projection: Option<Arc<FilterProjection>>,
    #[cfg(test)]
    scroll_before: i32,
    item_count: usize,
    show_extensions: bool,
    dirty: bool,
}

/// Session-only per-space inline filter bars.
#[derive(Default)]
pub(crate) struct FilterBarState {
    bars: HashMap<SpaceId, SpaceFilter>,
    focused: Option<SpaceId>,
    clear_hovered: Option<SpaceId>,
}

impl FilterBarState {
    pub(crate) fn is_open(&self, id: SpaceId) -> bool {
        self.bars.contains_key(&id)
    }

    pub(crate) fn has_active_filter(&self, id: SpaceId) -> bool {
        self.bars.get(&id).is_some_and(|bar| !bar.query.is_empty())
    }

    pub(crate) fn active_query(&self, id: SpaceId) -> Option<&str> {
        self.bars
            .get(&id)
            .filter(|bar| !bar.query.is_empty())
            .map(|bar| bar.edit.text())
    }

    pub(crate) fn projection(&self, id: SpaceId) -> Option<Arc<FilterProjection>> {
        self.bars
            .get(&id)
            .and_then(|bar| bar.projection.as_ref().map(Arc::clone))
    }

    pub(crate) fn mark_dirty(&mut self, id: SpaceId) {
        if let Some(bar) = self.bars.get_mut(&id) {
            bar.dirty = true;
        }
    }

    pub(crate) fn remove(&mut self, id: SpaceId) {
        self.bars.remove(&id);
        if self.focused == Some(id) {
            self.focused = None;
        }
        if self.clear_hovered == Some(id) {
            self.clear_hovered = None;
        }
    }

    pub(crate) fn visual_for(&self, space: &Space, scale: f32) -> Option<FilterBarVisual> {
        if space.folded() {
            return None;
        }
        let bar = self.bars.get(&space.id)?;
        let rect = filter_bar_rect(space, scale);
        Some(FilterBarVisual {
            rect,
            clear_rect: filter_clear_rect(rect),
            content_top: space.title_height + filter_top_inset(scale),
            text: bar.edit.clone(),
            focused: self.focused == Some(space.id),
            clear_hovered: self.clear_hovered == Some(space.id),
        })
    }
}

impl App {
    /// Content rect for `space` in desktop coordinates, shifted below its inline
    /// filter bar when open.
    pub(super) fn space_content_rect(&self, space: &Space) -> Rect {
        filter_content_rect(space, self.filter.is_open(space.id), space_dpi(space.id.0))
    }

    /// Rebuilds the cached filter projection for `id` if its query, items, or
    /// extension setting changed since the last build.
    pub(super) fn sync_filter(&mut self, id: SpaceId) {
        let Some(space) = self.config.desktop.space(id) else {
            self.filter.remove(id);
            return;
        };
        let show_extensions = self.shows_extensions(Surface::Space(id));
        let Some(bar) = self.filter.bars.get_mut(&id) else {
            return;
        };
        if bar.query.is_empty() {
            bar.projection = None;
            bar.item_count = space.items().len();
            bar.show_extensions = show_extensions;
            bar.dirty = false;
            return;
        }
        if !bar.dirty
            && bar.projection.is_some()
            && bar.item_count == space.items().len()
            && bar.show_extensions == show_extensions
        {
            return;
        }
        let items = space.items();
        let query = &bar.query;
        let projection = Arc::new(FilterProjection::from_matches(items.len(), |index| {
            query.matches(item_label_str(&items[index], show_extensions))
        }));
        bar.projection = Some(projection);
        bar.item_count = items.len();
        bar.show_extensions = show_extensions;
        bar.dirty = false;
    }

    /// Opens (or re-focuses and selects all in) the current space's filter bar.
    pub(super) fn open_current_filter_bar(&mut self, ui: &mut Ui) {
        if let Some(Surface::Space(id)) = self.selection.surface {
            self.open_filter_bar(ui, id);
        }
    }

    /// Opens space `id`'s inline filter bar and focuses it. Ignored when folded.
    pub(super) fn open_filter_bar(&mut self, ui: &mut Ui, id: SpaceId) {
        if self.edit.is_active() {
            self.finish_rename(ui, true);
        }
        let Some(previous) = self.open_filter_state(id) else {
            return;
        };
        if let Some(prev) = previous {
            self.refresh_surface(ui, prev);
        }
        self.refresh_space(ui, id);
    }

    /// Updates app state to open or focus space `id`'s filter bar, returning
    /// the previously current surface (wrapped in `Some`) or `None` if skipped.
    fn open_filter_state(&mut self, id: SpaceId) -> Option<Option<Surface>> {
        let space = self.config.desktop.space(id)?;
        if space.folded() {
            return None;
        }
        let item_count = space.items().len();
        let previous = self.selection.enter(Surface::Space(id));
        self.selection.clear_typed();
        let show_extensions = self.shows_extensions(Surface::Space(id));
        #[cfg(test)]
        let scroll_before = self.view_cache.scroll_of(id);
        let entry = self.filter.bars.entry(id).or_insert_with(|| SpaceFilter {
            edit: TextEdit::new(""),
            query: FilterQuery::new(""),
            projection: None,
            #[cfg(test)]
            scroll_before,
            item_count,
            show_extensions,
            dirty: false,
        });
        entry.edit.apply(EditKey::SelectAll);
        self.filter.focused = Some(id);
        Some(previous)
    }
}

#[cfg(test)]
mod tests {
    use deskspace_config::{Config, ConfigStore};
    use deskspace_core::geometry::Point;
    use deskspace_core::source::FolderEntry;
    use deskspace_core::{CloudStatus, Command, ItemKind, SpaceView, ViewMode};

    use crate::fixtures::{add_item, apply, create_lens, create_space, sync_lens};

    use super::*;

    impl App {
        fn set_filter_query_state(&mut self, id: SpaceId, text: &str) {
            if !self.filter.is_open(id) {
                self.open_filter_state(id);
            }
            let Some(bar) = self.filter.bars.get_mut(&id) else {
                return;
            };
            let was_empty = bar.query.is_empty();
            bar.edit = TextEdit::new(text);
            self.apply_filter_text_state(id, was_empty);
        }

        fn apply_filter_text_state(&mut self, id: SpaceId, was_empty: bool) {
            let Some(bar) = self.filter.bars.get_mut(&id) else {
                return;
            };
            let next_query = FilterQuery::new(bar.edit.text());
            if was_empty && !next_query.is_empty() {
                bar.scroll_before = self.view_cache.scroll_of(id);
            }
            let scroll_before = bar.scroll_before;
            bar.query = next_query;
            bar.dirty = true;
            let now_empty = bar.query.is_empty();

            self.sync_filter(id);
            if now_empty {
                let max = self
                    .config
                    .desktop
                    .space(id)
                    .and_then(|space| {
                        let content = self.space_content_rect(space).size();
                        self.view_layout(id)
                            .map(|layout| layout.max_scroll(content))
                    })
                    .unwrap_or(0);
                self.view_cache.set_scroll(id, scroll_before.clamp(0, max));
            } else {
                self.view_cache.set_scroll(id, 0);
                self.prune_filtered_selection(id);
            }
            self.sync_grouping(id);
        }

        fn prune_filtered_selection(&mut self, id: SpaceId) {
            if self.selection.surface != Some(Surface::Space(id)) {
                return;
            }
            let Some(projection) = self.filter.projection(id) else {
                return;
            };
            let Some(space) = self.config.desktop.space(id) else {
                return;
            };
            let hidden: Vec<_> = space
                .items()
                .iter()
                .enumerate()
                .filter(|(index, _)| !projection.contains(*index))
                .map(|(_, item)| item.id)
                .collect();
            self.selection.drop_items(&hidden);
        }

        fn clear_filter_state(&mut self, id: SpaceId) {
            let Some(bar) = self.filter.bars.get_mut(&id) else {
                return;
            };
            let was_empty = bar.query.is_empty();
            bar.edit = TextEdit::new("");
            self.apply_filter_text_state(id, was_empty);
        }

        fn close_filter_state(&mut self, id: SpaceId) {
            let Some(removed) = self.filter.bars.remove(&id) else {
                return;
            };
            if self.filter.focused == Some(id) {
                self.filter.focused = None;
            }
            if self.filter.clear_hovered == Some(id) {
                self.filter.clear_hovered = None;
            }
            let max = self
                .config
                .desktop
                .space(id)
                .and_then(|space| {
                    let content = self.space_content_rect(space).size();
                    self.view_layout(id)
                        .map(|layout| layout.max_scroll(content))
                })
                .unwrap_or(0);
            self.view_cache
                .set_scroll(id, removed.scroll_before.clamp(0, max));
            self.sync_grouping(id);
        }
    }

    fn test_app_with_items(names: &[&str]) -> (App, SpaceId) {
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        let mut app = App::new(Config::new(), store, false, false);
        let id = create_space(&mut app.config.desktop, "Notes", Rect::new(0, 0, 260, 180));
        for name in names {
            let path = format!("C:/missing/{name}");
            add_item(&mut app.config.desktop, id, &path);
        }
        (app, id)
    }

    #[test]
    fn opens_on_normal_space_and_ignores_folded_space() {
        let (mut app, id) = test_app_with_items(&["alpha.txt", "beta.txt"]);

        apply(&mut app.config.desktop, Command::ToggleFold { id });
        assert_eq!(app.open_filter_state(id), None);
        assert!(!app.filter.is_open(id));

        apply(&mut app.config.desktop, Command::ToggleFold { id });
        assert!(app.open_filter_state(id).is_some());
        assert!(app.filter.is_open(id));

        let view = app.view_for(Surface::Space(id));
        let bar = view.filter_bar.expect("open filter bar populates scene");
        assert!(bar.focused);
        assert!(bar.content_top > app.config.desktop.space(id).unwrap().title_height);
    }

    #[test]
    fn filtering_composes_over_lens_and_closing_restores_scroll() {
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        let mut app = App::new(Config::new(), store, false, false);
        let id = create_lens(
            &mut app.config.desktop,
            "Docs",
            Rect::new(0, 0, 260, 160),
            "C:/missing/Docs",
        );
        let entries: Vec<FolderEntry> = (0..20)
            .map(|i| {
                let name = if i == 15 {
                    "target_report.pdf".to_owned()
                } else {
                    format!("doc_{i:02}.txt")
                };
                FolderEntry {
                    path: format!("C:/missing/Docs/{name}").into(),
                    label: String::new(),
                    kind: ItemKind::File,
                    size: None,
                    modified: None,
                    created: None,
                    hidden: false,
                    cloud_status: CloudStatus::None,
                }
            })
            .collect();
        sync_lens(&mut app.config.desktop, id, entries);
        apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: SpaceView::default().with_mode(ViewMode::Details),
            },
        );
        app.view_cache.set_scroll(id, 44);
        let before_scroll = app.scroll_of(id);
        assert!(before_scroll > 0);

        app.open_filter_state(id);
        app.set_filter_query_state(id, "REPORT");

        let proj = app.filter.projection(id).unwrap();
        assert_eq!(proj.total(), 20);
        assert_eq!(proj.matched_count(), 1);
        assert_eq!(app.scroll_of(id), 0);

        app.clear_filter_state(id);
        assert!(app.filter.is_open(id));
        assert!(app.filter.projection(id).is_none());
        assert_eq!(app.scroll_of(id), before_scroll);

        app.set_filter_query_state(id, "target");
        assert_eq!(app.scroll_of(id), 0);
        app.close_filter_state(id);
        assert!(!app.filter.is_open(id));
        assert_eq!(app.scroll_of(id), before_scroll);
    }

    #[test]
    fn fold_command_and_reorder_guard_respect_filter() {
        let (mut app, id) = test_app_with_items(&["alpha.txt", "beta.txt", "gamma.txt"]);
        let beta = app.config.desktop.space(id).unwrap().items()[1].id;
        app.open_filter_state(id);
        app.set_filter_query_state(id, "alp");
        assert!(!app.reorder_item_step(id, beta, Point::new(10, 60)));

        apply(&mut app.config.desktop, Command::ToggleFold { id });
        assert!(
            app.filter
                .visual_for(app.config.desktop.space(id).unwrap(), 1.0)
                .is_none()
        );
        app.filter.remove(id);
        assert!(!app.filter.is_open(id));
    }

    #[test]
    fn zero_match_query_prunes_hidden_selection_and_sets_empty_projection() {
        let (mut app, id) = test_app_with_items(&["alpha.txt", "beta.txt"]);
        let alpha = app.config.desktop.space(id).unwrap().items()[0].id;
        app.selection.select_only(Surface::Space(id), alpha);

        app.open_filter_state(id);
        app.set_filter_query_state(id, "zzz");
        assert!(app.selection.items.is_empty());
        assert_eq!(app.filter.projection(id).unwrap().matched_count(), 0);
        assert_eq!(app.filter.active_query(id), Some("zzz"));
    }
}
