use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::desktop_layer::DesktopLayer;
use crate::geometry::Rect;
use crate::id::{GroupId, ItemId, SpaceId};
use crate::item::Item;
use crate::layout::{GridSpec, position_items};
use crate::lens_build::{ITEM_ID_BLOCK, ItemIdBlock};
use crate::space::{Revision, Space, SpaceLook};
use crate::theme::Theme;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Desktop {
    #[serde(default)]
    pub(crate) spaces: Vec<Space>,
    /// The desktop's loose items, outside any space (ROADMAP D7).
    #[serde(default)]
    pub(crate) layer: DesktopLayer,
    /// The global grid. It is a setting, not model state, so it is public
    /// rather than behind a `Command`: the settings window edits, previews,
    /// and cancels it as it does the global `Theme`, it is not undoable, and
    /// every `Command` is applied against a layout passed in
    /// (`apply_with_layout`) rather than reading it.
    #[serde(default)]
    pub layout: GridSpec,
    /// The highest space id handed out this session.
    #[serde(skip)]
    space_high_water: HighWater,
    /// The highest item id handed out this session, in a space or the layer.
    #[serde(skip)]
    item_high_water: HighWater,
    /// The highest tab group id handed out this session.
    #[serde(skip)]
    group_high_water: HighWater,
    /// Item lists a command replaced, for the app to free off the UI thread.
    #[serde(skip)]
    retired: Retired,
    /// Monotonic clock for `Space::items_revision`, kept on `Desktop` so undo
    /// and redo (`RestoreSpaces`) always assign a fresh revision that cannot
    /// collide with an earlier cached one.
    #[serde(skip)]
    items_revision_clock: Revision,
}

/// Item lists waiting to be freed. Freeing a big lens's list takes longer than
/// a frame's budget, so a command leaves it here rather than dropping it. Like
/// `HighWater`, it is bookkeeping, and never makes two desktops unequal.
#[derive(Debug, Clone, Default)]
struct Retired(Vec<Vec<Item>>);

impl PartialEq for Retired {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Retired {}

/// The highest id handed out this session, so an id freed by a delete is not
/// given to a newer space or item, and an undo can put the old one back
/// (ROADMAP D11). It is bookkeeping, not model state: it is never saved, it
/// starts at 0 after a load (the ids present cover what came before), and it
/// never makes two desktops unequal.
#[derive(Debug, Clone, Copy, Default)]
struct HighWater(u64);

impl PartialEq for HighWater {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for HighWater {}

impl Desktop {
    pub fn new() -> Self {
        Self::default()
    }

    /// The id the next new space gets: above every id present and every id
    /// handed out this session. A peek; `take_space_id` hands it out.
    pub fn next_space_id(&self) -> SpaceId {
        let present = self
            .spaces
            .iter()
            .map(|space| space.id.0)
            .max()
            .unwrap_or(0);
        SpaceId(present.max(self.space_high_water.0) + 1)
    }

    /// The id the next new item gets, in a space or the layer: above every id
    /// present and every id handed out this session. A peek; `take_item_id`
    /// hands it out.
    pub fn next_item_id(&self) -> ItemId {
        let space_max = self
            .spaces
            .iter()
            .flat_map(|space| space.items.iter())
            .map(|item| item.id.0)
            .max()
            .unwrap_or(0);
        let layer_max = self
            .layer
            .items()
            .iter()
            .map(|item| item.id.0)
            .max()
            .unwrap_or(0);
        ItemId(space_max.max(layer_max).max(self.item_high_water.0) + 1)
    }

    pub(crate) fn take_space_id(&mut self) -> SpaceId {
        let id = self.next_space_id();
        self.space_high_water.0 = id.0;
        id
    }

    /// The id for a new tab group: above every group present and every one
    /// handed out this session, so undo never brings back a group whose id a
    /// newer one took.
    pub(crate) fn take_group_id(&mut self) -> GroupId {
        let present = self
            .spaces
            .iter()
            .filter_map(|space| space.tab.map(|tab| tab.group.0))
            .max()
            .unwrap_or(0);
        let id = GroupId(present.max(self.group_high_water.0) + 1);
        self.group_high_water.0 = id.0;
        id
    }

    pub(crate) fn take_item_id(&mut self) -> ItemId {
        let id = self.next_item_id();
        self.item_high_water.0 = id.0;
        id
    }

    /// Reserves a block of item ids for a watch's worker, which names new lens
    /// items where it cannot reach this model. Only bookkeeping changes, so
    /// this is no `Command`.
    pub fn reserve_item_ids(&mut self) -> ItemIdBlock {
        let next = self.next_item_id().0;
        let end = next.saturating_add(ITEM_ID_BLOCK);
        self.item_high_water.0 = end - 1;
        ItemIdBlock { next, end }
    }

    pub(crate) fn retire_items(&mut self, items: Vec<Item>) {
        if !items.is_empty() {
            self.retired.0.push(items);
        }
    }

    /// Takes the item lists commands have replaced, to free off the UI thread.
    pub fn take_retired_items(&mut self) -> Vec<Vec<Item>> {
        std::mem::take(&mut self.retired.0)
    }

    /// Raises the high-water marks to cover `space` and its items, which came
    /// from outside the allocator (a restore), so deleting them again does
    /// not free their ids.
    pub(crate) fn note_ids(&mut self, space: &Space) {
        self.space_high_water.0 = self.space_high_water.0.max(space.id.0);
        if let Some(tab) = space.tab {
            self.group_high_water.0 = self.group_high_water.0.max(tab.group.0);
        }
        let items = space.items.iter().map(|item| item.id.0);
        self.item_high_water.0 = items.fold(self.item_high_water.0, u64::max);
    }

    pub fn spaces(&self) -> &[Space] {
        &self.spaces
    }

    pub fn space(&self, id: SpaceId) -> Option<&Space> {
        self.spaces.iter().find(|space| space.id == id)
    }

    pub(crate) fn space_mut(&mut self, id: SpaceId) -> Option<&mut Space> {
        self.spaces.iter_mut().find(|space| space.id == id)
    }

    pub(crate) fn bump_items_revision(&mut self, id: SpaceId) {
        let next = self.items_revision_clock.bump();
        if let Some(space) = self.space_mut(id) {
            space.items_revision = next;
        }
    }

    pub fn space_containing(&self, id: ItemId) -> Option<SpaceId> {
        self.spaces
            .iter()
            .find(|space| space.contains_item(id))
            .map(|space| space.id)
    }

    /// The loose desktop layer: the items outside any space.
    pub fn layer(&self) -> &DesktopLayer {
        &self.layer
    }

    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.spaces
            .iter()
            .find_map(|space| space.item(id))
            .or_else(|| self.layer.item(id))
    }

    pub(crate) fn add_space(&mut self, title: impl Into<String>, rect: Rect) -> SpaceId {
        let id = self.take_space_id();
        self.spaces.push(Space::new(id, title, rect));
        id
    }

    pub(crate) fn remove_space(&mut self, id: SpaceId) -> Option<Space> {
        let index = self.spaces.iter().position(|space| space.id == id)?;
        Some(self.spaces.remove(index))
    }

    pub(crate) fn add_item(&mut self, space: SpaceId, item: Item) -> bool {
        match self.space_mut(space) {
            Some(target) => {
                target.push_item(item);
                true
            }
            None => false,
        }
    }

    pub(crate) fn remove_item(&mut self, item: ItemId) -> Option<Item> {
        for space in &mut self.spaces {
            if space.contains_item(item) {
                return space.remove_item(item);
            }
        }
        None
    }

    /// Moves `item` into `target`. Returns `false` without changing anything if
    /// the item or the target space does not exist, or the item is already there.
    pub(crate) fn move_item(&mut self, item: ItemId, target: SpaceId) -> bool {
        let Some(target_index) = self.spaces.iter().position(|space| space.id == target) else {
            return false;
        };
        if self.spaces[target_index].contains_item(item) {
            return false;
        }
        let Some(mut moved) = self.remove_item(item) else {
            return false;
        };
        moved.position = crate::geometry::Point::ZERO;
        self.spaces[target_index].push_item(moved);
        true
    }

    /// The number of items held by spaces. The desktop layer's loose items are
    /// deliberately excluded: they are the desktop's own, not organized into a
    /// space, so the tray tooltip counts only what Plinth manages
    /// (`DesktopLayer::item_count` counts the layer separately).
    pub fn space_item_count(&self) -> usize {
        self.spaces.iter().map(Space::item_count).sum()
    }

    /// The space on screen at `point`, the last one listed where several
    /// overlap. A tab its group does not show is never there.
    pub fn space_at(&self, point: crate::geometry::Point) -> Option<SpaceId> {
        self.spaces
            .iter()
            .rev()
            .find(|space| !space.is_hidden_tab() && space.visible_rect().contains(point))
            .map(|space| space.id)
    }

    /// Folds every space's per-space overrides from older files into a
    /// customized look (`Space::merge_legacy_overrides`). Returns whether any
    /// space changed, so the caller knows to save.
    pub fn merge_legacy_overrides(&mut self, global: &Theme, system_dark: bool) -> bool {
        let layout = self.layout;
        let mut merged = false;
        for space in &mut self.spaces {
            merged |= space.merge_legacy_overrides(global, &layout, system_dark);
        }
        merged
    }

    /// Resets every space loaded from a v1 file. v1 stored 210 as the fill
    /// alpha, which no later setting means, so it is dropped rather than
    /// merged into a custom look. v1 also stored absolute item positions that
    /// went stale when the space moved; positions are now space-relative grid
    /// cells, so the items are placed again.
    pub fn reset_v1_spaces(&mut self) {
        let layout = self.layout;
        for space in &mut self.spaces {
            space.clear_legacy_overrides();
            position_items(space, layout);
        }
    }

    /// Clamps every space's own look, so a hand-edited out-of-range setting
    /// cannot leave the settings window showing no choice selected.
    pub fn clamp_looks(&mut self) {
        for space in &mut self.spaces {
            space.look = space.look.take().map(SpaceLook::clamped);
            space.fold = space.fold.map(crate::fold::FoldSettings::clamped);
            space.animations = space.animations.map(crate::animation::Animations::clamped);
        }
    }

    /// Clamps every space's view settings (`SpaceView::clamped`) on load.
    pub fn clamp_space_views(&mut self) {
        for space in &mut self.spaces {
            space.view = std::mem::take(&mut space.view).clamped();
        }
    }

    /// Clamps every space's tab strip settings (`TabSettings::clamped`) on load.
    pub fn clamp_space_tabs(&mut self) {
        for space in &mut self.spaces {
            space.tabs = std::mem::take(&mut space.tabs).clamped();
        }
    }

    /// Caps every lens's filter lists (`FolderView::clamped`), so a
    /// hand-edited config cannot make listing a folder slow.
    pub fn clamp_lens_views(&mut self) {
        for space in &mut self.spaces {
            if let crate::source::SpaceSource::Folder(view) = &mut space.source {
                *view = std::mem::take(view).clamped();
            }
        }
    }

    /// Drops items a hand-edited file listed for a lens. Lens items are a live
    /// view of the folder and are never persisted (M4), so the next sync fills
    /// them again.
    pub fn clear_lens_items(&mut self) {
        for space in &mut self.spaces {
            if space.is_lens() && !space.items.is_empty() {
                space.items.clear();
                space.items_revision = self.items_revision_clock.bump();
            }
        }
    }

    /// Rewrites stored item paths from `old_root` to `new_root` when migrating
    /// a configuration's storage directory. Lenses mirror external folders and
    /// are left untouched.
    pub fn rewrite_item_path_prefix(&mut self, old_root: &Path, new_root: &Path) -> bool {
        let old_parts: Vec<_> = old_root.components().collect();
        if old_parts.is_empty() {
            return false;
        }
        let mut changed = false;
        for space in &mut self.spaces {
            if space.is_lens() {
                continue;
            }
            let mut space_changed = false;
            for item in &mut space.items {
                let item_parts: Vec<_> = item.path.components().collect();
                if item_parts.len() >= old_parts.len()
                    && old_parts
                        .iter()
                        .zip(item_parts.iter())
                        .all(|(a, b)| component_eq_ignore_ascii_case(*a, *b))
                {
                    let mut updated = new_root.to_path_buf();
                    for part in &item_parts[old_parts.len()..] {
                        updated.push(part.as_os_str());
                    }
                    item.path = updated;
                    space_changed = true;
                }
            }
            if space_changed {
                space.items_revision = self.items_revision_clock.bump();
                changed = true;
            }
        }
        changed
    }
}

fn component_eq_ignore_ascii_case(
    a: std::path::Component<'_>,
    b: std::path::Component<'_>,
) -> bool {
    use std::path::Component;
    match (a, b) {
        (Component::Prefix(a), Component::Prefix(b)) => a
            .as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.as_os_str().to_string_lossy()),
        (Component::RootDir, Component::RootDir)
        | (Component::CurDir, Component::CurDir)
        | (Component::ParentDir, Component::ParentDir) => true,
        (Component::Normal(a), Component::Normal(b)) => a
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::Item;
    use crate::item::ItemFacts;
    use crate::layout::GAP_RANGE;

    #[test]
    fn ids_increment_across_spaces() {
        let mut desktop = Desktop::new();
        let a = desktop.add_space("A", Rect::new(0, 0, 100, 100));
        let b = desktop.add_space("B", Rect::new(200, 0, 100, 100));
        assert_ne!(a, b);
        assert_eq!(desktop.spaces.len(), 2);
    }

    #[test]
    fn next_item_id_spans_spaces_and_the_layer() {
        let mut desktop = Desktop::new();
        let space = desktop.add_space("A", Rect::ZERO);
        desktop.add_item(
            space,
            Item::new(ItemId(5), "C:/missing/a.txt", ItemFacts::default()),
        );
        desktop.layer.push_item(Item::new(
            ItemId(9),
            "C:/missing/loose.txt",
            ItemFacts::default(),
        ));
        assert_eq!(desktop.next_item_id(), ItemId(10));
        assert!(desktop.item(ItemId(5)).is_some(), "space item is found");
        assert!(desktop.item(ItemId(9)).is_some(), "layer item is found");
    }

    #[test]
    fn handed_out_ids_do_not_make_desktops_unequal() {
        let mut desktop = Desktop::new();
        let id = desktop.add_space("A", Rect::ZERO);
        let saved = desktop.clone();
        desktop.remove_space(id);
        desktop.spaces.push(saved.spaces[0].clone());
        let reloaded = Desktop {
            spaces: saved.spaces.clone(),
            ..Desktop::default()
        };
        assert_eq!(desktop, saved);
        assert_eq!(reloaded, saved);
    }

    #[test]
    fn move_item_transfers_between_spaces() {
        let mut desktop = Desktop::new();
        let a = desktop.add_space("A", Rect::ZERO);
        let b = desktop.add_space("B", Rect::ZERO);
        let item = Item::new(desktop.next_item_id(), "file.txt", ItemFacts::default());
        let item_id = item.id;
        desktop.add_item(a, item);
        assert_eq!(desktop.space_containing(item_id), Some(a));
        assert!(desktop.move_item(item_id, b));
        assert_eq!(desktop.space_containing(item_id), Some(b));
    }

    #[test]
    fn move_item_to_missing_space_keeps_item() {
        let mut desktop = Desktop::new();
        let a = desktop.add_space("A", Rect::ZERO);
        let item = Item::new(desktop.next_item_id(), "file.txt", ItemFacts::default());
        let item_id = item.id;
        desktop.add_item(a, item);
        assert!(!desktop.move_item(item_id, SpaceId(999)));
        assert_eq!(desktop.space_containing(item_id), Some(a));
    }

    #[test]
    fn space_item_count_excludes_the_desktop_layer() {
        let mut desktop = Desktop::new();
        let space = desktop.add_space("A", Rect::ZERO);
        desktop.add_item(
            space,
            Item::new(ItemId(1), "in-space.txt", ItemFacts::default()),
        );
        desktop
            .layer
            .push_item(Item::new(ItemId(2), "loose.txt", ItemFacts::default()));
        assert_eq!(desktop.space_item_count(), 1);
        assert_eq!(desktop.layer().item_count(), 1);
    }

    #[test]
    fn folded_space_is_only_hit_on_its_title_bar() {
        let mut desktop = Desktop::new();
        let id = desktop.add_space("A", Rect::new(0, 0, 200, 200));
        desktop.space_mut(id).unwrap().folded = true;
        assert_eq!(
            desktop.space_at(crate::geometry::Point::new(10, 10)),
            Some(id)
        );
        assert_eq!(desktop.space_at(crate::geometry::Point::new(10, 100)), None);
    }

    #[test]
    fn clamp_looks_clamps_every_space() {
        let mut desktop = Desktop::new();
        let id = desktop.add_space("A", Rect::new(0, 0, 100, 100));
        desktop.space_mut(id).unwrap().look = Some(SpaceLook {
            theme: Theme {
                icon_size: 1,
                ..Theme::default()
            },
            gap: 999,
            padding: -10,
            ..SpaceLook::default()
        });
        desktop.clamp_looks();
        let look = desktop.space(id).unwrap().look.as_ref().unwrap();
        assert_eq!(look.theme.icon_size, crate::theme::ICON_SIZE_RANGE.0);
        assert_eq!(look.gap, GAP_RANGE.1);
        assert_eq!(look.padding, GAP_RANGE.0);
    }

    #[test]
    fn clamp_space_tabs_clamps_every_space() {
        let mut desktop = Desktop::new();
        let id = desktop.add_space("A", Rect::new(0, 0, 200, 200));
        desktop.space_mut(id).unwrap().tabs = crate::TabSettings {
            enabled: true,
            size: 250,
            orientation: crate::TabOrientation::Right,
            ..crate::TabSettings::default()
        };
        desktop.clamp_space_tabs();
        assert_eq!(
            desktop.space(id).unwrap().tabs().size,
            crate::TAB_SIZE_RANGE.1
        );
    }

    #[test]
    fn rewrite_item_path_prefix_updates_stored_items_only() {
        let mut desktop = Desktop::new();
        let normal = desktop.add_space("Normal", Rect::new(0, 0, 200, 200));
        desktop.add_item(
            normal,
            Item::new(
                ItemId(1),
                r"c:\Users\me\AppData\Local\DeskSpace\DeskSpace\data\storage\Notes.lnk",
                ItemFacts::default(),
            ),
        );
        desktop.add_item(
            normal,
            Item::new(ItemId(2), r"C:\Other\keep.txt", ItemFacts::default()),
        );
        let lens = desktop.add_space("Lens", Rect::new(220, 0, 200, 200));
        desktop.space_mut(lens).unwrap().source =
            crate::source::SpaceSource::Folder(crate::source::FolderView {
                path: std::path::PathBuf::from(
                    r"C:\Users\me\AppData\Local\DeskSpace\DeskSpace\data\storage",
                ),
                ..Default::default()
            });
        desktop.add_item(
            lens,
            Item::new(
                ItemId(3),
                r"C:\Users\me\AppData\Local\DeskSpace\DeskSpace\data\storage\inside.txt",
                ItemFacts::default(),
            ),
        );

        let old = Path::new(r"C:\Users\me\AppData\Local\DeskSpace\DeskSpace\data\storage");
        let new = Path::new(r"C:\Users\me\AppData\Local\Plinth\Plinth\data\storage");
        assert!(desktop.rewrite_item_path_prefix(old, new));

        let items = desktop.space(normal).unwrap().items();
        assert_eq!(
            items[0].path,
            Path::new(r"C:\Users\me\AppData\Local\Plinth\Plinth\data\storage\Notes.lnk")
        );
        assert_eq!(items[1].path, Path::new(r"C:\Other\keep.txt"));
        assert_eq!(
            desktop.space(lens).unwrap().items()[0].path,
            Path::new(r"C:\Users\me\AppData\Local\DeskSpace\DeskSpace\data\storage\inside.txt")
        );
        assert!(!desktop.rewrite_item_path_prefix(old, new));
    }
}
