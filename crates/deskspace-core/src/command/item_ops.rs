//! Commands that add, remove, move, reorder, and rename items in spaces.

use std::collections::HashMap;
use std::path::PathBuf;

use super::{CommandOutcome, hold_kept_order};
use crate::desktop::Desktop;
use crate::geometry::Rect;
use crate::id::{ItemId, SpaceId};
use crate::item::{Item, ItemFacts};
use crate::layout::{GridSpec, position_items};
use crate::space::Space;

impl Desktop {
    pub(super) fn apply_add_item(
        &mut self,
        space: SpaceId,
        path: PathBuf,
        facts: ItemFacts,
        layout: GridSpec,
        bounds: Rect,
    ) -> CommandOutcome {
        match self.space(space) {
            None => return CommandOutcome::NotFound,
            // A lens mirrors its folder; a new item is a file operation there.
            Some(target) if target.is_lens() => return CommandOutcome::Rejected,
            Some(_) => {}
        }
        let item = Item::new(self.take_item_id(), path, facts);
        self.add_item(space, item);
        self.rearrange(space, layout, bounds);
        CommandOutcome::Applied
    }

    pub(super) fn apply_remove_item(&mut self, id: ItemId, layout: GridSpec) -> CommandOutcome {
        let Some(source) = self.space_containing(id) else {
            return CommandOutcome::NotFound;
        };
        self.remove_item(id);
        self.close_gap(source, layout);
        CommandOutcome::Applied
    }

    pub(super) fn apply_move_item(
        &mut self,
        id: ItemId,
        target: SpaceId,
        layout: GridSpec,
        bounds: Rect,
    ) -> CommandOutcome {
        if self.item(id).is_none() {
            return CommandOutcome::NotFound;
        }
        let Some(target_space) = self.space(target) else {
            return CommandOutcome::NotFound;
        };
        // A lens is a view of its folder: moving an item into or out of it is a
        // file move through the shell, not a model change (ROADMAP D3).
        if target_space.is_lens() {
            return CommandOutcome::Rejected;
        }
        let source = self.space_containing(id);
        if source.is_some_and(|source| self.space(source).is_some_and(Space::is_lens)) {
            return CommandOutcome::Rejected;
        }
        if !self.move_item(id, target) {
            return CommandOutcome::Rejected;
        }
        self.rearrange(target, layout, bounds);
        if let Some(source) = source {
            self.close_gap(source, layout);
        }
        CommandOutcome::Applied
    }

    pub(super) fn apply_reorder_item(
        &mut self,
        id: ItemId,
        index: usize,
        layout: GridSpec,
    ) -> CommandOutcome {
        let Some(source) = self.space_containing(id) else {
            return CommandOutcome::NotFound;
        };
        self.with_space(source, |space| {
            if space.order_is_fixed() {
                return CommandOutcome::Rejected;
            }
            let Some(current) = space.items.iter().position(|item| item.id == id) else {
                return CommandOutcome::NotFound;
            };
            if index >= space.items.len() {
                return CommandOutcome::Rejected;
            }
            if index != current {
                let item = space.items.remove(current);
                space.items.insert(index, item);
                position_items(space, layout);
            }
            CommandOutcome::Applied
        })
    }

    /// Moves the items of `ids` that share the first one's space to `index`,
    /// keeping their relative order.
    pub(super) fn apply_reorder_items(
        &mut self,
        ids: &[ItemId],
        index: usize,
        layout: GridSpec,
    ) -> CommandOutcome {
        let Some(&first) = ids.first() else {
            return CommandOutcome::Rejected;
        };
        let Some(source) = self.space_containing(first) else {
            return CommandOutcome::NotFound;
        };
        self.with_space(source, |space| {
            if space.order_is_fixed() {
                return CommandOutcome::Rejected;
            }
            let moving: Vec<Item> = space
                .items
                .extract_if(.., |item| ids.contains(&item.id))
                .collect();
            if moving.is_empty() {
                return CommandOutcome::Rejected;
            }
            let index = index.min(space.items.len());
            space.items.splice(index..index, moving);
            position_items(space, layout);
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_rename_item(
        &mut self,
        id: ItemId,
        path: PathBuf,
        label: String,
        layout: GridSpec,
    ) -> CommandOutcome {
        let Some(source) = self.space_containing(id) else {
            return CommandOutcome::NotFound;
        };
        self.with_space(source, |space| {
            let Some(index) = space.items.iter().position(|item| item.id == id) else {
                return CommandOutcome::NotFound;
            };
            let item = &mut space.items[index];
            item.path = path;
            item.label = label;
            // A rename can change where a kept sort puts the item.
            if space.keeps_sorted() {
                space.view.sort.move_into_order(&mut space.items, index);
                position_items(space, layout);
            }
            CommandOutcome::Applied
        })
    }

    /// Writes the facts that changed without a new item, then restores a kept
    /// sort. Any other space keeps its order and positions.
    pub(super) fn apply_refresh_item_facts(
        &mut self,
        space: SpaceId,
        facts: &[(ItemId, ItemFacts)],
        layout: GridSpec,
    ) -> CommandOutcome {
        match self.space(space) {
            None => return CommandOutcome::NotFound,
            // A lens's listing owns its facts; a refresh here would fight it.
            Some(target) if target.is_lens() => return CommandOutcome::Rejected,
            Some(_) => {}
        }
        // Looked up per item, so a batch for a whole space costs one pass over
        // its items rather than a scan for each. A batch can name an item that
        // has since gone, which no item then asks for, and the last of two
        // entries for one item wins, as when they were applied in order.
        let facts: HashMap<ItemId, ItemFacts> = facts.iter().copied().collect();
        self.with_space(space, |space| {
            let mut changed = false;
            for item in &mut space.items {
                let Some(facts) = facts.get(&item.id) else {
                    continue;
                };
                if item.size == facts.size
                    && item.modified == facts.modified
                    && item.created == facts.created
                    && item.compressed == facts.compressed
                    && item.encrypted == facts.encrypted
                    && item.cloud_status == facts.cloud_status
                {
                    continue;
                }
                item.size = facts.size;
                item.modified = facts.modified;
                item.created = facts.created;
                item.compressed = facts.compressed;
                item.encrypted = facts.encrypted;
                item.cloud_status = facts.cloud_status;
                changed = true;
            }
            if !changed {
                return CommandOutcome::Rejected;
            }
            if hold_kept_order(space) {
                position_items(space, layout);
            }
            CommandOutcome::Applied
        })
    }
}
