//! Commands that create, remove, move, size, and restyle spaces.

use std::collections::HashSet;
use std::sync::Arc;

use super::{CommandOutcome, cap_to_bounds};
use crate::desktop::Desktop;
use crate::fold::FoldSettings;
use crate::geometry::{Point, Rect};
use crate::grouping::Grouping;
use crate::icon::SpaceIcon;
use crate::id::SpaceId;
use crate::item::Item;
use crate::layout::{
    GridSpec, arrange_space, clamp_to_bounds, fit_size, grid_size, position_items, resize_rect,
    resolve_collisions, snap_rect,
};
use crate::sort::SortRule;
use crate::source::{LensTitle, SpaceSource};
use crate::space::{ResizeEdges, Space, SpaceLook};
use crate::tabs::TabSettings;
use crate::view::SpaceView;
use crate::view_layout::ViewMetrics;

impl Desktop {
    pub(super) fn apply_create_space(
        &mut self,
        title: String,
        rect: Rect,
        locked: bool,
        icon: SpaceIcon,
        view: SpaceView,
        bounds: Rect,
    ) -> CommandOutcome {
        let rect = clamp_to_bounds(rect, bounds);
        let id = self.add_space(title, rect);
        if let Some(space) = self.space_mut(id) {
            space.locked = locked;
            space.icon = icon;
            space.view = view.clamped();
        }
        CommandOutcome::Applied
    }

    pub(super) fn apply_delete_space(&mut self, id: SpaceId) -> CommandOutcome {
        self.hand_off_active_tab(id);
        match self.remove_space(id) {
            Some(_) => CommandOutcome::Applied,
            None => CommandOutcome::NotFound,
        }
    }

    /// Removes every listed space first, then inserts the restored ones in
    /// index order, so each lands at the index it was recorded at while the
    /// spaces around it are as they were.
    pub(super) fn apply_restore_spaces(
        &mut self,
        mut spaces: Vec<(SpaceId, Option<(usize, Space)>)>,
        layout: GridSpec,
    ) -> CommandOutcome {
        if !self.can_restore(&spaces) {
            return CommandOutcome::Rejected;
        }
        for (id, state) in &mut spaces {
            let Some(removed) = self.remove_space(*id) else {
                continue;
            };
            let restored = state.as_mut().map(|(_, space)| space);
            let items = keep_lens_items(removed, restored, layout);
            self.retire_items(items);
        }
        spaces.sort_by_key(|(_, state)| state.as_ref().map(|(index, _)| *index));
        for (index, space) in spaces.into_iter().filter_map(|(_, state)| state) {
            self.note_ids(&space);
            let index = index.min(self.spaces.len());
            self.spaces.insert(index, space);
        }
        CommandOutcome::Applied
    }

    /// Whether `apply_restore_spaces` may apply `spaces`; see
    /// `Command::RestoreSpaces` for the rules.
    fn can_restore(&self, spaces: &[(SpaceId, Option<(usize, Space)>)]) -> bool {
        let listed: Vec<SpaceId> = spaces.iter().map(|(id, _)| *id).collect();
        let unique = listed
            .iter()
            .enumerate()
            .all(|(index, id)| !listed[..index].contains(id));
        let ids_match = spaces
            .iter()
            .all(|(id, state)| state.as_ref().is_none_or(|(_, space)| space.id == *id));
        if !unique || !ids_match {
            return false;
        }
        let mut restored = HashSet::new();
        spaces
            .iter()
            .filter_map(|(_, state)| state.as_ref())
            .flat_map(|(_, space)| space.items())
            .all(|item| {
                let held_elsewhere = self
                    .space_containing(item.id)
                    .is_some_and(|holder| !listed.contains(&holder));
                restored.insert(item.id) && !held_elsewhere && self.layer.item(item.id).is_none()
            })
    }

    pub(super) fn apply_rename_space(&mut self, id: SpaceId, title: String) -> CommandOutcome {
        self.with_space(id, |space| {
            space.title = title;
            if let SpaceSource::Folder(view) = &mut space.source {
                view.title = LensTitle::Custom;
            }
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_set_space_view(
        &mut self,
        id: SpaceId,
        view: SpaceView,
        layout: GridSpec,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            let view = view.clamped();
            let kept = space.keeps_sorted();
            let previous = space.view.sort;
            space.view = view;
            // Turning the choice on, or changing the rule it holds, sorts at
            // once, so a space never claims an order it does not hold. A lens
            // leaves it to the watch worker, which rebuilds the list.
            if space.keeps_sorted() && (space.view.sort != previous || !kept) && !space.is_lens() {
                space.view.sort.sort_items(&mut space.items);
                position_items(space, layout);
            }
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_set_space_tabs(
        &mut self,
        id: SpaceId,
        tabs: TabSettings,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            space.tabs = tabs.clamped();
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_set_space_page(&mut self, id: SpaceId, page: usize) -> CommandOutcome {
        self.with_space(id, |space| {
            space.current_page = page;
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_set_space_icon(&mut self, id: SpaceId, icon: SpaceIcon) -> CommandOutcome {
        self.with_space(id, |space| {
            space.icon = icon;
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_set_space_privacy(&mut self, id: SpaceId, on: bool) -> CommandOutcome {
        self.with_space(id, |space| {
            space.privacy = on;
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_set_space_exclude_capture(
        &mut self,
        id: SpaceId,
        on: bool,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            space.exclude_capture = on;
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_set_space_never_hide(&mut self, id: SpaceId, on: bool) -> CommandOutcome {
        self.with_space(id, |space| {
            space.never_hide = on;
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_move_space(
        &mut self,
        id: SpaceId,
        delta: Point,
        layout: GridSpec,
        bounds: Rect,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            if space.locked {
                return CommandOutcome::Rejected;
            }
            let moved = space.rect.offset(delta.x, delta.y);
            space.rect = clamp_to_bounds(snap_rect(moved, layout.snap), bounds);
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_set_space_rect(
        &mut self,
        id: SpaceId,
        rect: Rect,
        layout: GridSpec,
        bounds: Rect,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            if space.locked {
                return CommandOutcome::Rejected;
            }
            space.rect = clamp_to_bounds(snap_rect(rect, layout.snap), bounds);
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_place_space(
        &mut self,
        id: SpaceId,
        rect: Rect,
        resized: bool,
        layout: GridSpec,
        bounds: Rect,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            if space.locked || (resized && space.folded) {
                return CommandOutcome::Rejected;
            }
            let valid = if resized {
                Rect::new(rect.x, rect.y, rect.width.max(1), rect.height.max(1))
            } else {
                rect
            };
            space.rect = clamp_to_bounds(valid, bounds);
            if resized {
                space.user_sized = true;
                position_items(space, layout);
            }
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_resize_space(
        &mut self,
        id: SpaceId,
        edges: ResizeEdges,
        to: Point,
        metrics: ViewMetrics,
        layout: GridSpec,
        bounds: Rect,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            if space.locked || space.folded || !edges.any() {
                return CommandOutcome::Rejected;
            }
            let min = crate::snap::resize_min_size(space, metrics, layout);
            let resized = resize_rect(space.rect, edges, to, min, layout.snap, bounds);
            space.rect = if layout.fit_to_grid {
                crate::snap::fit_resized_rect(space, resized, edges, metrics, bounds)
            } else {
                resized
            };
            space.user_sized = true;
            position_items(space, layout);
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_fit_to_contents(
        &mut self,
        id: SpaceId,
        metrics: ViewMetrics,
        grouping: Option<Arc<Grouping>>,
        layout: GridSpec,
        bounds: Rect,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            if space.locked || space.is_lens() {
                return CommandOutcome::Rejected;
            }
            space.title_height = layout.title_height;
            let size = fit_size(space, metrics, grouping, layout, bounds);
            space.rect.width = size.width.min(bounds.width);
            space.rect.height = size.height.min(bounds.height);
            space.rect = clamp_to_bounds(space.rect, bounds);
            // A later reflow must not grow a capped grid past the work area.
            space.user_sized = !space.view.places_by_order()
                && (size.height > bounds.height
                    || space.rect.width < grid_size(space, layout).width);
            position_items(space, layout);
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_resume_auto_size(
        &mut self,
        id: SpaceId,
        layout: GridSpec,
        bounds: Rect,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            if space.locked {
                return CommandOutcome::Rejected;
            }
            space.user_sized = false;
            arrange_space(space, layout);
            cap_to_bounds(space, layout, bounds);
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_keep_size(&mut self, id: SpaceId) -> CommandOutcome {
        self.with_space(id, |space| {
            space.user_sized = true;
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_reflow(&mut self, id: SpaceId, layout: GridSpec) -> CommandOutcome {
        self.with_space(id, |space| {
            if space.locked {
                // A locked space keeps its size; the scale still reaches its
                // title height and item positions.
                space.title_height = layout.title_height;
                position_items(space, layout);
            } else {
                // `arrange_space` resizes auto spaces, reflows user-sized
                // ones, and applies the title height either way.
                arrange_space(space, layout);
            }
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_sort_space(
        &mut self,
        id: SpaceId,
        rule: SortRule,
        layout: GridSpec,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            space.view.sort = rule;
            rule.sort_items(&mut space.items);
            position_items(space, layout);
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_customize_space(
        &mut self,
        id: SpaceId,
        on: bool,
        seed: SpaceLook,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            if on && space.look.is_none() {
                space.look = Some(seed.clamped());
            }
            space.custom = on;
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_set_space_look(
        &mut self,
        id: SpaceId,
        custom: bool,
        look: Option<SpaceLook>,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            space.look = look.map(SpaceLook::clamped);
            space.custom = custom;
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_toggle_lock(&mut self, id: SpaceId) -> CommandOutcome {
        self.with_space(id, |space| {
            space.locked = !space.locked;
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_toggle_fold(&mut self, id: SpaceId) -> CommandOutcome {
        self.with_space(id, |space| {
            space.folded = !space.folded;
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_set_folded(&mut self, id: SpaceId, folded: bool) -> CommandOutcome {
        self.with_space(id, |space| {
            space.folded = folded;
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_set_space_fold(
        &mut self,
        id: SpaceId,
        fold: Option<FoldSettings>,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            space.fold = fold.map(FoldSettings::clamped);
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_set_space_animations(
        &mut self,
        id: SpaceId,
        animations: Option<crate::animation::Animations>,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            space.animations = animations.map(crate::animation::Animations::clamped);
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_auto_arrange(
        &mut self,
        id: SpaceId,
        layout: GridSpec,
        bounds: Rect,
    ) -> CommandOutcome {
        self.with_space(id, |space| {
            arrange_space(space, layout);
            if !space.locked {
                cap_to_bounds(space, layout, bounds);
            }
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_snap_all(&mut self, layout: GridSpec, bounds: Rect) -> CommandOutcome {
        for space in self.spaces.iter_mut().filter(|space| !space.locked) {
            space.rect = clamp_to_bounds(snap_rect(space.rect, layout.snap), bounds);
        }
        resolve_collisions(&mut self.spaces, layout.gap, bounds);
        CommandOutcome::Applied
    }
}

/// Gives `restored`, a lens undo brought back without items, the ones `removed`
/// holds if it shows the same folder, and returns the items nothing keeps: the
/// folder has not changed, so they are still right, and the lens's worker
/// builds a new list if its rules did. They are placed again if the size
/// changed, since a resized space flows them into other columns.
fn keep_lens_items(
    mut removed: Space,
    restored: Option<&mut Space>,
    layout: GridSpec,
) -> Vec<Item> {
    let items = std::mem::take(&mut removed.items);
    let Some(restored) = restored else {
        return if removed.is_lens() { items } else { Vec::new() };
    };
    if !restored.is_lens() {
        return Vec::new();
    }
    if removed.folder_view().map(|view| &view.path) != restored.folder_view().map(|view| &view.path)
    {
        return items;
    }
    restored.items = items;
    if removed.rect.size() != restored.rect.size() {
        position_items(restored, layout);
    }
    Vec::new()
}
