//! Commands that make, change, and break tab groups (D45 Phase 2). What a
//! group shares afterwards is kept by `Desktop::keep_groups_whole`, which
//! runs after every command.

use super::CommandOutcome;
use crate::desktop::Desktop;
use crate::geometry::Rect;
use crate::id::SpaceId;
use crate::layout::{GridSpec, clamp_to_bounds, position_items, snap_rect};
use crate::tab_group::Frame;
use crate::tabs::TabMembership;

impl Desktop {
    pub(super) fn apply_merge_spaces(
        &mut self,
        source: SpaceId,
        target: SpaceId,
        index: usize,
        layout: GridSpec,
    ) -> CommandOutcome {
        let (Some(from), Some(into)) = (self.space(source), self.space(target)) else {
            return CommandOutcome::NotFound;
        };
        let source_group = from.tab.map(|tab| tab.group);
        let target_group = into.tab.map(|tab| tab.group);
        let same_group = source_group.is_some() && source_group == target_group;
        if source == target || same_group || from.locked || into.locked {
            return CommandOutcome::Rejected;
        }
        let frame = Frame::of(into).keeping_size();
        let incoming = source_group.map_or_else(|| vec![source], |group| self.tab_members(group));
        let mut tabs = target_group.map_or_else(|| vec![target], |group| self.tab_members(group));
        let at = index.min(tabs.len());
        tabs.splice(at..at, incoming);
        let group = target_group.unwrap_or_else(|| self.take_group_id());
        self.set_tab(&tabs, |order, id| {
            Some(TabMembership {
                group,
                order,
                active: id == source,
            })
        });
        for &id in &tabs {
            if let Some(space) = self.space_mut(id) {
                frame.apply_to(space, Some(layout));
            }
        }
        CommandOutcome::Applied
    }

    pub(super) fn apply_detach_tab(
        &mut self,
        id: SpaceId,
        rect: Rect,
        layout: GridSpec,
        bounds: Rect,
    ) -> CommandOutcome {
        let Some(space) = self.space(id) else {
            return CommandOutcome::NotFound;
        };
        if space.tab.is_none() || space.locked {
            return CommandOutcome::Rejected;
        }
        self.hand_off_active_tab(id);
        let rect = clamp_to_bounds(snap_rect(rect, layout.snap), bounds);
        self.with_space(id, |space| {
            space.tab = None;
            let resized = space.rect.size() != rect.size();
            space.rect = rect;
            if resized {
                position_items(space, layout);
            }
            CommandOutcome::Applied
        })
    }

    pub(super) fn apply_select_tab(&mut self, id: SpaceId) -> CommandOutcome {
        let Some(space) = self.space(id) else {
            return CommandOutcome::NotFound;
        };
        let Some(tab) = space.tab() else {
            return CommandOutcome::Rejected;
        };
        self.show_tab(tab.group, id);
        CommandOutcome::Applied
    }

    pub(super) fn apply_reorder_tab(&mut self, id: SpaceId, index: usize) -> CommandOutcome {
        let Some(space) = self.space(id) else {
            return CommandOutcome::NotFound;
        };
        let Some(tab) = space.tab().filter(|_| !space.locked) else {
            return CommandOutcome::Rejected;
        };
        let mut tabs = self.tab_members(tab.group);
        tabs.retain(|&member| member != id);
        tabs.insert(index.min(tabs.len()), id);
        let active = self.active_tab(tab.group);
        self.set_tab(&tabs, |order, member| {
            Some(TabMembership {
                group: tab.group,
                order,
                active: Some(member) == active,
            })
        });
        CommandOutcome::Applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Command, Touched};
    use crate::geometry::Point;
    use crate::id::GroupId;
    use crate::space::Space;

    fn bounds() -> Rect {
        Rect::new(0, 0, 3200, 2000)
    }

    /// A desktop of `count` lone spaces, side by side, with different sizes.
    fn spaces(count: usize) -> (Desktop, Vec<SpaceId>) {
        let mut desktop = Desktop::new();
        let ids = (0..count)
            .map(|index| {
                let index = index as i32;
                desktop.add_space(
                    format!("S{index}"),
                    Rect::new(index * 640, 0, 320 + index * 32, 240),
                )
            })
            .collect();
        (desktop, ids)
    }

    fn apply(desktop: &mut Desktop, command: Command) -> CommandOutcome {
        desktop.apply(command, bounds())
    }

    fn merge(desktop: &mut Desktop, source: SpaceId, target: SpaceId, index: usize) {
        let outcome = apply(
            desktop,
            Command::MergeSpaces {
                source,
                target,
                index,
            },
        );
        assert_eq!(outcome, CommandOutcome::Applied);
    }

    fn shown(desktop: &Desktop, id: SpaceId) -> bool {
        desktop
            .space(id)
            .unwrap()
            .tab()
            .is_some_and(|tab| tab.active)
    }

    fn group_of(desktop: &Desktop, id: SpaceId) -> GroupId {
        desktop.space(id).unwrap().tab().unwrap().group
    }

    fn members(desktop: &Desktop, id: SpaceId) -> Vec<SpaceId> {
        desktop.tab_members(group_of(desktop, id))
    }

    /// Asserts every member of `id`'s group shares one frame.
    fn assert_one_frame(desktop: &Desktop, id: SpaceId) {
        let frames: Vec<Frame> = members(desktop, id)
            .iter()
            .map(|&member| Frame::of(desktop.space(member).unwrap()))
            .collect();
        assert!(
            frames.windows(2).all(|pair| pair[0] == pair[1]),
            "{frames:?}"
        );
    }

    #[test]
    fn merging_two_lone_spaces_starts_a_group_in_the_target_s_frame() {
        let (mut desktop, ids) = spaces(2);
        let target_rect = desktop.space(ids[0]).unwrap().rect();
        merge(&mut desktop, ids[1], ids[0], 1);
        assert_eq!(members(&desktop, ids[0]), [ids[0], ids[1]]);
        assert!(shown(&desktop, ids[1]));
        assert!(!shown(&desktop, ids[0]));
        assert_eq!(desktop.space(ids[1]).unwrap().rect(), target_rect);
        assert!(desktop.space(ids[1]).unwrap().user_sized);
        assert_one_frame(&desktop, ids[0]);
    }

    #[test]
    fn only_the_shown_tab_is_found_at_a_point() {
        let (mut desktop, ids) = spaces(2);
        merge(&mut desktop, ids[0], ids[1], 0);
        let inside = desktop.space(ids[1]).unwrap().rect().center();
        assert!(desktop.space(ids[1]).unwrap().is_hidden_tab());
        assert_eq!(desktop.space_at(inside), Some(ids[0]));
        apply(&mut desktop, Command::SelectTab { id: ids[1] });
        assert_eq!(desktop.space_at(inside), Some(ids[1]));
    }

    #[test]
    fn a_merge_inserts_at_its_index_and_past_the_end_appends() {
        let (mut desktop, ids) = spaces(4);
        merge(&mut desktop, ids[1], ids[0], 0);
        assert_eq!(members(&desktop, ids[0]), [ids[1], ids[0]]);
        merge(&mut desktop, ids[2], ids[0], 99);
        assert_eq!(members(&desktop, ids[0]), [ids[1], ids[0], ids[2]]);
        merge(&mut desktop, ids[3], ids[1], 1);
        assert_eq!(members(&desktop, ids[0]), [ids[1], ids[3], ids[0], ids[2]]);
    }

    #[test]
    fn a_group_merges_whole_in_its_own_order() {
        let (mut desktop, ids) = spaces(4);
        merge(&mut desktop, ids[1], ids[0], 1);
        merge(&mut desktop, ids[3], ids[2], 0);
        let old_group = group_of(&desktop, ids[2]);
        merge(&mut desktop, ids[2], ids[0], 1);
        assert_eq!(members(&desktop, ids[0]), [ids[0], ids[3], ids[2], ids[1]]);
        assert!(desktop.tab_members(old_group).is_empty());
        assert_eq!(desktop.active_tab(group_of(&desktop, ids[0])), Some(ids[2]));
        assert_one_frame(&desktop, ids[0]);
    }

    #[test]
    fn a_merge_is_refused_within_a_group_onto_itself_or_when_locked() {
        let (mut desktop, ids) = spaces(3);
        merge(&mut desktop, ids[1], ids[0], 1);
        let refused = |desktop: &mut Desktop, source, target| {
            apply(
                desktop,
                Command::MergeSpaces {
                    source,
                    target,
                    index: 0,
                },
            )
        };
        assert_eq!(
            refused(&mut desktop, ids[0], ids[1]),
            CommandOutcome::Rejected
        );
        assert_eq!(
            refused(&mut desktop, ids[2], ids[2]),
            CommandOutcome::Rejected
        );
        apply(&mut desktop, Command::ToggleLock { id: ids[2] });
        assert_eq!(
            refused(&mut desktop, ids[2], ids[0]),
            CommandOutcome::Rejected
        );
        assert_eq!(
            refused(&mut desktop, ids[0], ids[2]),
            CommandOutcome::Rejected
        );
        assert_eq!(
            refused(&mut desktop, SpaceId(99), ids[0]),
            CommandOutcome::NotFound
        );
    }

    #[test]
    fn a_new_group_never_takes_an_id_handed_out_this_session() {
        let (mut desktop, ids) = spaces(3);
        merge(&mut desktop, ids[1], ids[0], 1);
        let first = group_of(&desktop, ids[0]);
        apply(
            &mut desktop,
            Command::DetachTab {
                id: ids[1],
                rect: Rect::new(0, 640, 320, 240),
            },
        );
        merge(&mut desktop, ids[2], ids[0], 1);
        assert_ne!(group_of(&desktop, ids[0]), first);
    }

    #[test]
    fn detaching_from_a_pair_dissolves_it_and_places_the_tab() {
        let (mut desktop, ids) = spaces(2);
        merge(&mut desktop, ids[1], ids[0], 1);
        let outcome = apply(
            &mut desktop,
            Command::DetachTab {
                id: ids[1],
                rect: Rect::new(1283, 645, 200, 160),
            },
        );
        assert_eq!(outcome, CommandOutcome::Applied);
        assert_eq!(desktop.space(ids[0]).unwrap().tab(), None);
        assert_eq!(desktop.space(ids[1]).unwrap().tab(), None);
        assert_eq!(
            desktop.space(ids[1]).unwrap().rect(),
            Rect::new(1280, 640, 200, 160)
        );
    }

    #[test]
    fn detaching_the_shown_tab_shows_its_neighbour() {
        let (mut desktop, ids) = spaces(3);
        merge(&mut desktop, ids[1], ids[0], 1);
        merge(&mut desktop, ids[2], ids[0], 2);
        apply(&mut desktop, Command::SelectTab { id: ids[1] });
        apply(
            &mut desktop,
            Command::DetachTab {
                id: ids[1],
                rect: Rect::new(0, 640, 320, 240),
            },
        );
        assert_eq!(members(&desktop, ids[0]), [ids[0], ids[2]]);
        assert_eq!(desktop.active_tab(group_of(&desktop, ids[0])), Some(ids[2]));
        let orders: Vec<u16> = members(&desktop, ids[0])
            .iter()
            .map(|&id| desktop.space(id).unwrap().tab().unwrap().order)
            .collect();
        assert_eq!(orders, [0, 1]);
    }

    #[test]
    fn detaching_is_refused_for_a_lone_space_or_a_locked_group() {
        let (mut desktop, ids) = spaces(3);
        let detach = |desktop: &mut Desktop, id| {
            apply(
                desktop,
                Command::DetachTab {
                    id,
                    rect: Rect::new(0, 640, 320, 240),
                },
            )
        };
        assert_eq!(detach(&mut desktop, ids[2]), CommandOutcome::Rejected);
        assert_eq!(detach(&mut desktop, SpaceId(99)), CommandOutcome::NotFound);
        merge(&mut desktop, ids[1], ids[0], 1);
        apply(&mut desktop, Command::ToggleLock { id: ids[1] });
        assert_eq!(detach(&mut desktop, ids[0]), CommandOutcome::Rejected);
    }

    #[test]
    fn selecting_shows_one_tab() {
        let (mut desktop, ids) = spaces(3);
        merge(&mut desktop, ids[1], ids[0], 1);
        assert_eq!(
            apply(&mut desktop, Command::SelectTab { id: ids[0] }),
            CommandOutcome::Applied
        );
        assert!(shown(&desktop, ids[0]));
        assert!(desktop.space(ids[1]).unwrap().is_hidden_tab());
        assert_eq!(
            apply(&mut desktop, Command::SelectTab { id: ids[0] }),
            CommandOutcome::Applied
        );
        assert_eq!(
            apply(&mut desktop, Command::SelectTab { id: ids[2] }),
            CommandOutcome::Rejected
        );
        assert_eq!(
            apply(&mut desktop, Command::SelectTab { id: SpaceId(99) }),
            CommandOutcome::NotFound
        );
    }

    #[test]
    fn reordering_moves_a_tab_and_keeps_the_shown_one() {
        let (mut desktop, ids) = spaces(3);
        merge(&mut desktop, ids[1], ids[0], 1);
        merge(&mut desktop, ids[2], ids[0], 2);
        let reorder =
            |desktop: &mut Desktop, id, index| apply(desktop, Command::ReorderTab { id, index });
        assert_eq!(reorder(&mut desktop, ids[2], 0), CommandOutcome::Applied);
        assert_eq!(members(&desktop, ids[0]), [ids[2], ids[0], ids[1]]);
        reorder(&mut desktop, ids[2], 99);
        assert_eq!(members(&desktop, ids[0]), [ids[0], ids[1], ids[2]]);
        assert_eq!(desktop.active_tab(group_of(&desktop, ids[0])), Some(ids[2]));
        apply(&mut desktop, Command::ToggleLock { id: ids[0] });
        assert_eq!(reorder(&mut desktop, ids[1], 0), CommandOutcome::Rejected);
        assert_eq!(
            reorder(&mut desktop, SpaceId(99), 0),
            CommandOutcome::NotFound
        );
    }

    #[test]
    fn moving_resizing_folding_and_locking_one_tab_changes_the_whole_group() {
        let (mut desktop, ids) = spaces(3);
        merge(&mut desktop, ids[1], ids[0], 1);
        merge(&mut desktop, ids[2], ids[0], 2);
        apply(
            &mut desktop,
            Command::MoveSpace {
                id: ids[2],
                delta: Point::new(160, 320),
            },
        );
        assert_eq!(desktop.space(ids[0]).unwrap().rect().x, 160);
        assert_one_frame(&desktop, ids[0]);
        apply(
            &mut desktop,
            Command::SetSpaceRect {
                id: ids[2],
                rect: Rect::new(160, 320, 480, 400),
            },
        );
        assert_eq!(desktop.space(ids[1]).unwrap().rect().width, 480);
        apply(&mut desktop, Command::ToggleFold { id: ids[2] });
        assert!(desktop.space(ids[0]).unwrap().folded);
        apply(&mut desktop, Command::ToggleLock { id: ids[2] });
        assert!(desktop.space(ids[1]).unwrap().locked);
        assert_one_frame(&desktop, ids[0]);
    }

    #[test]
    fn deleting_the_shown_tab_shows_its_neighbour_and_a_pair_dissolves() {
        let (mut desktop, ids) = spaces(3);
        merge(&mut desktop, ids[1], ids[0], 1);
        merge(&mut desktop, ids[2], ids[0], 1);
        apply(&mut desktop, Command::DeleteSpace { id: ids[2] });
        assert_eq!(desktop.active_tab(group_of(&desktop, ids[0])), Some(ids[1]));
        apply(&mut desktop, Command::DeleteSpace { id: ids[1] });
        assert_eq!(desktop.space(ids[0]).unwrap().tab(), None);
    }

    #[test]
    fn snapping_all_keeps_a_group_together() {
        let (mut desktop, ids) = spaces(3);
        merge(&mut desktop, ids[1], ids[0], 1);
        assert_eq!(
            apply(&mut desktop, Command::SnapAll),
            CommandOutcome::Applied
        );
        assert_one_frame(&desktop, ids[0]);
    }

    #[test]
    fn a_tab_s_command_touches_its_whole_group() {
        let (mut desktop, ids) = spaces(3);
        merge(&mut desktop, ids[1], ids[0], 1);
        let touched = desktop.touched_by(&Command::ToggleFold { id: ids[1] });
        assert_eq!(touched.spaces, [ids[1], ids[0]]);
        let merge_in = Command::MergeSpaces {
            source: ids[2],
            target: ids[1],
            index: 0,
        };
        assert_eq!(
            desktop.touched_by(&merge_in).spaces,
            [ids[1], ids[0], ids[2]]
        );
        assert_eq!(
            desktop.touched_directly(&Command::SelectTab { id: ids[0] }),
            Touched {
                spaces: vec![ids[0]],
                layer: false,
            }
        );
    }

    #[test]
    fn restoring_the_spaces_a_merge_touched_undoes_it() {
        let (mut desktop, ids) = spaces(2);
        let command = Command::MergeSpaces {
            source: ids[1],
            target: ids[0],
            index: 1,
        };
        let before: Vec<(SpaceId, Option<(usize, Space)>)> = desktop
            .touched_by(&command)
            .spaces
            .iter()
            .map(|&id| {
                let index = desktop.spaces().iter().position(|s| s.id == id).unwrap();
                (
                    id,
                    Some((index, desktop.space(id).unwrap().undo_snapshot())),
                )
            })
            .collect();
        let original = desktop.clone();
        assert_eq!(apply(&mut desktop, command), CommandOutcome::Applied);
        apply(&mut desktop, Command::RestoreSpaces { spaces: before });
        assert_eq!(desktop, original);
    }
}
