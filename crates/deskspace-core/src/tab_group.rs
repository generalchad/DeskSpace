//! Tab groups (D45 Phase 2): spaces whose titles share one title bar. A group
//! is no record of its own; it is the spaces that name it in their
//! `TabMembership`, so undo, save, and delete carry it with them. What keeps
//! it whole is here: one active member, at least two members, and one frame.

use std::collections::BTreeSet;

use crate::desktop::Desktop;
use crate::id::{GroupId, SpaceId};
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

    /// Makes every tab group whole, for a config read from disk, which may
    /// have been edited by hand. A group of one dissolves. The first active
    /// member in tab order stays active, or the first member when none is.
    /// Orders are renumbered from 0, and every member takes the active
    /// member's rect, fold, and lock, since they share one frame.
    pub fn repair_tab_groups(&mut self) {
        let groups: BTreeSet<GroupId> = self
            .spaces
            .iter()
            .filter_map(|space| space.tab.map(|tab| tab.group))
            .collect();
        for group in groups {
            let members = self.tab_members(group);
            if members.len() < 2 {
                self.set_tab(&members, |_, _| None);
                continue;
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
            let Some(frame) = self.space(active).map(Frame::of) else {
                continue;
            };
            self.set_tab(&members, |order, id| {
                Some(TabMembership {
                    group,
                    order,
                    active: id == active,
                })
            });
            for &id in &members {
                if let Some(space) = self.space_mut(id) {
                    frame.apply_to(space);
                }
            }
        }
    }

    /// Sets each of `members`' membership to what `tab` returns for its
    /// position and id.
    fn set_tab(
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

/// What the members of a group share: one window frame.
#[derive(Clone, Copy)]
struct Frame {
    rect: crate::geometry::Rect,
    folded: bool,
    locked: bool,
}

impl Frame {
    fn of(space: &Space) -> Self {
        Self {
            rect: space.rect,
            folded: space.folded,
            locked: space.locked,
        }
    }

    fn apply_to(self, space: &mut Space) {
        space.rect = self.rect;
        space.folded = self.folded;
        space.locked = self.locked;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Rect;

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
