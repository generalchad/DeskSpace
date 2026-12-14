//! Inline per-space search/filter bar state and viewport geometry (D33).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use deskspace_core::geometry::{Point, Rect};
use deskspace_core::{FilterProjection, FilterQuery, ItemId, ResizeEdges, Space, SpaceId};
use deskspace_platform::{EditKey, EditOutcome, FilterBarVisual, TextEdit, Ui, space_dpi};

use crate::app::Timer;
use crate::app::rename::CARET_BLINK_MS;
use crate::scene::item_label_str;

use super::{App, RESIZE_BORDER, Surface};

const FILTER_BAR_HEIGHT: i32 = 26;
const FILTER_BAR_GAP: i32 = 4;
const FILTER_BAR_MARGIN_X: i32 = 8;

/// Which part of the inline filter bar a pointer coordinate lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FilterBarHit {
    Input,
    Clear,
}

/// Window-local vertical inset added below the title bar while the filter bar
/// is open.
pub(crate) fn filter_top_inset(scale: f32) -> i32 {
    let height = (FILTER_BAR_HEIGHT as f32 * scale).round().max(1.0) as i32;
    let gap = (FILTER_BAR_GAP as f32 * scale).round().max(1.0) as i32;
    gap + height + gap
}

/// Filter bar box in window-local coordinates directly inside the top of
/// `space`'s body (below any title bar / Top tab strip, beside any Left/Right
/// tab strip).
pub(crate) fn filter_bar_rect(space: &Space, scale: f32) -> Rect {
    let height = (FILTER_BAR_HEIGHT as f32 * scale).round().max(1.0) as i32;
    let gap = (FILTER_BAR_GAP as f32 * scale).round().max(1.0) as i32;
    let margin = (FILTER_BAR_MARGIN_X as f32 * scale).round().max(1.0) as i32;
    let content = space.content_rect_when(false);
    let origin = space.rect().origin();
    Rect::new(
        (content.x - origin.x) + margin,
        (content.y - origin.y) + gap,
        (content.width - margin * 2).max(1),
        height,
    )
}

/// Clear (`×`) button box inside `bar`, in window-local coordinates.
pub(crate) fn filter_clear_rect(bar: Rect) -> Rect {
    let side = bar.height.min(bar.width).max(1);
    Rect::new(bar.right() - side, bar.y, side, bar.height)
}

/// `space`'s item content rect in desktop coordinates, shifted below the inline
/// filter bar when open and visually unfolded.
pub(crate) fn filter_content_rect(
    space: &Space,
    filter_open: bool,
    folded: bool,
    scale: f32,
) -> Rect {
    let raw = space.content_rect_when(folded);
    if !filter_open || folded {
        return raw;
    }
    let inset = filter_top_inset(scale);
    Rect::new(raw.x, raw.y + inset, raw.width, (raw.height - inset).max(0))
}

/// Hit-tests `point` (desktop coordinates) against `space`'s filter bar.
pub(crate) fn filter_bar_hit(
    space: &Space,
    folded: bool,
    scale: f32,
    point: Point,
) -> Option<FilterBarHit> {
    if folded {
        return None;
    }
    let local = Point::new(point.x - space.rect().x, point.y - space.rect().y);
    let bar = filter_bar_rect(space, scale);
    if !bar.contains(local) {
        return None;
    }
    if filter_clear_rect(bar).contains(local) {
        Some(FilterBarHit::Clear)
    } else {
        Some(FilterBarHit::Input)
    }
}

#[derive(Debug, Clone)]
struct SpaceFilter {
    edit: TextEdit,
    query: FilterQuery,
    projection: Option<Arc<FilterProjection>>,
    scroll_before: i32,
    items_revision: u64,
    show_extensions: bool,
}

/// Session-only per-space inline filter bars.
pub(crate) struct FilterBarState {
    bars: HashMap<SpaceId, SpaceFilter>,
    focused: Option<SpaceId>,
    clear_hovered: Option<SpaceId>,
    caret_visible: bool,
}

impl Default for FilterBarState {
    fn default() -> Self {
        Self {
            bars: HashMap::new(),
            focused: None,
            clear_hovered: None,
            caret_visible: true,
        }
    }
}

impl FilterBarState {
    pub(crate) fn is_open(&self, id: SpaceId) -> bool {
        self.bars.contains_key(&id)
    }

    pub(crate) fn is_focused(&self) -> bool {
        self.focused.is_some()
    }

    pub(crate) fn focused_space(&self) -> Option<SpaceId> {
        self.focused
    }

    pub(crate) fn caret_visible(&self) -> bool {
        self.caret_visible
    }

    pub(crate) fn toggle_caret(&mut self) {
        self.caret_visible = !self.caret_visible;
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

    pub(crate) fn set_clear_hovered(
        &mut self,
        next: Option<SpaceId>,
    ) -> Option<(Option<SpaceId>, Option<SpaceId>)> {
        if self.clear_hovered == next {
            return None;
        }
        let previous = std::mem::replace(&mut self.clear_hovered, next);
        Some((previous, next))
    }

    pub(crate) fn clear_hover_for(&mut self, id: SpaceId) -> bool {
        if self.clear_hovered == Some(id) {
            self.clear_hovered = None;
            true
        } else {
            false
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

    pub(crate) fn visual_for(
        &self,
        space: &Space,
        folded: bool,
        scale: f32,
    ) -> Option<FilterBarVisual> {
        if folded {
            return None;
        }
        let bar = self.bars.get(&space.id)?;
        let rect = filter_bar_rect(space, scale);
        Some(FilterBarVisual {
            rect,
            clear_rect: filter_clear_rect(rect),
            content_top: (space.content_rect_when(folded).y - space.rect().y)
                + filter_top_inset(scale),
            text: bar.edit.clone(),
            focused: self.focused == Some(space.id),
            clear_hovered: self.clear_hovered == Some(space.id),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilterKeyAction {
    Noop,
    Repaint(SpaceId),
    Unfocus(SpaceId),
    Activate(Option<ItemId>),
}

impl App {
    /// Content rect for `space` in desktop coordinates, shifted below its inline
    /// filter bar when open.
    pub(super) fn space_content_rect(&self, space: &Space) -> Rect {
        filter_content_rect(
            space,
            self.filter.is_open(space.id),
            self.is_effectively_folded(space.id),
            space_dpi(space.id.0),
        )
    }

    /// Hit-tests `point` (desktop coordinates) against space `id`'s open
    /// filter bar, yielding to any resize border underneath.
    pub(super) fn filter_bar_hit_at(&self, id: SpaceId, point: Point) -> Option<FilterBarHit> {
        if !self.filter.is_open(id) || self.is_effectively_folded(id) {
            return None;
        }
        let space = self.config.desktop.space(id)?;
        if space.resize_edges_at(point, RESIZE_BORDER) != ResizeEdges::NONE {
            return None;
        }
        filter_bar_hit(space, false, space_dpi(id.0), point)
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
            return;
        }
        if bar.projection.is_some()
            && bar.items_revision == space.items_revision()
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
        bar.items_revision = space.items_revision();
        bar.show_extensions = show_extensions;
        self.prune_filtered_selection(id);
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
        Self::set_timer(ui, Timer::Caret, CARET_BLINK_MS);
        if let Some(prev) = previous {
            self.refresh_surface(ui, prev);
        }
        self.refresh_space(ui, id);
    }

    /// Handles an editing keystroke when the inline filter bar has focus.
    /// Returns `false` when no filter bar is focused so callers can route to
    /// inline rename instead.
    pub(super) fn apply_filter_key(&mut self, ui: &mut Ui, key: EditKey) -> bool {
        let Some(action) = self.apply_filter_key_state(key) else {
            return false;
        };
        match action {
            FilterKeyAction::Noop => {}
            FilterKeyAction::Repaint(id) => {
                Self::set_timer(ui, Timer::Caret, CARET_BLINK_MS);
                self.refresh_space(ui, id);
            }
            FilterKeyAction::Unfocus(id) => {
                if !self.captures_text_input() {
                    Self::clear_timer(ui, Timer::Caret);
                }
                self.refresh_space(ui, id);
            }
            FilterKeyAction::Activate(Some(item)) => {
                self.open_item(ui, item);
            }
            FilterKeyAction::Activate(None) => {}
        }
        true
    }

    /// Handles Escape on a space whose inline filter bar is open but unfocused:
    /// clears a non-empty query first, then closes the bar when empty.
    pub(super) fn escape_current_filter(&mut self, ui: &mut Ui) -> bool {
        let Some(id) = self.escape_current_filter_state() else {
            return false;
        };
        if !self.captures_text_input() {
            Self::clear_timer(ui, Timer::Caret);
        }
        self.refresh_space(ui, id);
        true
    }

    /// Claims a left press on space `id`'s inline filter bar or its `×` button.
    pub(super) fn filter_bar_clicked(&mut self, ui: &mut Ui, id: SpaceId, point: Point) -> bool {
        let Some(hit) = self.filter_bar_hit_at(id, point) else {
            return false;
        };
        match hit {
            FilterBarHit::Clear => {
                self.close_filter_state(id);
                if !self.captures_text_input() {
                    Self::clear_timer(ui, Timer::Caret);
                }
                self.refresh_space(ui, id);
            }
            FilterBarHit::Input => self.open_filter_bar(ui, id),
        }
        true
    }

    /// Removes keyboard focus from any open filter bar while keeping its box
    /// and filtered items active.
    pub(super) fn unfocus_filter_bar(&mut self, ui: &mut Ui) {
        self.apply_filter_key(ui, EditKey::Blur);
    }

    /// Tracks pointer hover over a filter bar's clear (`×`) button.
    pub(super) fn update_filter_hover(&mut self, ui: &mut Ui, surface: Surface, point: Point) {
        let next = match surface {
            Surface::Space(id)
                if self.filter_bar_hit_at(id, point) == Some(FilterBarHit::Clear) =>
            {
                Some(id)
            }
            _ => None,
        };
        if let Some((old, new)) = self.filter.set_clear_hovered(next) {
            if let Some(id) = old {
                self.refresh_space(ui, id);
            }
            if let Some(id) = new
                && new != old
            {
                self.refresh_space(ui, id);
            }
        }
    }

    /// Updates app state to open or focus space `id`'s filter bar, returning
    /// the previously current surface (wrapped in `Some`) or `None` if skipped.
    fn open_filter_state(&mut self, id: SpaceId) -> Option<Option<Surface>> {
        if self.is_effectively_folded(id) {
            return None;
        }
        let space = self.config.desktop.space(id)?;
        let items_revision = space.items_revision();
        let previous = self.selection.enter(Surface::Space(id));
        self.selection.clear_typed();
        let show_extensions = self.shows_extensions(Surface::Space(id));
        let scroll_before = self.view_cache.scroll_of(id);
        let prev_focused = self.filter.focused;
        let entry = self.filter.bars.entry(id).or_insert_with(|| SpaceFilter {
            edit: TextEdit::new(""),
            query: FilterQuery::new(""),
            projection: None,
            scroll_before,
            items_revision,
            show_extensions,
        });
        entry.edit.apply(EditKey::SelectAll);
        self.filter.focused = Some(id);
        self.filter.caret_visible = true;
        Some(match prev_focused {
            Some(old) if old != id && previous.is_none() => Some(Surface::Space(old)),
            _ => previous,
        })
    }

    fn apply_filter_key_state(&mut self, key: EditKey) -> Option<FilterKeyAction> {
        let id = self.filter.focused?;
        match key {
            EditKey::Blur => {
                self.filter.focused = None;
                Some(FilterKeyAction::Unfocus(id))
            }
            EditKey::Commit => {
                let selected = (self.selection.surface == Some(Surface::Space(id)))
                    .then(|| self.selection.items.last().copied())
                    .flatten();
                let space = self.config.desktop.space(id)?;
                let layout = self.view_layout(id)?;
                let mut shown = layout.shown().map(|index| space.items()[index].id);
                let first = shown.next();
                let target = selected
                    .filter(|&item| first == Some(item) || shown.any(|shown| shown == item))
                    .or(first);
                Some(FilterKeyAction::Activate(target))
            }
            EditKey::Cancel => {
                let empty = self
                    .filter
                    .bars
                    .get(&id)
                    .is_none_or(|bar| bar.query.is_empty());
                if empty {
                    self.close_filter_state(id);
                    Some(FilterKeyAction::Unfocus(id))
                } else {
                    self.clear_filter_state(id);
                    self.filter.caret_visible = true;
                    Some(FilterKeyAction::Repaint(id))
                }
            }
            other => {
                let Some(bar) = self.filter.bars.get_mut(&id) else {
                    return Some(FilterKeyAction::Noop);
                };
                let was_empty = bar.query.is_empty();
                if bar.edit.apply(other) != EditOutcome::Changed {
                    return Some(FilterKeyAction::Noop);
                }
                self.filter.caret_visible = true;
                self.apply_filter_text_state(id, was_empty);
                Some(FilterKeyAction::Repaint(id))
            }
        }
    }

    fn escape_current_filter_state(&mut self) -> Option<SpaceId> {
        let Surface::Space(id) = self.selection.surface? else {
            return None;
        };
        let bar = self.filter.bars.get(&id)?;
        if bar.query.is_empty() {
            self.close_filter_state(id);
        } else {
            self.clear_filter_state(id);
        }
        Some(id)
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
        bar.projection = None;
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
        }
        self.sync_grouping(id);
    }

    /// Drops selected/focused items in `id` that are hidden by the active
    /// filter so keyboard activation only targets visible matches.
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
        // The old listing can contain ids that disappeared altogether.
        let mut stale: HashSet<_> = self
            .selection
            .items
            .iter()
            .chain(&self.selection.checked)
            .copied()
            .chain(self.selection.focused)
            .chain(self.selection.anchor)
            .collect();
        if stale.is_empty() {
            return;
        }
        for (index, item) in space.items().iter().enumerate() {
            if projection.contains(index) {
                stale.remove(&item.id);
            }
        }
        self.selection.retain_items(|item| !stale.contains(&item));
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

#[cfg(test)]
mod tests {
    use deskspace_config::{Config, ConfigStore};
    use deskspace_core::source::FolderEntry;
    use deskspace_core::{CloudStatus, Command, ItemKind, SpaceView, ViewMode};

    use crate::fixtures::{add_item, apply, create_lens, create_space, sync_lens};

    use super::*;

    fn test_app_with_items(names: &[&str]) -> (App, SpaceId) {
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        let mut app = App::new(Config::new(), store, false);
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
        let mut app = App::new(Config::new(), store, false);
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
        for ch in ['R', 'E', 'P', 'O', 'R', 'T'] {
            assert_eq!(
                app.apply_filter_key_state(EditKey::Char(ch)),
                Some(FilterKeyAction::Repaint(id))
            );
        }

        let proj = app.filter.projection(id).unwrap();
        assert_eq!(proj.total(), 20);
        assert_eq!(proj.matched_count(), 1);
        assert_eq!(app.scroll_of(id), 0);

        // First Esc clears query and keeps bar open & focused.
        assert_eq!(
            app.apply_filter_key_state(EditKey::Cancel),
            Some(FilterKeyAction::Repaint(id))
        );
        assert!(app.filter.is_open(id));
        assert!(app.filter.is_focused());
        assert!(app.filter.projection(id).is_none());
        assert_eq!(app.scroll_of(id), before_scroll);

        // Typing again, then second Esc sequence closes bar and restores scroll.
        app.apply_filter_key_state(EditKey::Char('t'));
        assert_eq!(app.scroll_of(id), 0);
        assert_eq!(
            app.apply_filter_key_state(EditKey::Cancel),
            Some(FilterKeyAction::Repaint(id))
        );
        assert_eq!(
            app.apply_filter_key_state(EditKey::Cancel),
            Some(FilterKeyAction::Unfocus(id))
        );
        assert!(!app.filter.is_open(id));
        assert!(!app.filter.is_focused());
        assert_eq!(app.scroll_of(id), before_scroll);
    }

    #[test]
    fn blur_commit_and_unfocused_escape_follow_hand_off_rules() {
        let (mut app, id) = test_app_with_items(&["alpha.txt", "beta.txt", "betamax.txt"]);
        let beta = app.config.desktop.space(id).unwrap().items()[1].id;
        let betamax = app.config.desktop.space(id).unwrap().items()[2].id;

        app.open_filter_state(id);
        for ch in ['b', 'e', 't'] {
            app.apply_filter_key_state(EditKey::Char(ch));
        }

        // Commit with nothing selected picks first match ("beta") and keeps bar open.
        assert_eq!(
            app.apply_filter_key_state(EditKey::Commit),
            Some(FilterKeyAction::Activate(Some(beta)))
        );
        assert!(app.filter.is_open(id));

        // Commit with a selected match opens that selected match.
        app.selection.select_only(Surface::Space(id), betamax);
        assert_eq!(
            app.apply_filter_key_state(EditKey::Commit),
            Some(FilterKeyAction::Activate(Some(betamax)))
        );

        // Blur unfocuses without clearing.
        assert_eq!(
            app.apply_filter_key_state(EditKey::Blur),
            Some(FilterKeyAction::Unfocus(id))
        );
        assert!(!app.filter.is_focused());
        assert_eq!(app.filter.active_query(id), Some("bet"));

        // Unfocused Esc clears query first, then second Esc closes bar.
        assert_eq!(app.escape_current_filter_state(), Some(id));
        assert!(app.filter.is_open(id));
        assert_eq!(app.filter.active_query(id), None);
        assert_eq!(app.escape_current_filter_state(), Some(id));
        assert!(!app.filter.is_open(id));
    }

    #[test]
    fn filter_bar_hit_distinguishes_input_clear_and_content() {
        let (mut app, id) = test_app_with_items(&["alpha.txt"]);
        app.open_filter_state(id);
        let space = app.config.desktop.space(id).unwrap();
        let bar = filter_bar_rect(space, 1.0);
        let clear = filter_clear_rect(bar);

        assert_eq!(
            app.filter_bar_hit_at(id, bar.center()),
            Some(FilterBarHit::Input)
        );
        assert_eq!(
            app.filter_bar_hit_at(id, clear.center()),
            Some(FilterBarHit::Clear)
        );
        assert_eq!(
            app.filter_bar_hit_at(id, Point::new(bar.center().x, space.title_height / 2)),
            None
        );
    }

    #[test]
    fn hiding_releases_filter_input_and_caret_only_for_a_hidden_space() {
        use crate::app::visibility::{HideMode, PeekDismiss};
        for (mode, pinned, loses_focus) in [
            (HideMode::SpacesOnly, false, true),
            (HideMode::SpacesOnly, true, true),
            (HideMode::QuickHide, false, true),
            (HideMode::QuickHide, true, false),
        ] {
            let (mut app, id) = test_app_with_items(&["alpha.txt"]);
            if pinned {
                apply(
                    &mut app.config.desktop,
                    Command::SetSpaceNeverHide { id, on: true },
                );
            }
            app.open_filter_state(id);
            app.apply_filter_key_state(EditKey::Char('p'));
            app.selection.clear();
            app.hide_mode = mode;
            assert_eq!(app.focused_filter_is_hidden(), loses_focus);
            app.peek.toggle(mode, false);
            assert!(!app.focused_filter_is_hidden());
            assert!(app.captures_text_input());
            app.peek.dismiss(PeekDismiss::Escape).unwrap();
            assert_eq!(app.focused_filter_is_hidden(), loses_focus);
            if app.focused_filter_is_hidden() {
                assert_eq!(
                    app.apply_filter_key_state(EditKey::Blur),
                    Some(FilterKeyAction::Unfocus(id))
                );
                assert_eq!(app.apply_filter_key_state(EditKey::Commit), None);
                assert_eq!(app.apply_filter_key_state(EditKey::Char('x')), None);
            }
            assert_eq!(app.captures_text_input(), !loses_focus);
            assert_eq!(app.filter.is_focused(), !loses_focus);
            app.hide_mode = HideMode::None;
            assert_eq!(app.filter.active_query(id), Some("p"));
            assert_eq!(app.filter.projection(id).unwrap().matched_count(), 1);
        }
    }

    #[test]
    fn deleting_a_space_or_redoing_its_deletion_closes_the_bar() {
        let (mut app, id) = test_app_with_items(&["alpha.txt"]);
        app.open_filter_state(id);
        app.delete_space_with(
            id,
            crate::app::files::StoredFiles::ToDesktop,
            None,
            |_| unreachable!(),
        )
        .unwrap();
        assert!(!app.filter.is_open(id));
        assert!(!app.captures_text_input());
        app.apply_undo();
        assert!(app.open_filter_state(id).is_some());
        app.apply_redo();
        assert!(!app.filter.is_open(id));
        assert!(!app.captures_text_input());
    }

    #[test]
    fn fold_command_and_reorder_guard_respect_filter() {
        let (mut app, id) = test_app_with_items(&["alpha.txt", "beta.txt", "gamma.txt"]);
        let beta = app.config.desktop.space(id).unwrap().items()[1].id;
        app.open_filter_state(id);
        for ch in ['a', 'l', 'p'] {
            app.apply_filter_key_state(EditKey::Char(ch));
        }
        assert!(!app.reorder_item_step(id, beta, Point::new(10, 60)));

        apply(&mut app.config.desktop, Command::ToggleFold { id });
        assert!(
            app.filter
                .visual_for(
                    app.config.desktop.space(id).unwrap(),
                    app.is_effectively_folded(id),
                    1.0,
                )
                .is_none()
        );
        app.filter.remove(id);
        assert!(!app.filter.is_open(id));
    }

    #[test]
    fn an_equal_length_lens_listing_replaces_matches_and_drops_vanished_selection() {
        use deskspace_core::Extensions;
        let (mut app, _) = test_app_with_items(&[]);
        let id = create_lens(
            &mut app.config.desktop,
            "Docs",
            Rect::new(0, 0, 300, 200),
            "C:/missing/Docs",
        );
        let entries = |names: [&str; 2]| {
            names
                .into_iter()
                .map(|name| FolderEntry {
                    path: format!("C:/missing/Docs/{name}").into(),
                    label: String::new(),
                    kind: ItemKind::File,
                    size: None,
                    modified: None,
                    created: None,
                    hidden: false,
                    cloud_status: CloudStatus::None,
                })
                .collect()
        };
        sync_lens(
            &mut app.config.desktop,
            id,
            entries(["alpha.txt", "beta.txt"]),
        );
        app.open_filter_state(id);
        for ch in "alpha".chars() {
            app.apply_filter_key_state(EditKey::Char(ch));
        }
        let alpha = app.config.desktop.space(id).unwrap().items()[0].id;
        app.selection.select_only(Surface::Space(id), alpha);
        let original = app.filter.projection(id).unwrap();
        assert!(original.contains(0));
        app.sync_filter(id);
        assert!(Arc::ptr_eq(&original, &app.filter.projection(id).unwrap()));

        sync_lens(
            &mut app.config.desktop,
            id,
            entries(["beta.txt", "gamma.txt"]),
        );
        app.sync_filter(id);
        assert!(app.filter.projection(id).unwrap().is_empty());
        assert_eq!(app.view_layout(id).unwrap().shown().next(), None);
        assert!(app.selection.items.is_empty());
        assert_eq!(app.selection.focused, None);
        assert_eq!(app.selection.anchor, None);
        assert_eq!(
            app.apply_filter_key_state(EditKey::Commit),
            Some(FilterKeyAction::Activate(None))
        );

        app.apply_filter_key_state(EditKey::SelectAll);
        for ch in ".txt".chars() {
            app.apply_filter_key_state(EditKey::Char(ch));
        }
        for (extensions, count) in [(Extensions::Show, 2), (Extensions::Hide, 0)] {
            apply(
                &mut app.config.desktop,
                Command::SetSpaceView {
                    id,
                    view: SpaceView {
                        extensions,
                        ..SpaceView::default()
                    },
                },
            );
            app.sync_filter(id);
            assert_eq!(app.filter.projection(id).unwrap().matched_count(), count);
        }
    }

    #[test]
    fn a_filter_follows_reorder_rename_and_undo_for_hits_and_enter() {
        let (mut app, id) = test_app_with_items(&["alpha.txt", "beta.txt"]);
        let alpha = app.config.desktop.space(id).unwrap().items()[0].id;
        let beta = app.config.desktop.space(id).unwrap().items()[1].id;
        app.open_filter_state(id);
        app.apply_filter_key_state(EditKey::Char('p'));
        apply(
            &mut app.config.desktop,
            Command::ReorderItem {
                id: alpha,
                index: 1,
            },
        );
        app.sync_filter(id);
        let layout = app.view_layout(id).unwrap();
        assert_eq!(layout.shown().collect::<Vec<_>>(), [1]);
        assert_eq!(layout.index_at(layout.rect(1).center()), Some(1));
        app.selection.select_only(Surface::Space(id), beta);
        assert_eq!(
            app.apply_filter_key_state(EditKey::Commit),
            Some(FilterKeyAction::Activate(Some(alpha)))
        );

        app.selection.select_only(Surface::Space(id), alpha);
        app.record_effects(
            "Rename",
            Command::RenameItem {
                id: alpha,
                path: "C:/missing/gamma.txt".into(),
                label: "gamma".into(),
            },
            Point::ZERO,
            vec![],
        );
        app.sync_filter(id);
        assert!(app.selection.items.is_empty());
        assert_eq!(
            app.apply_filter_key_state(EditKey::Commit),
            Some(FilterKeyAction::Activate(None))
        );
        assert!(matches!(
            app.apply_undo(),
            crate::app::undo::StepOutcome::Applied { .. }
        ));
        app.sync_filter(id);
        assert_eq!(
            app.apply_filter_key_state(EditKey::Commit),
            Some(FilterKeyAction::Activate(Some(alpha)))
        );
    }

    #[test]
    fn zero_match_query_prunes_hidden_selection_and_sets_empty_projection() {
        let (mut app, id) = test_app_with_items(&["alpha.txt", "beta.txt"]);
        let alpha = app.config.desktop.space(id).unwrap().items()[0].id;
        app.selection.select_only(Surface::Space(id), alpha);

        app.open_filter_state(id);
        for ch in ['z', 'z', 'z'] {
            app.apply_filter_key_state(EditKey::Char(ch));
        }
        assert!(app.selection.items.is_empty());
        assert_eq!(app.filter.projection(id).unwrap().matched_count(), 0);
        assert_eq!(app.filter.active_query(id), Some("zzz"));
    }
}
