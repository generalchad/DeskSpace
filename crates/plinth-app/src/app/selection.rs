//! `App` selection: the item selection, keyboard navigation, and
//! type-to-select, plus the `Selection` state they share.

use std::collections::HashSet;
use std::path::PathBuf;

use plinth_core::{ItemId, Rect, SpaceId};
use plinth_platform::{CheckBoxMode, NavDir, NavKey, Ui};

use crate::scene::item_label;

use super::{App, ScrollKey, Surface, Timer};

/// How long a type-to-select prefix lasts without another keystroke.
const TYPE_DELAY_MS: u32 = 900;

/// The item selection and the per-item marks that travel with it: the current
/// surface, the selected items, the Shift anchor, the keyboard focus, the cut
/// (ghosted) items, and the independent check-box ticks, plus the
/// type-to-select prefix and the outside-click watch. Grouping them gives
/// one "select only this item" and one "forget this item" in place of the
/// copies the pointer, clipboard, and file paths used to repeat.
#[derive(Debug, Default)]
pub(super) struct Selection {
    /// The surface the selection lives in, if any.
    pub(super) surface: Option<Surface>,
    /// Items selected in `surface`, in the order they were selected.
    pub(super) items: Vec<ItemId>,
    /// The item a Shift+click or Shift+arrow extends the selection from.
    pub(super) anchor: Option<ItemId>,
    /// The item with keyboard focus, drawn with a focus rectangle. Follows the
    /// selection, but Ctrl+arrow moves it on its own.
    pub(super) focused: Option<ItemId>,
    /// Items on the clipboard as a cut, shown ghosted until pasted.
    pub(super) cut: HashSet<ItemId>,
    /// Ticked items in independent item-check-box mode. Session-only.
    pub(super) checked: Vec<ItemId>,
    /// The keys typed so far for type-to-select, cleared by `Timer::Type`.
    typed: String,
    /// Whether the platform is reporting clicks outside spaces; kept on only
    /// while something is selected.
    watching_outside: bool,
}

impl Selection {
    /// Forgets the type-to-select prefix, so the next key starts a new search.
    pub(super) fn clear_typed(&mut self) {
        self.typed.clear();
    }

    /// Selects exactly `item` in `surface`, moving the anchor and focus to it,
    /// as a plain click does.
    pub(super) fn select_only(&mut self, surface: Surface, item: ItemId) {
        self.surface = Some(surface);
        self.items = vec![item];
        self.anchor = Some(item);
        self.focused = Some(item);
    }

    /// Selects `items` in `surface`, anchoring and focusing the first, as
    /// Ctrl+A or a paste does.
    pub(super) fn select_items(&mut self, surface: Surface, items: Vec<ItemId>) {
        self.surface = Some(surface);
        self.anchor = items.first().copied();
        self.focused = self.anchor;
        self.items = items;
    }

    /// Makes `surface` current and returns the surface it replaced, if it was
    /// another, which needs repainting.
    ///
    /// A selection lives in one surface, as each Explorer window has its own,
    /// so entering another drops the items, anchor, focus, and independent
    /// ticks. Kept, a Ctrl+click in a second space added to items the first
    /// no longer drew, and Delete, Copy, and Cut then acted on those unseen
    /// items too; ticks are the operand in independent mode, so they go too.
    pub(super) fn enter(&mut self, surface: Surface) -> Option<Surface> {
        let previous = self.surface.replace(surface);
        if previous == Some(surface) {
            return None;
        }
        self.clear_items();
        self.checked.clear();
        previous
    }

    /// Moves the anchor and focus to `item`, as a Shift/Ctrl click does before
    /// it extends or toggles the selection.
    pub(super) fn focus(&mut self, item: ItemId) {
        self.anchor = Some(item);
        self.focused = Some(item);
    }

    /// Clears the selected items and focus, keeping the surface and anchor, as
    /// clicking empty content does.
    pub(super) fn deselect(&mut self) {
        self.items.clear();
        self.focused = None;
    }

    /// Clears the selected items, the anchor, and the focus, keeping the
    /// surface.
    pub(super) fn clear_items(&mut self) {
        self.items.clear();
        self.anchor = None;
        self.focused = None;
    }

    /// Clears the whole selection, surface included.
    pub(super) fn clear(&mut self) {
        let _ = self.take();
    }

    /// Clears the selection and reports the surface that showed it, when one
    /// did, so it can be repainted.
    pub(super) fn take(&mut self) -> Option<Surface> {
        let surface = self.surface.take();
        let had = !self.items.is_empty();
        self.clear_items();
        had.then_some(surface).flatten()
    }

    /// Drops `item` from every per-item mark after it is removed or its file
    /// is gone.
    pub(super) fn forget(&mut self, item: ItemId) {
        self.items.retain(|selected| *selected != item);
        if self.anchor == Some(item) {
            self.anchor = None;
        }
        if self.focused == Some(item) {
            self.focused = None;
        }
        self.cut.remove(&item);
        self.checked.retain(|checked| *checked != item);
    }

    pub(super) fn is_selected(&self, item: ItemId) -> bool {
        self.items.contains(&item)
    }

    /// Adds `item` to the selection, or removes it if it was already selected.
    pub(super) fn toggle(&mut self, item: ItemId) {
        if let Some(index) = self.items.iter().position(|entry| *entry == item) {
            self.items.remove(index);
        } else {
            self.items.push(item);
        }
    }

    /// Ticks or unticks `item` in the independent check-box set.
    pub(super) fn toggle_checked(&mut self, item: ItemId) {
        if let Some(index) = self.checked.iter().position(|entry| *entry == item) {
            self.checked.remove(index);
        } else {
            self.checked.push(item);
        }
    }

    /// Replaces the selected items, keeping the surface, anchor, and focus, as
    /// extending a range does.
    pub(super) fn replace_items(&mut self, items: Vec<ItemId>) {
        self.items = items;
    }

    /// Replaces the selection with a rubber-band result: the surface, the
    /// items, no anchor, and the last item focused.
    pub(super) fn rubber_band(&mut self, surface: Surface, items: Vec<ItemId>) {
        self.items = items;
        self.surface = Some(surface);
        self.anchor = None;
        self.focused = self.items.last().copied();
    }

    /// Clears the selected items, keeping the surface, anchor, and focus, as
    /// starting a space resize does.
    pub(super) fn clear_selected(&mut self) {
        self.items.clear();
    }

    /// Drops `hidden` items from the selection and the ticks, as folding their
    /// group does.
    pub(super) fn drop_items(&mut self, hidden: &[ItemId]) {
        if hidden.is_empty() {
            return;
        }
        self.retain_items(|item| !hidden.contains(&item));
    }

    pub(super) fn retain_items(&mut self, keep: impl Fn(ItemId) -> bool) {
        self.items.retain(|&item| keep(item));
        self.checked.retain(|&item| keep(item));
        self.focused = self.focused.filter(|&item| keep(item));
        self.anchor = self.anchor.filter(|&item| keep(item));
    }
}

impl App {
    /// Clears the item selection, as clicking elsewhere does in Explorer.
    /// The space that showed it needs a new scene, and so does a space that
    /// only had focus when its scroll bar auto-hides with it.
    pub(super) fn clear_selection(&mut self, ui: &mut Ui) {
        let focused = self.selection.surface;
        if let Some(surface) = self.selection.take() {
            self.refresh_surface(ui, surface);
        } else if let Some(Surface::Space(id)) = focused
            && self.theme_for(id).auto_hide_scroll_bar
        {
            self.refresh_surface(ui, Surface::Space(id));
        }
    }

    /// Asks for outside clicks only while there is something for them to
    /// clear, because watching them hooks every mouse event in the session.
    pub(super) fn sync_outside_watch(&mut self, ui: &mut Ui) {
        let wanted = !self.selection.items.is_empty()
            || self.edit.is_active()
            || self.filter.is_focused()
            || self.selection.surface.is_some()
            || self.peek.is_active();
        if wanted != self.selection.watching_outside {
            ui.watch_outside_clicks(wanted);
            self.selection.watching_outside = wanted;
        }
    }

    /// Selects every item in the current surface, as Ctrl+A does.
    pub(super) fn select_all_in_space(&mut self, ui: &mut Ui) {
        let Some(surface) = self.selection.surface else {
            return;
        };
        let ids: Vec<ItemId> = self
            .surface_shown_items(surface)
            .iter()
            .map(|item| item.id)
            .collect();
        if ids.is_empty() {
            return;
        }
        self.selection.select_items(surface, ids);
        self.refresh_surface(ui, surface);
    }

    /// Scrolls the current space as Home, End, PageUp, or PageDown does.
    pub(super) fn scroll_current_space(&mut self, ui: &mut Ui, key: ScrollKey) {
        let Some(Surface::Space(id)) = self.selection.surface else {
            return;
        };
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        let Some(layout) = self.view_layout(id) else {
            return;
        };
        let content = self.space_content_rect(space);
        let max = layout.max_scroll(content.size());
        let page = layout.viewport(content.size()).max(1);
        let current = self.scroll_of(id);
        let offset = match key {
            ScrollKey::Home => 0,
            ScrollKey::End => max,
            ScrollKey::PageUp => current - page,
            ScrollKey::PageDown => current + page,
        };
        let offset = offset.clamp(0, max);
        if offset == current {
            return;
        }
        self.view_cache.set_scroll(id, offset);
        // The items moved under a still cursor, so the hovered one changed.
        self.pointer.clear_hover_on(Surface::Space(id));
        self.refresh_space(ui, id);
    }

    /// Type-to-select (or type-to-filter when `WindowSettings.type_to_filter`
    /// is enabled on a space): appends `ch` to the prefix buffer and selects the
    /// next item whose label starts with it, wrapping around, or opens the
    /// space's inline filter bar.
    pub(super) fn on_typed(&mut self, ui: &mut Ui, ch: char) {
        if self.edit.is_active() {
            return;
        }
        let Some(surface) = self.selection.surface else {
            return;
        };
        if let Surface::Space(id) = surface
            && self.committed_window().type_to_filter
        {
            self.type_into_filter_bar(ui, id, ch);
            return;
        }
        self.selection.typed.push(ch);
        Self::set_timer(ui, Timer::Type, TYPE_DELAY_MS);
        let show_extensions = self.shows_extensions(surface);
        let shown = self.surface_shown_items(surface);
        let labels: Vec<String> = shown
            .iter()
            .map(|item| item_label(item, show_extensions))
            .collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let current = self
            .selection
            .items
            .last()
            .and_then(|item| shown.iter().position(|entry| entry.id == *item));
        let start = current.map_or(0, |index| index + 1);
        let Some(index) = next_prefix_match(&labels, &self.selection.typed, start) else {
            return;
        };
        let Some(item) = shown.get(index).map(|entry| entry.id) else {
            return;
        };
        self.selection.select_only(surface, item);
        if let Surface::Space(id) = surface {
            self.scroll_item_into_view(id, item);
        }
        self.refresh_surface(ui, surface);
    }

    /// Arrow-key navigation: move the selection the nearest item in that
    /// direction, extend it (Shift), or move the focus only (Ctrl), then bring
    /// the item into view.
    pub(super) fn on_navigate(&mut self, ui: &mut Ui, key: NavKey) {
        let Some(surface) = self.selection.surface else {
            return;
        };
        let (ids, cells): (Vec<ItemId>, Vec<Rect>) =
            self.surface_cells(surface).into_iter().unzip();
        let current = self
            .selection
            .focused
            .or_else(|| self.selection.items.last().copied())
            .and_then(|item| ids.iter().position(|entry| *entry == item));
        // A first arrow with nothing focused picks the first item.
        let target = match current {
            Some(index) => match next_in_direction(&cells, index, key.dir) {
                Some(index) => index,
                None => return,
            },
            None => 0,
        };
        let Some(item) = ids.get(target).copied() else {
            return;
        };
        if key.focus {
            // Move the focus rectangle only; the selection stays.
            self.selection.focused = Some(item);
        } else if key.extend {
            self.selection.focused = Some(item);
            self.extend_selection(surface, item);
        } else {
            self.selection.select_only(surface, item);
        }
        if let Surface::Space(id) = surface {
            self.scroll_item_into_view(id, item);
        }
        self.refresh_surface(ui, surface);
    }

    /// Brings `item` into the content area by adjusting the scroll offset.
    pub(super) fn scroll_item_into_view(&mut self, id: SpaceId, item: ItemId) {
        let Some(layout) = self.view_layout(id) else {
            return;
        };
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        let Some(index) = space.items().iter().position(|entry| entry.id == item) else {
            return;
        };
        let content = self.space_content_rect(space).size();
        let scroll = self.view_cache.scroll_of(id);
        if let Some(offset) = layout.scroll_to_show(index, scroll, content) {
            self.view_cache.set_scroll(id, offset);
        }
    }

    /// Selects every item between the anchor and `item` in the space's order,
    /// as a Shift+click does.
    pub(super) fn extend_selection(&mut self, surface: Surface, item: ItemId) {
        let Some(anchor) = self.selection.anchor else {
            self.selection.replace_items(vec![item]);
            return;
        };
        let shown = self.surface_shown_items(surface);
        let index = |target| shown.iter().position(|entry| entry.id == target);
        let (Some(a), Some(b)) = (index(anchor), index(item)) else {
            self.selection.replace_items(vec![item]);
            return;
        };
        let (start, end) = if a <= b { (a, b) } else { (b, a) };
        let selected: Vec<ItemId> = shown[start..=end].iter().map(|entry| entry.id).collect();
        self.selection.replace_items(selected);
    }

    /// The items an item operation acts on: the independent tick set when
    /// check boxes are separate and any are ticked, otherwise the selection.
    pub(super) fn active_items(&self) -> Vec<ItemId> {
        // Ticks can only be made in a space that shows check boxes, so any
        // left over in independent mode are the operand.
        let independent = self.system.shell().check_boxes == CheckBoxMode::Independent;
        if independent && !self.selection.checked.is_empty() {
            self.selection.checked.clone()
        } else {
            self.selection.items.clone()
        }
    }

    /// The items a drag started on `item` moves: the active set when it
    /// includes `item`, otherwise just `item`.
    pub(super) fn drag_items(&self, item: ItemId) -> Vec<ItemId> {
        let active = self.active_items();
        if active.contains(&item) {
            active
        } else {
            vec![item]
        }
    }

    /// The files the item menu or Properties opened on `item` acts on: those
    /// of the items a drag from there would move, `item`'s first, because
    /// the shell takes a menu's verbs from its first item.
    pub(super) fn operand_paths(&self, item: ItemId) -> Vec<PathBuf> {
        pointed_first(self.drag_items(item), item)
            .into_iter()
            .filter_map(|id| self.config.desktop.item(id))
            .map(|entry| entry.path.clone())
            .collect()
    }
}

/// `items` with `item` moved to the front, the rest in their order.
fn pointed_first(mut items: Vec<ItemId>, item: ItemId) -> Vec<ItemId> {
    if let Some(index) = items.iter().position(|entry| *entry == item) {
        items[..=index].rotate_right(1);
    }
    items
}

/// The selection a rubber-band rectangle produces: `base` when additive, plus
/// every item whose cell intersects `rect`.
pub(super) fn marquee_selection(
    cells: &[(ItemId, Rect)],
    rect: Rect,
    additive: bool,
    base: &[ItemId],
) -> Vec<ItemId> {
    let mut selection = if additive { base.to_vec() } else { Vec::new() };
    for (item, cell) in cells {
        if cell.intersects(rect) && !selection.contains(item) {
            selection.push(*item);
        }
    }
    selection
}

/// The index of the item nearest `current` in `dir`, from cell rects.
/// Candidates must lie strictly in that direction; the smallest primary-axis
/// distance wins, breaking ties by the cross-axis distance. `None` at the edge
/// of the grid.
fn next_in_direction(cells: &[Rect], current: usize, dir: NavDir) -> Option<usize> {
    let origin = cells.get(current)?.center();
    let mut best: Option<(i32, i32, usize)> = None;
    for (index, cell) in cells.iter().enumerate() {
        if index == current {
            continue;
        }
        let center = cell.center();
        let (dx, dy) = (center.x - origin.x, center.y - origin.y);
        let (primary, cross) = match dir {
            NavDir::Left if dx < 0 => (-dx, dy.abs()),
            NavDir::Right if dx > 0 => (dx, dy.abs()),
            NavDir::Up if dy < 0 => (-dy, dx.abs()),
            NavDir::Down if dy > 0 => (dy, dx.abs()),
            _ => continue,
        };
        if best.is_none_or(|(best_primary, best_cross, _)| {
            (primary, cross) < (best_primary, best_cross)
        }) {
            best = Some((primary, cross, index));
        }
    }
    best.map(|(_, _, index)| index)
}

/// The index of the next label that starts with `prefix`, searching from
/// `start` and wrapping to the beginning, case-insensitively. `None` when
/// nothing matches. Drives type-to-select.
fn next_prefix_match(labels: &[&str], prefix: &str, start: usize) -> Option<usize> {
    if prefix.is_empty() || labels.is_empty() {
        return None;
    }
    let prefix = prefix.to_lowercase();
    let count = labels.len();
    (0..count)
        .map(|offset| (start + offset) % count)
        .find(|index| labels[*index].to_lowercase().starts_with(&prefix))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    use plinth_config::{Config, ConfigStore};
    use plinth_platform::ShellDisplay;

    fn app_with_selection(space: Option<SpaceId>, item: Option<ItemId>) -> App {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        app.selection.surface = space.map(Surface::Space);
        app.selection.items = item.into_iter().collect();
        app
    }

    #[test]
    fn rubber_band_replaces_the_selection_and_focus() {
        let mut selection = Selection {
            surface: Some(Surface::Space(SpaceId(9))),
            items: vec![ItemId(1)],
            anchor: Some(ItemId(1)),
            focused: Some(ItemId(1)),
            ..Selection::default()
        };
        selection.rubber_band(Surface::Space(SpaceId(2)), vec![ItemId(3), ItemId(4)]);
        assert_eq!(selection.surface, Some(Surface::Space(SpaceId(2))));
        assert_eq!(selection.items, vec![ItemId(3), ItemId(4)]);
        assert_eq!(selection.anchor, None);
        assert_eq!(selection.focused, Some(ItemId(4)));
    }

    #[test]
    fn replace_items_keeps_the_surface_anchor_and_focus() {
        let mut selection = Selection {
            surface: Some(Surface::Desktop),
            items: vec![ItemId(1)],
            anchor: Some(ItemId(1)),
            focused: Some(ItemId(2)),
            ..Selection::default()
        };
        selection.replace_items(vec![ItemId(5), ItemId(6)]);
        assert_eq!(selection.surface, Some(Surface::Desktop));
        assert_eq!(selection.items, vec![ItemId(5), ItemId(6)]);
        assert_eq!(selection.anchor, Some(ItemId(1)));
        assert_eq!(selection.focused, Some(ItemId(2)));
        // Clearing the selected items leaves the anchor and focus alone.
        selection.clear_selected();
        assert!(selection.items.is_empty());
        assert_eq!(selection.anchor, Some(ItemId(1)));
        assert_eq!(selection.focused, Some(ItemId(2)));
    }

    #[test]
    fn type_to_select_matches_a_prefix_and_wraps() {
        let labels = ["Apple", "Banana", "Berry", "Cherry"];
        assert_eq!(next_prefix_match(&labels, "b", 0), Some(1));
        assert_eq!(next_prefix_match(&labels, "be", 0), Some(2));
        // Searching from the current item finds it again; from after the last
        // match it wraps to the first.
        assert_eq!(next_prefix_match(&labels, "b", 2), Some(2));
        assert_eq!(next_prefix_match(&labels, "b", 3), Some(1), "wraps");
        assert_eq!(next_prefix_match(&labels, "c", 0), Some(3));
        assert_eq!(
            next_prefix_match(&labels, "C", 0),
            Some(3),
            "case-insensitive"
        );
        assert_eq!(next_prefix_match(&labels, "z", 0), None);
        assert_eq!(next_prefix_match(&labels, "", 0), None);
        assert_eq!(next_prefix_match(&[], "a", 0), None);
        // Repeated typing of the same letter cycles through the matches.
        assert_eq!(next_prefix_match(&labels, "b", 1), Some(1));
    }

    #[test]
    fn navigation_picks_the_nearest_aligned_item() {
        // A 2x2 grid of cell centers: 0 1 / 2 3.
        let cells = [
            Rect::new(-50, -50, 100, 100),
            Rect::new(50, -50, 100, 100),
            Rect::new(-50, 50, 100, 100),
            Rect::new(50, 50, 100, 100),
        ];
        assert_eq!(next_in_direction(&cells, 0, NavDir::Right), Some(1));
        assert_eq!(next_in_direction(&cells, 1, NavDir::Left), Some(0));
        assert_eq!(next_in_direction(&cells, 0, NavDir::Down), Some(2));
        assert_eq!(next_in_direction(&cells, 3, NavDir::Up), Some(1));
        assert_eq!(next_in_direction(&cells, 2, NavDir::Right), Some(3));
        // The edges of the grid go nowhere.
        assert_eq!(next_in_direction(&cells, 0, NavDir::Left), None);
        assert_eq!(next_in_direction(&cells, 1, NavDir::Right), None);
        assert_eq!(next_in_direction(&cells, 0, NavDir::Up), None);
        assert_eq!(next_in_direction(&cells, 3, NavDir::Down), None);
        assert_eq!(next_in_direction(&[], 0, NavDir::Right), None);
    }

    #[test]
    fn navigation_prefers_the_aligned_neighbor() {
        let cells = [
            Rect::new(-50, -50, 100, 100), // 0: center (0, 0)
            Rect::new(50, -10, 100, 100),  // 1: diagonal to the right
            Rect::new(50, -50, 100, 100),  // 2: aligned to the right
        ];
        assert_eq!(next_in_direction(&cells, 0, NavDir::Right), Some(2));
        // Both are below, but 1 is nearer vertically than 2.
        assert_eq!(next_in_direction(&cells, 0, NavDir::Down), Some(1));
    }

    #[test]
    fn arrows_follow_a_view_layouts_rows_and_columns() {
        let mode = plinth_core::ViewMode::SmallIcons;
        let metrics = plinth_core::ViewMetrics::for_view(
            &plinth_core::SpaceView::default().with_mode(mode),
            plinth_core::GridSpec::default(),
            1.0,
            100,
        );
        let layout =
            plinth_core::ViewLayout::new(mode, plinth_core::Size::new(640, 400), 7, metrics);
        let cells: Vec<Rect> = (0..7).map(|index| layout.rect(index)).collect();
        assert_eq!(next_in_direction(&cells, 0, NavDir::Right), Some(1));
        assert_eq!(next_in_direction(&cells, 2, NavDir::Right), None);
        assert_eq!(next_in_direction(&cells, 1, NavDir::Down), Some(4));
        assert_eq!(next_in_direction(&cells, 4, NavDir::Up), Some(1));
        assert_eq!(next_in_direction(&cells, 6, NavDir::Up), Some(3));
    }

    #[test]
    fn arrows_move_down_a_list_column_and_right_to_the_next() {
        let metrics = plinth_core::ViewMetrics {
            cell: plinth_core::Size::new(100, 50),
            gap: 10,
            padding: 12,
            header: 0,
            group_header: 30,
        };
        let layout = plinth_core::ViewLayout::new(
            plinth_core::ViewMode::List,
            plinth_core::Size::new(360, 160),
            7,
            metrics,
        );
        let cells: Vec<Rect> = (0..7).map(|index| layout.rect(index)).collect();
        // Two rows per column: 0 1 | 2 3 | 4 5 | 6.
        assert_eq!(next_in_direction(&cells, 0, NavDir::Down), Some(1));
        assert_eq!(next_in_direction(&cells, 1, NavDir::Down), None);
        assert_eq!(next_in_direction(&cells, 1, NavDir::Right), Some(3));
        assert_eq!(next_in_direction(&cells, 3, NavDir::Right), Some(5));
        assert_eq!(next_in_direction(&cells, 4, NavDir::Left), Some(2));
        assert_eq!(next_in_direction(&cells, 5, NavDir::Left), Some(3));
        assert_eq!(next_in_direction(&cells, 6, NavDir::Left), Some(4));
    }

    #[test]
    fn entering_another_surface_starts_an_empty_selection_there() {
        let (one, two) = (Surface::Space(SpaceId(1)), Surface::Space(SpaceId(2)));
        let mut selection = Selection::default();
        assert_eq!(selection.enter(one), None, "nothing was current");
        selection.toggle(ItemId(1));
        selection.toggle(ItemId(2));
        selection.focus(ItemId(2));
        selection.toggle_checked(ItemId(1));

        assert_eq!(selection.enter(one), None, "the same surface keeps it");
        assert_eq!(selection.items, vec![ItemId(1), ItemId(2)]);
        assert_eq!(selection.checked, vec![ItemId(1)]);

        assert_eq!(selection.enter(two), Some(one), "the old one repaints");
        assert!(selection.items.is_empty());
        assert!(selection.checked.is_empty(), "ticks stay with their space");
        assert_eq!((selection.anchor, selection.focused), (None, None));
    }

    #[test]
    fn ctrl_clicks_in_two_spaces_leave_only_the_second_spaces_items_to_act_on() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let first = fixtures::create_space(&mut app.config.desktop, "A", Rect::new(0, 0, 300, 300));
        let second =
            fixtures::create_space(&mut app.config.desktop, "B", Rect::new(400, 0, 300, 300));
        let a1 = fixtures::add_item(&mut app.config.desktop, first, "C:/missing/a1.txt");
        let a2 = fixtures::add_item(&mut app.config.desktop, first, "C:/missing/a2.txt");
        let b1 = fixtures::add_item(&mut app.config.desktop, second, "C:/missing/b1.txt");

        // Ctrl+click two items in the first space, then one in the second,
        // as `begin_interaction` does for each press.
        for (space, item) in [(first, a1), (first, a2), (second, b1)] {
            app.selection.enter(Surface::Space(space));
            app.selection.toggle(item);
            app.selection.focus(item);
        }

        assert_eq!(app.selection.surface, Some(Surface::Space(second)));
        assert_eq!(app.active_items(), vec![b1], "Delete and Copy see only b1");
    }

    #[test]
    fn independent_checks_are_the_operand() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        app.system.set_shell(ShellDisplay {
            check_boxes: CheckBoxMode::Independent,
            ..ShellDisplay::default()
        });
        app.selection.items = vec![ItemId(1)];
        app.selection.checked = vec![ItemId(2), ItemId(3)];
        assert_eq!(app.active_items(), vec![ItemId(2), ItemId(3)]);
        // With nothing ticked the selection is used.
        app.selection.checked.clear();
        assert_eq!(app.active_items(), vec![ItemId(1)]);
    }

    #[test]
    fn the_item_pointed_at_leads_and_the_rest_keep_their_order() {
        let items = || vec![ItemId(1), ItemId(2), ItemId(3)];
        assert_eq!(
            pointed_first(items(), ItemId(3)),
            [ItemId(3), ItemId(1), ItemId(2)]
        );
        assert_eq!(pointed_first(items(), ItemId(1)), items());
        assert_eq!(
            pointed_first(items(), ItemId(9)),
            items(),
            "an item outside the set is not added"
        );
    }

    #[test]
    fn a_menu_on_a_selected_item_covers_the_selection_and_elsewhere_one_item() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = fixtures::create_space(&mut app.config.desktop, "S", Rect::new(0, 0, 400, 400));
        let path = |name: &str| format!("C:/missing/{name}.lnk");
        let [a, b, c] = ["a", "b", "c"]
            .map(|name| fixtures::add_item(&mut app.config.desktop, id, &path(name)));
        app.selection.select_items(Surface::Space(id), vec![a, b]);

        let paths = |item| -> Vec<String> {
            app.operand_paths(item)
                .iter()
                .map(|file| file.to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(
            paths(b),
            [path("b"), path("a")],
            "the item pointed at first"
        );
        assert_eq!(paths(c), [path("c")], "an unselected item stands alone");
    }

    #[test]
    fn independent_ticks_are_what_a_menu_on_a_ticked_item_covers() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        app.system.set_shell(ShellDisplay {
            check_boxes: CheckBoxMode::Independent,
            ..ShellDisplay::default()
        });
        let id = fixtures::create_space(&mut app.config.desktop, "S", Rect::new(0, 0, 400, 400));
        let [a, b, c] = ["a", "b", "c"].map(|name| {
            fixtures::add_item(&mut app.config.desktop, id, &format!("C:/missing/{name}"))
        });
        app.selection.select_only(Surface::Space(id), a);
        app.selection.checked = vec![b, c];
        assert_eq!(app.operand_paths(c).len(), 2, "the ticks, as Delete sees");
        assert_eq!(app.operand_paths(a).len(), 1, "the selection is not ticked");
    }

    #[test]
    fn ctrl_click_toggles_and_shift_click_selects_a_range() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = fixtures::create_space(&mut app.config.desktop, "S", Rect::new(0, 0, 400, 400));
        for n in 1..=4 {
            fixtures::add_item(&mut app.config.desktop, id, &format!("C:/missing/{n}.txt"));
        }
        app.selection.surface = Some(Surface::Space(id));
        // Ctrl+click builds a selection and toggles items off again.
        app.selection.toggle(ItemId(1));
        app.selection.toggle(ItemId(3));
        assert_eq!(app.selection.items, vec![ItemId(1), ItemId(3)]);
        app.selection.toggle(ItemId(1));
        assert_eq!(app.selection.items, vec![ItemId(3)]);
        // Shift+click extends from the anchor across the space's order.
        app.selection.anchor = Some(ItemId(1));
        app.extend_selection(Surface::Space(id), ItemId(4));
        assert_eq!(
            app.selection.items,
            vec![ItemId(1), ItemId(2), ItemId(3), ItemId(4)]
        );
    }

    #[test]
    fn taking_a_selection_reports_the_space_to_repaint() {
        let mut app = app_with_selection(Some(SpaceId(2)), Some(ItemId(5)));
        assert_eq!(app.selection.take(), Some(Surface::Space(SpaceId(2))));
        assert_eq!(
            (app.selection.surface, app.selection.items.len()),
            (None, 0)
        );
        // Nothing is left to clear, so nothing needs repainting.
        assert_eq!(app.selection.take(), None);
    }

    #[test]
    fn a_space_without_a_selected_item_needs_no_repaint() {
        let mut app = app_with_selection(Some(SpaceId(2)), None);
        assert_eq!(app.selection.take(), None);
        assert_eq!(app.selection.surface, None);
    }

    #[test]
    fn marquee_selects_intersecting_cells() {
        let cells = [
            (ItemId(1), Rect::new(0, 0, 10, 10)),
            (ItemId(2), Rect::new(20, 0, 10, 10)),
            (ItemId(3), Rect::new(0, 20, 10, 10)),
        ];
        assert_eq!(
            marquee_selection(&cells, Rect::new(5, 5, 20, 20), false, &[]),
            vec![ItemId(1), ItemId(2), ItemId(3)]
        );
        // A rectangle away from every cell selects nothing.
        assert!(marquee_selection(&cells, Rect::new(100, 100, 5, 5), false, &[]).is_empty());
        // Additive keeps the base selection and appends new hits.
        assert_eq!(
            marquee_selection(&cells, Rect::new(0, 0, 6, 6), true, &[ItemId(2)]),
            vec![ItemId(2), ItemId(1)]
        );
    }
}
