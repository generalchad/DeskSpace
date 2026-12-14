//! Inline per-space search/filter bar state and viewport geometry (D33).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use plinth_core::geometry::{Point, Rect};
use plinth_core::space::DEFAULT_TITLE_HEIGHT;
use plinth_core::{
    FilterProjection, FilterQuery, FoldButtonVisibility, ItemId, ResizeEdges, Space, SpaceId,
};
use plinth_platform::{EditKey, EditOutcome, FilterBarVisual, TextEdit, Ui};

use crate::app::Timer;
use crate::app::rename::CARET_BLINK_MS;
use crate::scene::{back_button_rect, item_label_str, title_icon_rect_after, title_right_limit};

use super::{App, RESIZE_BORDER, Surface};

const FILTER_PAD_Y: f32 = 3.0;
const FILTER_GAP: f32 = 6.0;
const FILTER_TITLE_INSET: f32 = 12.0;
const FILTER_TAB_INSET: f32 = 4.0;
const FILTER_TAB_BACK_GAP: f32 = 2.0;
const FILTER_MIN_INLINE_WIDTH: f32 = 120.0;
const FILTER_MAX_INLINE_WIDTH: f32 = 220.0;
const FILTER_MIN_TITLE_WIDTH: f32 = 72.0;
const FILTER_MIN_TABS_WIDTH: f32 = 96.0;
const FILTER_INLINE_SHARE: f32 = 0.45;

/// Which part of the inline filter bar a pointer coordinate lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FilterBarHit {
    Input,
    Clear,
}

/// Title-bar chrome elements that share the bar with an open inline filter box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TitleBarChrome {
    pub(crate) has_back: bool,
    pub(crate) has_icon: bool,
    pub(crate) has_tabs: bool,
    pub(crate) fold_button: FoldButtonVisibility,
    pub(crate) locked: bool,
}

/// Geometry of the inline filter bar inside a space's title bar, in
/// window-local coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FilterBarLayout {
    pub(crate) rect: Rect,
    pub(crate) clear_rect: Rect,
    pub(crate) replaces_title: bool,
}

/// Clear (`×`) button box inside `bar`, in window-local coordinates.
pub(crate) fn filter_clear_rect(bar: Rect) -> Rect {
    let side = bar.height.min(bar.width).max(1);
    Rect::new(bar.right() - side, bar.y, side, bar.height)
}

/// Computes the inline filter bar's box inside a title bar `width` by
/// `title_height`, placing it beside the title or tabs when room allows and
/// spanning the title slot when the space is narrow.
pub(crate) fn filter_bar_layout(
    width: i32,
    title_height: i32,
    chrome: TitleBarChrome,
) -> FilterBarLayout {
    let scale = title_height as f32 / DEFAULT_TITLE_HEIGHT as f32;
    let pad_y = (FILTER_PAD_Y * scale).round().max(2.0) as i32;
    let height = (title_height - pad_y * 2).max(1);
    let gap = (FILTER_GAP * scale).round().max(2.0) as i32;
    let back = chrome.has_back.then(|| back_button_rect(title_height));
    let left_bound = if chrome.has_icon {
        title_icon_rect_after(title_height, back).right() + gap
    } else if let Some(back_rect) = back {
        back_rect.right() + gap
    } else {
        (FILTER_TITLE_INSET * scale).round().max(6.0) as i32
    };
    let right_bound = title_right_limit(width, title_height, chrome.fold_button, chrome.locked);
    let min_inline = (FILTER_MIN_INLINE_WIDTH * scale).round() as i32;
    let max_inline = (FILTER_MAX_INLINE_WIDTH * scale).round() as i32;
    let (avail_left, min_left_content) = if chrome.has_tabs {
        let tabs_left = match back {
            Some(back_rect) => back_rect.right() + (FILTER_TAB_BACK_GAP * scale).round() as i32,
            None => (FILTER_TAB_INSET * scale).round() as i32,
        };
        (tabs_left, (FILTER_MIN_TABS_WIDTH * scale).round() as i32)
    } else {
        (left_bound, (FILTER_MIN_TITLE_WIDTH * scale).round() as i32)
    };
    let avail = (right_bound - avail_left).max(0);
    let (replaces_title, bar_x, bar_w) = if avail >= min_left_content + gap + min_inline {
        let max_fit = (avail - min_left_content - gap).max(min_inline);
        let width = ((avail as f32 * FILTER_INLINE_SHARE).round() as i32)
            .clamp(min_inline, max_inline)
            .min(max_fit);
        (false, right_bound - width, width)
    } else {
        (true, left_bound, (right_bound - left_bound).max(1))
    };
    let rect = Rect::new(bar_x, pad_y, bar_w.max(1), height);
    FilterBarLayout {
        rect,
        clear_rect: filter_clear_rect(rect),
        replaces_title,
    }
}

/// Hit-tests `point` (desktop coordinates) against `bar` inside `space`.
pub(crate) fn filter_bar_hit(
    space: &Space,
    layout: FilterBarLayout,
    point: Point,
) -> Option<FilterBarHit> {
    let local = Point::new(point.x - space.rect().x, point.y - space.rect().y);
    if !layout.rect.contains(local) {
        return None;
    }
    if layout.clear_rect.contains(local) {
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
        id: SpaceId,
        layout: FilterBarLayout,
    ) -> Option<FilterBarVisual> {
        let bar = self.bars.get(&id)?;
        Some(FilterBarVisual {
            rect: layout.rect,
            clear_rect: layout.clear_rect,
            replaces_title: layout.replaces_title,
            text: bar.edit.clone(),
            focused: self.focused == Some(id),
            clear_hovered: self.clear_hovered == Some(id),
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
    /// Content rect for `space` in desktop coordinates.
    pub(super) fn space_content_rect(&self, space: &Space) -> Rect {
        space.content_rect_when(self.is_effectively_folded(space.id))
    }

    pub(super) fn title_bar_chrome(&self, id: SpaceId) -> Option<TitleBarChrome> {
        let space = self.config.desktop.space(id)?;
        Some(TitleBarChrome {
            has_back: self.is_browsed(id),
            has_icon: space.is_lens() || !space.icon().is_none(),
            has_tabs: space.tab().is_some(),
            fold_button: space.theme(&self.config.theme).fold_button,
            locked: space.locked(),
        })
    }

    /// Geometry of space `id`'s open inline filter bar inside its title bar, or
    /// `None` when closed, folded, or suppressed by an inline title rename.
    pub(super) fn filter_bar_layout_for(&self, id: SpaceId) -> Option<FilterBarLayout> {
        if !self.filter.is_open(id) || self.is_effectively_folded(id) || self.is_renaming_title(id)
        {
            return None;
        }
        let space = self.config.desktop.space(id)?;
        let chrome = self.title_bar_chrome(id)?;
        Some(filter_bar_layout(
            space.rect().width,
            space.title_height,
            chrome,
        ))
    }

    pub(super) fn filter_bar_visual_for(&self, id: SpaceId) -> Option<FilterBarVisual> {
        let layout = self.filter_bar_layout_for(id)?;
        self.filter.visual_for(id, layout)
    }

    /// Hit-tests `point` (desktop coordinates) against space `id`'s open
    /// filter bar, yielding to any resize border underneath.
    pub(super) fn filter_bar_hit_at(&self, id: SpaceId, point: Point) -> Option<FilterBarHit> {
        let layout = self.filter_bar_layout_for(id)?;
        let space = self.config.desktop.space(id)?;
        if space.resize_edges_at(point, RESIZE_BORDER) != ResizeEdges::NONE {
            return None;
        }
        filter_bar_hit(space, layout, point)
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

    /// Opens space `id`'s filter bar (unless already focused) and types `ch` into
    /// it. Used when `WindowSettings.type_to_filter` is on.
    pub(super) fn type_into_filter_bar(&mut self, ui: &mut Ui, id: SpaceId, ch: char) {
        let Some((previous, action)) = self.type_into_filter_state(id, ch) else {
            return;
        };
        if let Some(prev) = previous {
            self.refresh_surface(ui, prev);
        }
        match action {
            FilterKeyAction::Noop => {}
            FilterKeyAction::Repaint(target) => {
                Self::set_timer(ui, Timer::Caret, CARET_BLINK_MS);
                self.refresh_space(ui, target);
            }
            FilterKeyAction::Unfocus(target) => {
                if !self.captures_text_input() {
                    Self::clear_timer(ui, Timer::Caret);
                }
                self.refresh_space(ui, target);
            }
            FilterKeyAction::Activate(Some(item)) => {
                self.open_item(ui, item);
            }
            FilterKeyAction::Activate(None) => {}
        }
    }

    /// Claims a left press on space `id`'s inline filter bar or its `×` button.
    pub(super) fn filter_bar_clicked(&mut self, ui: &mut Ui, id: SpaceId, point: Point) -> bool {
        let Some(hit) = self.filter_bar_hit_at(id, point) else {
            return false;
        };
        match hit {
            FilterBarHit::Clear => {
                self.pointer.filter_clear_press = Some(id);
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
    pub(super) fn open_filter_state(&mut self, id: SpaceId) -> Option<Option<Surface>> {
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

    fn type_into_filter_state(
        &mut self,
        id: SpaceId,
        ch: char,
    ) -> Option<(Option<Surface>, FilterKeyAction)> {
        if self.edit.is_active() || self.is_effectively_folded(id) || ch.is_whitespace() {
            return None;
        }
        let previous = if self.filter.focused == Some(id) {
            None
        } else {
            self.open_filter_state(id)?
        };
        let action = self.apply_filter_key_state(EditKey::Char(ch))?;
        Some((previous, action))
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
    use plinth_config::{Config, ConfigStore};
    use plinth_core::source::FolderEntry;
    use plinth_core::{CloudStatus, Command, ItemKind, SpaceView, ViewMode};

    use crate::fixtures::{add_item, apply, create_lens, create_space, sync_lens};

    use super::*;

    fn test_app_with_items(names: &[&str]) -> (App, SpaceId) {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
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
        let space = app.config.desktop.space(id).unwrap();
        assert!(bar.focused);
        assert!(bar.rect.y >= 0 && bar.rect.bottom() <= space.title_height);
        assert_eq!(app.space_content_rect(space), space.content_rect());
    }

    #[test]
    fn filtering_composes_over_lens_and_closing_restores_scroll() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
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
        let layout = app.filter_bar_layout_for(id).unwrap();
        let space = app.config.desktop.space(id).unwrap();

        assert_eq!(
            app.filter_bar_hit_at(id, layout.rect.center()),
            Some(FilterBarHit::Input)
        );
        assert_eq!(
            app.filter_bar_hit_at(id, layout.clear_rect.center()),
            Some(FilterBarHit::Clear)
        );
        assert_eq!(
            app.filter_bar_hit_at(
                id,
                Point::new(layout.rect.center().x, space.title_height + 12)
            ),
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
        assert!(app.filter_bar_visual_for(id).is_none());
        app.filter.remove(id);
        assert!(!app.filter.is_open(id));
    }

    #[test]
    fn an_equal_length_lens_listing_replaces_matches_and_drops_vanished_selection() {
        use plinth_core::Extensions;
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

    #[test]
    fn inline_layout_places_beside_title_when_wide_and_replaces_when_narrow() {
        let wide = filter_bar_layout(
            480,
            28,
            TitleBarChrome {
                has_back: true,
                has_icon: true,
                has_tabs: false,
                fold_button: FoldButtonVisibility::Always,
                locked: true,
            },
        );
        assert!(!wide.replaces_title);
        let back = back_button_rect(28);
        let icon = title_icon_rect_after(28, Some(back));
        let right_limit = title_right_limit(480, 28, FoldButtonVisibility::Always, true);
        assert!(wide.rect.x > icon.right());
        assert_eq!(wide.rect.right(), right_limit);
        assert!(wide.rect.y >= 0 && wide.rect.bottom() <= 28);
        assert!(wide.rect.contains(wide.clear_rect.center()));

        let narrow = filter_bar_layout(
            220,
            28,
            TitleBarChrome {
                has_back: false,
                has_icon: true,
                has_tabs: false,
                fold_button: FoldButtonVisibility::OnHover,
                locked: false,
            },
        );
        assert!(narrow.replaces_title);
        let narrow_icon = title_icon_rect_after(28, None);
        let narrow_right = title_right_limit(220, 28, FoldButtonVisibility::OnHover, false);
        assert!(narrow.rect.x > narrow_icon.right());
        assert_eq!(narrow.rect.right(), narrow_right);
    }

    #[test]
    fn merged_tab_group_shrinks_tabs_beside_filter_and_hides_when_narrow() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let first = create_space(&mut app.config.desktop, "One", Rect::new(0, 0, 480, 200));
        let second = create_space(&mut app.config.desktop, "Two", Rect::new(40, 40, 480, 200));
        apply(
            &mut app.config.desktop,
            Command::MergeSpaces {
                source: second,
                target: first,
                index: usize::MAX,
            },
        );
        let active = app.config.desktop.space(first).unwrap().id;
        app.open_filter_state(active);
        let filter = app.filter_bar_layout_for(active).unwrap();
        assert!(!filter.replaces_title);
        let tabs = app.title_tab_layout(active).unwrap();
        assert!(tabs.bar.right() < filter.rect.x);

        let metrics = plinth_core::view_layout::ViewMetrics::for_grid(app.config.desktop.layout);
        apply(
            &mut app.config.desktop,
            Command::ResizeSpace {
                id: active,
                edges: ResizeEdges {
                    right: true,
                    ..ResizeEdges::NONE
                },
                to: Point::new(210, 200),
                metrics,
            },
        );
        let narrow_filter = app.filter_bar_layout_for(active).unwrap();
        assert!(narrow_filter.replaces_title);
        assert!(app.title_tab_layout(active).is_none());
    }

    #[test]
    fn inline_title_rename_suppresses_filter_bar_without_losing_query() {
        let (mut app, id) = test_app_with_items(&["alpha.txt", "beta.txt"]);
        app.open_filter_state(id);
        app.apply_filter_key_state(EditKey::Char('b'));
        let layout = app.filter_bar_layout_for(id).unwrap();

        app.edit.begin(crate::app::rename::EditSession {
            surface: Surface::Space(id),
            target: crate::app::rename::EditTarget::Title,
            text: TextEdit::new("Notes"),
        });
        assert!(app.filter_bar_layout_for(id).is_none());
        assert_eq!(app.filter_bar_hit_at(id, layout.rect.center()), None);
        assert!(app.view_for(Surface::Space(id)).filter_bar.is_none());
        assert_eq!(app.type_into_filter_state(id, 'a'), None);

        let _ = app.edit.take();
        assert!(app.filter_bar_layout_for(id).is_some());
        assert_eq!(app.filter.active_query(id), Some("b"));
    }

    #[test]
    fn type_to_filter_opens_appends_and_ignores_whitespace_and_desktop() {
        let (mut app, id) = test_app_with_items(&["alpha.txt", "word.lnk", "workbench.lnk"]);
        app.config.window.type_to_filter = true;
        app.selection.enter(Surface::Space(id));

        // Leading whitespace is ignored so Spacebar does not open the filter.
        assert!(app.type_into_filter_state(id, ' ').is_none());
        assert!(!app.filter.is_open(id));

        // Consecutive typed characters before the hook updates append cleanly.
        assert!(app.type_into_filter_state(id, 'w').is_some());
        assert!(app.type_into_filter_state(id, 'o').is_some());
        assert!(app.type_into_filter_state(id, 'r').is_some());
        assert!(app.type_into_filter_state(id, 'd').is_some());
        assert_eq!(app.filter.active_query(id), Some("word"));
        assert_eq!(app.filter.projection(id).unwrap().matched_count(), 1);

        // Unfocusing and typing again replaces the old query (via SelectAll).
        app.apply_filter_key_state(EditKey::Blur);
        assert!(!app.filter.is_focused());
        assert!(app.type_into_filter_state(id, 'a').is_some());
        assert_eq!(app.filter.active_query(id), Some("a"));
        assert_eq!(app.filter.projection(id).unwrap().matched_count(), 1);

        // Folded spaces ignore type-to-filter.
        apply(&mut app.config.desktop, Command::ToggleFold { id });
        assert!(app.type_into_filter_state(id, 'b').is_none());
    }

    #[test]
    fn type_to_filter_respects_setting_and_settings_preview_isolation() {
        let (mut app, id) = test_app_with_items(&["alpha.txt", "word.lnk"]);
        app.selection.enter(Surface::Space(id));
        assert!(!app.committed_window().type_to_filter);

        // Unapplied Settings edits do not alter live typing behavior until Apply.
        app.settings_ui
            .set_windowless(Some(crate::settings::Session::new(&app.config)));
        app.config.window.type_to_filter = true;
        assert!(!app.committed_window().type_to_filter);

        app.settings_ui.set_windowless(None);
        assert!(app.committed_window().type_to_filter);
    }
}
