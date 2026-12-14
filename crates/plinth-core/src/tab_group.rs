//! Tab groups (D45 Phase 2): spaces whose titles share one title bar. A group
//! is no record of its own; it is the spaces that name it in their
//! `TabMembership`, so undo, save, and delete carry it with them. What keeps
//! it whole is here: one active member, at least two members, and one frame.

use std::collections::BTreeSet;

use crate::desktop::Desktop;
use crate::geometry::Rect;
use crate::id::{GroupId, SpaceId};
use crate::layout::{GridSpec, position_items};
use crate::space::Space;
use crate::tabs::TabMembership;

impl Desktop {
    /// The members of `group`, in tab order: by `order`, then by their place
    /// in the space list.
    pub fn tab_members(&self, group: GroupId) -> Vec<SpaceId> {
        let mut members: Vec<(u16, usize, SpaceId)> = self
            .spaces
            .iter()
            .enumerate()
            .filter_map(|(index, space)| {
                let tab = space.tab.filter(|tab| tab.group == group)?;
                Some((tab.order, index, space.id))
            })
            .collect();
        members.sort_unstable();
        members.into_iter().map(|(.., id)| id).collect()
    }

    /// The member of `group` whose tab is shown.
    pub fn active_tab(&self, group: GroupId) -> Option<SpaceId> {
        self.spaces
            .iter()
            .find(|space| {
                space
                    .tab
                    .is_some_and(|tab| tab.group == group && tab.active)
            })
            .map(|space| space.id)
    }

    /// `id` and, when it is a tab, the rest of its group in tab order after
    /// it. What one member changes, every member shares.
    pub(crate) fn with_group(&self, id: SpaceId) -> Vec<SpaceId> {
        let mut spaces = vec![id];
        if let Some(tab) = self.space(id).and_then(Space::tab) {
            spaces.extend(
                self.tab_members(tab.group)
                    .into_iter()
                    .filter(|&member| member != id),
            );
        }
        spaces
    }

    /// Makes every tab group whole, for a config read from disk, which may
    /// have been edited by hand. A group of one dissolves. The first active
    /// member in tab order stays active, or the first member when none is.
    /// Orders are renumbered from 0, and every member takes the active
    /// member's frame.
    pub fn repair_tab_groups(&mut self) {
        for group in self.groups() {
            self.settle_group(group, None, None);
        }
    }

    /// The frame of every grouped space, taken before a command runs, so
    /// `keep_groups_whole` can tell which member it changed.
    pub(crate) fn group_frames(&self) -> Vec<(SpaceId, Frame)> {
        self.spaces
            .iter()
            .filter(|space| space.tab.is_some())
            .map(|space| (space.id, Frame::of(space)))
            .collect()
    }

    /// After a command, gives every member of each group the frame of the
    /// member the command changed (the active one first), and settles
    /// membership as `repair_tab_groups` does. A member whose size changed
    /// places its items again for `layout`.
    pub(crate) fn keep_groups_whole(&mut self, before: &[(SpaceId, Frame)], layout: GridSpec) {
        for group in self.groups() {
            let changed = |space: &Space| {
                before
                    .iter()
                    .find(|(id, _)| *id == space.id)
                    .is_some_and(|(_, frame)| *frame != Frame::of(space))
            };
            let members = self.tab_members(group);
            let changed: Vec<SpaceId> = members
                .iter()
                .copied()
                .filter(|&id| self.space(id).is_some_and(changed))
                .collect();
            let leader = self
                .active_tab(group)
                .filter(|active| changed.contains(active))
                .or_else(|| changed.first().copied());
            self.settle_group(group, leader, Some(layout));
        }
    }

    /// Before space `id` is deleted: if it is the shown tab, shows the tab
    /// after it, or the one before when it is last.
    pub(crate) fn hand_off_active_tab(&mut self, id: SpaceId) {
        let Some(tab) = self.space(id).and_then(Space::tab).filter(|tab| tab.active) else {
            return;
        };
        let members = self.tab_members(tab.group);
        let Some(position) = members.iter().position(|&member| member == id) else {
            return;
        };
        let neighbour = members.get(position + 1).or_else(|| {
            position
                .checked_sub(1)
                .and_then(|before| members.get(before))
        });
        if let Some(&neighbour) = neighbour {
            self.show_tab(tab.group, neighbour);
        }
    }

    /// Makes `id` the shown tab of `group`.
    pub(crate) fn show_tab(&mut self, group: GroupId, id: SpaceId) {
        for space in &mut self.spaces {
            if let Some(tab) = space.tab.as_mut().filter(|tab| tab.group == group) {
                tab.active = space.id == id;
            }
        }
    }

    /// Every group some space names.
    fn groups(&self) -> BTreeSet<GroupId> {
        self.spaces
            .iter()
            .filter_map(|space| space.tab.map(|tab| tab.group))
            .collect()
    }

    /// Makes `group` whole: dissolved if it has fewer than two members, else
    /// one active member, orders from 0, and every member in `leader`'s frame
    /// (the active member's when `None`).
    fn settle_group(&mut self, group: GroupId, leader: Option<SpaceId>, layout: Option<GridSpec>) {
        let members = self.tab_members(group);
        if members.len() < 2 {
            self.set_tab(&members, |_, _| None);
            return;
        }
        let active = members
            .iter()
            .copied()
            .find(|&id| {
                self.space(id)
                    .and_then(Space::tab)
                    .is_some_and(|tab| tab.active)
            })
            .unwrap_or(members[0]);
        self.set_tab(&members, |order, id| {
            Some(TabMembership {
                group,
                order,
                active: id == active,
            })
        });
        let Some(frame) = self.space(leader.unwrap_or(active)).map(Frame::of) else {
            return;
        };
        for &id in &members {
            if let Some(space) = self.space_mut(id) {
                frame.apply_to(space, layout);
            }
        }
    }

    /// Sets each of `members`' membership to what `tab` returns for its
    /// position and id.
    pub(crate) fn set_tab(
        &mut self,
        members: &[SpaceId],
        tab: impl Fn(u16, SpaceId) -> Option<TabMembership>,
    ) {
        for (position, &id) in members.iter().enumerate() {
            let order = u16::try_from(position).unwrap_or(u16::MAX);
            if let Some(space) = self.space_mut(id) {
                space.tab = tab(order, id);
            }
        }
    }
}

impl Space {
    /// Whether the space is a tab its group does not show, so it is not on
    /// screen and nothing that picks a space picks it.
    pub fn is_hidden_tab(&self) -> bool {
        self.tab.is_some_and(|tab| !tab.active)
    }
}

/// What the members of a group share: one window frame, so switching tabs
/// never moves, resizes, unfolds, or unlocks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Frame {
    rect: Rect,
    folded: bool,
    locked: bool,
    user_sized: bool,
    title_height: i32,
}

impl Frame {
    pub(crate) fn of(space: &Space) -> Self {
        Self {
            rect: space.rect,
            folded: space.folded,
            locked: space.locked,
            user_sized: space.user_sized,
            title_height: space.title_height,
        }
    }

    /// This frame, kept at its size from now on, as a space the user sized.
    pub(crate) fn keeping_size(self) -> Self {
        Self {
            user_sized: true,
            ..self
        }
    }

    /// Puts `space` in this frame. With a `layout`, a space whose size
    /// changed places its items again, since its columns follow its width.
    pub(crate) fn apply_to(self, space: &mut Space, layout: Option<GridSpec>) {
        if Self::of(space) == self {
            return;
        }
        let resized = space.rect.size() != self.rect.size();
        space.rect = self.rect;
        space.folded = self.folded;
        space.locked = self.locked;
        space.user_sized = self.user_sized;
        space.title_height = self.title_height;
        if let (true, Some(layout)) = (resized, layout) {
            position_items(space, layout);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn membership(group: u64, order: u16, active: bool) -> Option<TabMembership> {
        Some(TabMembership {
            group: GroupId(group),
            order,
            active,
        })
    }

    /// A desktop of spaces at distinct rects, each with the membership given.
    fn desktop_with(tabs: &[Option<TabMembership>]) -> (Desktop, Vec<SpaceId>) {
        let mut desktop = Desktop::new();
        let ids = tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let offset = index as i32 * 300;
                let id = desktop.add_space("S", Rect::new(offset, 0, 200, 150));
                desktop.space_mut(id).unwrap().tab = *tab;
                id
            })
            .collect();
        (desktop, ids)
    }

    fn tab_of(desktop: &Desktop, id: SpaceId) -> Option<TabMembership> {
        desktop.space(id).unwrap().tab()
    }

    #[test]
    fn members_sort_by_order_then_by_place_in_the_list() {
        let (desktop, ids) = desktop_with(&[
            membership(1, 2, false),
            membership(1, 0, true),
            membership(1, 2, false),
            None,
            membership(7, 0, true),
        ]);
        assert_eq!(desktop.tab_members(GroupId(1)), [ids[1], ids[0], ids[2]]);
        assert_eq!(desktop.tab_members(GroupId(7)), [ids[4]]);
        assert!(desktop.tab_members(GroupId(9)).is_empty());
        assert_eq!(desktop.active_tab(GroupId(1)), Some(ids[1]));
        assert_eq!(desktop.active_tab(GroupId(9)), None);
    }

    #[test]
    fn a_group_of_one_dissolves() {
        let (mut desktop, ids) = desktop_with(&[membership(1, 0, true), None]);
        desktop.repair_tab_groups();
        assert_eq!(tab_of(&desktop, ids[0]), None);
        assert_eq!(desktop.space(ids[0]).unwrap().rect().x, 0);
    }

    #[test]
    fn a_group_without_an_active_member_shows_its_first_tab() {
        let (mut desktop, ids) = desktop_with(&[membership(1, 5, false), membership(1, 3, false)]);
        desktop.repair_tab_groups();
        assert_eq!(desktop.active_tab(GroupId(1)), Some(ids[1]));
        assert_eq!(tab_of(&desktop, ids[1]), membership(1, 0, true));
        assert_eq!(tab_of(&desktop, ids[0]), membership(1, 1, false));
    }

    #[test]
    fn of_several_active_members_the_first_in_tab_order_stays_active() {
        let (mut desktop, ids) = desktop_with(&[
            membership(1, 1, true),
            membership(1, 0, false),
            membership(1, 2, true),
        ]);
        desktop.repair_tab_groups();
        let active: Vec<SpaceId> = ids
            .iter()
            .copied()
            .filter(|&id| tab_of(&desktop, id).is_some_and(|tab| tab.active))
            .collect();
        assert_eq!(active, [ids[0]]);
    }

    #[test]
    fn members_take_the_active_member_s_frame_and_orders_from_zero() {
        let (mut desktop, ids) = desktop_with(&[
            membership(1, 40, false),
            membership(1, 40, true),
            membership(1, 900, false),
        ]);
        {
            let active = desktop.space_mut(ids[1]).unwrap();
            active.folded = true;
            active.locked = true;
        }
        desktop.repair_tab_groups();
        let frame = desktop.space(ids[1]).unwrap().rect();
        for (order, &id) in ids.iter().enumerate() {
            let space = desktop.space(id).unwrap();
            assert_eq!(space.rect(), frame);
            assert!(space.folded && space.locked);
            assert_eq!(space.tab().unwrap().order, order as u16);
        }
    }

    #[test]
    fn groups_are_repaired_apart() {
        let (mut desktop, ids) = desktop_with(&[
            membership(1, 0, true),
            membership(2, 0, true),
            membership(1, 1, false),
            membership(3, 0, false),
        ]);
        desktop.repair_tab_groups();
        assert_eq!(desktop.tab_members(GroupId(1)), [ids[0], ids[2]]);
        assert_eq!(desktop.tab_members(GroupId(2)), []);
        assert_eq!(desktop.tab_members(GroupId(3)), []);
        assert_eq!(desktop.space(ids[2]).unwrap().rect().x, 0);
        assert_eq!(desktop.space(ids[1]).unwrap().rect().x, 300);
    }

    #[test]
    fn membership_round_trips_and_is_not_written_without_a_group() {
        let (desktop, _) = desktop_with(&[membership(4, 1, true), None]);
        let text = toml::to_string(&desktop).unwrap();
        assert_eq!(text.matches("[spaces.tab]").count(), 1, "{text}");
        let back: Desktop = toml::from_str(&text).unwrap();
        assert_eq!(back, desktop);
    }

    #[test]
    fn a_membership_missing_its_order_and_active_loads_with_defaults() {
        let space: Space = toml::from_str(
            "id = 3\ntitle = 'T'\nrect = { x = 0, y = 0, width = 10, height = 10 }\n\
             tab = { group = 8 }\n",
        )
        .unwrap();
        assert_eq!(space.tab(), membership(8, 0, false));
    }
}
