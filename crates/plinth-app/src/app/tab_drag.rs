//! `App` dragging tabs and titles (D45 Phase 2). A group's shown tab
//! dragged along its bar reorders; dragged well off it, the tab leaves the
//! group and the drag carries on as a move of the lone space. A space's
//! title dropped on another space's title bar merges the two there. Each is
//! one undo entry, and Esc puts everything back.

use plinth_core::geometry::{Point, Rect};
use plinth_core::{Command, SpaceId};
use plinth_platform::{Ui, drag_threshold};

use crate::scene::{back_button_rect, tab_bar};

use super::drag::Drag;
use super::effect::Effect;
use super::{App, Surface};

/// Where releasing a title drag would merge: the space whose title bar is
/// under the pointer, the tab index the dragged group would take there, and
/// the x of that place in the target's coordinates, for its mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TitleDrop {
    pub(super) target: SpaceId,
    pub(super) index: usize,
    pub(super) mark: i32,
}

impl App {
    /// Starts dragging `id`'s own tab from `point`, unless its group is
    /// locked. Returns whether it did, so the press is claimed.
    pub(super) fn begin_tab_drag(&mut self, ui: &mut Ui, id: SpaceId, point: Point) -> bool {
        let Some(space) = self
            .config
            .desktop
            .space(id)
            .filter(|space| !space.locked())
        else {
            return false;
        };
        let origin = space.rect().origin();
        let start = space.tab().map_or(0, |tab| usize::from(tab.order));
        self.pointer.drag = Drag::Tab {
            id,
            origin: point,
            grab: Point::new(point.x - origin.x, point.y - origin.y),
            start,
            active: false,
        };
        if let Some(previous) = self.selection.enter(Surface::Space(id)) {
            self.refresh_surface(ui, previous);
        }
        true
    }

    /// Follows a tab drag to `point`: past the drag threshold, along the bar
    /// the tab takes the place under the pointer; off it, the tab detaches.
    pub(super) fn drag_tab_to(&mut self, ui: &mut Ui, point: Point) {
        let Drag::Tab {
            id,
            origin,
            grab,
            start,
            active,
        } = self.pointer.drag
        else {
            return;
        };
        let Some(space) = self.config.desktop.space(id) else {
            self.pointer.drag = Drag::None;
            return;
        };
        if !active {
            let threshold = drag_threshold();
            if (point.x - origin.x).abs() < threshold.width
                && (point.y - origin.y).abs() < threshold.height
            {
                return;
            }
            self.pointer.drag = Drag::Tab {
                id,
                origin,
                grab,
                start,
                active: true,
            };
        }
        if left_the_bar(space.title_bar(), space.title_height, point) {
            self.detach_dragged_tab(ui, id, grab, point);
        } else if let Some(index) = self.tab_place_at(id, point) {
            self.undo.begin_if_none("Reorder tabs");
            self.apply_tab_change(ui, Command::ReorderTab { id, index }, point);
        }
    }

    /// Takes the dragged tab `id` out of its group under the pointer, sized to
    /// fit its contents up to the screen area cap, and carries the drag on.
    fn detach_dragged_tab(&mut self, ui: &mut Ui, id: SpaceId, grab: Point, point: Point) {
        let effects = self.detach_dragged_tab_effects(id, grab, point);
        self.run(ui, effects);
    }

    fn detach_dragged_tab_effects(
        &mut self,
        id: SpaceId,
        grab: Point,
        point: Point,
    ) -> Vec<Effect> {
        let Some(size) = self.detach_size(id, point) else {
            return Vec::new();
        };
        let Some(title_height) = self
            .config
            .desktop
            .space(id)
            .map(|space| space.title_height)
        else {
            return Vec::new();
        };
        let grab_x = if grab.x >= size.width {
            size.width / 2
        } else {
            grab.x.max(0)
        };
        let grab_y = grab.y.clamp(0, (title_height - 1).max(0));
        let new_grab = Point::new(grab_x, grab_y);
        let rect = Rect::new(
            point.x - new_grab.x,
            point.y - new_grab.y,
            size.width,
            size.height,
        );
        self.undo.begin_if_none("Detach tab");
        // A drag that reordered first is a detach all the same.
        self.undo.set_label("Detach tab");
        let touched = self
            .config
            .desktop
            .touched_by(&Command::DetachTab { id, rect });
        if self
            .dispatch(Command::DetachTab { id, rect }, point)
            .is_applied()
        {
            self.pointer.drag = Drag::Space { id, grab: new_grab };
            vec![Effect::Refresh(touched)]
        } else {
            Vec::new()
        }
    }

    /// The tab index whose place `point` is over on `id`'s bar, when it is
    /// not `id`'s own: the pointer's x clamped to the tabs.
    fn tab_place_at(&self, id: SpaceId, point: Point) -> Option<usize> {
        let layout = self.title_tab_layout(id)?;
        let x = point.x - self.config.desktop.space(id)?.rect().x;
        let last = layout.slots.len().checked_sub(1)?;
        let index = layout
            .slots
            .iter()
            .position(|slot| x < slot.rect.right())
            .unwrap_or(last);
        (index != layout.own).then_some(index)
    }

    /// Applies one step of a drag's change, inside the open undo entry, and
    /// repaints what it touched. Saving waits for the release.
    fn apply_tab_change(&mut self, ui: &mut Ui, command: Command, point: Point) -> bool {
        let touched = self.config.desktop.touched_by(&command);
        let applied = self.dispatch(command, point).is_applied();
        if applied {
            self.run(ui, vec![Effect::Refresh(touched)]);
        }
        applied
    }

    /// While space `id` is dragged by its title, marks the title bar under
    /// `point` where a release would merge, and unmarks the last one.
    pub(super) fn update_title_drop(&mut self, ui: &mut Ui, id: SpaceId, point: Point) {
        let drop = self.title_drop_at(id, point);
        let previous = std::mem::replace(&mut self.pointer.title_drop, drop);
        if previous == drop {
            return;
        }
        let targets = [previous, drop]
            .into_iter()
            .flatten()
            .map(|drop| drop.target);
        let mut repainted = Vec::with_capacity(2);
        for target in targets {
            if !repainted.contains(&target) {
                repainted.push(target);
                self.refresh_space(ui, target);
            }
        }
    }

    /// On release of a title drag of `id`, merges it where it was marked, in
    /// the move's undo entry, so one Ctrl+Z puts both back.
    pub(super) fn drop_title(&mut self, ui: &mut Ui, id: SpaceId) {
        let Some(drop) = self.pointer.title_drop.take() else {
            return;
        };
        self.undo.begin_if_none("Merge tabs");
        self.undo.set_label("Merge tabs");
        let command = Command::MergeSpaces {
            source: id,
            target: drop.target,
            index: drop.index,
        };
        let at = self.space_center(drop.target);
        if !self.apply_tab_change(ui, command, at) {
            self.refresh_space(ui, drop.target);
        }
    }

    /// Forgets the marked title bar without merging, when the drag ends
    /// some other way than a release (the capture was taken).
    pub(super) fn forget_title_drop(&mut self, ui: &mut Ui) {
        if let Some(drop) = self.pointer.title_drop.take() {
            self.refresh_space(ui, drop.target);
        }
    }

    /// Esc during a title or tab drag: puts back everything the drag did and
    /// ends it. Returns whether there was such a drag.
    pub(super) fn cancel_title_drag(&mut self, ui: &mut Ui) -> bool {
        if !matches!(self.pointer.drag, Drag::Space { .. } | Drag::Tab { .. }) {
            return false;
        }
        self.pointer.drag = Drag::None;
        ui.set_snap_guides(None);
        self.forget_title_drop(ui);
        self.revert_open_entry(ui);
        true
    }

    /// The title bar a title drag of `dragged` would merge into at `point`:
    /// the topmost shown space there outside `dragged`'s group, unless it is
    /// locked.
    fn title_drop_at(&self, dragged: SpaceId, point: Point) -> Option<TitleDrop> {
        let desktop = &self.config.desktop;
        let group = desktop.space(dragged)?.tab().map(|tab| tab.group);
        let target = desktop.spaces().iter().rev().find(|space| {
            space.id != dragged
                && !space.is_hidden_tab()
                && (group.is_none() || space.tab().map(|tab| tab.group) != group)
                && space.title_bar().contains(point)
        })?;
        if target.locked() {
            return None;
        }
        let x = point.x - target.rect().x;
        let (index, mark) = match self.title_tab_layout(target.id) {
            Some(layout) => {
                let index = layout
                    .slots
                    .iter()
                    .filter(|slot| slot.rect.center().x < x)
                    .count();
                let mark = match layout.slots.get(index) {
                    Some(slot) => slot.rect.x,
                    None => layout.slots.last()?.rect.right(),
                };
                (index, mark)
            }
            None => {
                let back = self
                    .is_browsed(target.id)
                    .then(|| back_button_rect(target.title_height));
                let bar = tab_bar(
                    target.rect().width,
                    target.title_height,
                    target.locked(),
                    back,
                );
                if x < bar.center().x {
                    (0, bar.x)
                } else {
                    (1, bar.right())
                }
            }
        };
        Some(TitleDrop {
            target: target.id,
            index,
            mark,
        })
    }
}

/// Whether `point` has gone `reach` or more past `bar` on any side: far
/// enough off a dragged tab's bar to detach it.
fn left_the_bar(bar: Rect, reach: i32, point: Point) -> bool {
    point.x < bar.x - reach
        || point.x >= bar.right() + reach
        || point.y < bar.y - reach
        || point.y >= bar.bottom() + reach
}

#[cfg(test)]
mod tests {
    use plinth_config::{Config, ConfigStore};

    use crate::fixtures::{apply, create_space};

    use super::*;

    /// Two spaces side by side, and a group of two below them showing `c`.
    fn app_with_spaces() -> (App, [SpaceId; 4]) {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let desktop = &mut app.config.desktop;
        let a = create_space(desktop, "A", Rect::new(100, 100, 400, 200));
        let b = create_space(desktop, "B", Rect::new(600, 100, 400, 200));
        let c = create_space(desktop, "C", Rect::new(100, 500, 400, 200));
        let d = create_space(desktop, "D", Rect::new(600, 500, 400, 200));
        apply(
            desktop,
            Command::MergeSpaces {
                source: c,
                target: d,
                index: 0,
            },
        );
        (app, [a, b, c, d])
    }

    fn title_point(app: &App, id: SpaceId, dx: i32) -> Point {
        let rect = app.config.desktop.space(id).unwrap().rect();
        Point::new(rect.x + dx, rect.y + 10)
    }

    #[test]
    fn a_tab_leaves_its_bar_only_a_title_bar_s_height_away() {
        let bar = Rect::new(100, 100, 400, 28);
        assert!(!left_the_bar(bar, 28, Point::new(300, 150)));
        assert!(left_the_bar(bar, 28, Point::new(300, 156)));
        assert!(left_the_bar(bar, 28, Point::new(71, 110)));
        assert!(!left_the_bar(bar, 28, Point::new(72, 110)));
    }

    #[test]
    fn a_lone_title_marks_the_end_of_the_bar_it_is_nearer() {
        let (app, [a, b, ..]) = app_with_spaces();
        let left = app.title_drop_at(a, title_point(&app, b, 20)).unwrap();
        assert_eq!((left.target, left.index), (b, 0));
        let right = app.title_drop_at(a, title_point(&app, b, 380)).unwrap();
        assert_eq!(right.index, 1);
        assert!(right.mark > left.mark);
        assert_eq!(
            app.title_drop_at(a, title_point(&app, a, 20)),
            None,
            "not itself"
        );
        let body = app.config.desktop.space(b).unwrap().rect().center();
        assert_eq!(app.title_drop_at(a, body), None, "only a title bar");
    }

    #[test]
    fn a_group_s_title_marks_the_place_between_its_tabs() {
        let (app, [a, _, c, d]) = app_with_spaces();
        let layout = app.title_tab_layout(c).unwrap();
        let origin = app.config.desktop.space(c).unwrap().rect().origin();
        let at = |x: i32| Point::new(origin.x + x, origin.y + 10);
        let first = layout.slots[0].rect;
        let start = app.title_drop_at(a, at(first.x + 1)).unwrap();
        assert_eq!((start.target, start.index, start.mark), (c, 0, first.x));
        let end = app
            .title_drop_at(a, at(layout.slots[1].rect.right() - 1))
            .unwrap();
        assert_eq!(end.index, 2);
        assert_eq!(app.title_drop_at(c, at(first.x + 1)), None, "its own group");
        assert_eq!(
            app.title_drop_at(d, at(first.x + 1)),
            None,
            "a hidden member too"
        );
    }

    #[test]
    fn a_locked_title_bar_is_no_drop_target() {
        let (mut app, [a, b, ..]) = app_with_spaces();
        apply(&mut app.config.desktop, Command::ToggleLock { id: b });
        assert_eq!(app.title_drop_at(a, title_point(&app, b, 20)), None);
    }

    #[test]
    fn the_pointer_over_another_tab_names_its_place() {
        let (app, [_, _, c, _]) = app_with_spaces();
        let layout = app.title_tab_layout(c).unwrap();
        let origin = app.config.desktop.space(c).unwrap().rect().origin();
        let own = layout.slots[layout.own].rect;
        let other = layout.slots[1 - layout.own].rect;
        let on = |rect: Rect| Point::new(origin.x + rect.center().x, origin.y + 10);
        assert_eq!(app.tab_place_at(c, on(own)), None);
        assert_eq!(app.tab_place_at(c, on(other)), Some(1 - layout.own));
    }

    #[test]
    fn a_reorder_in_a_scrolled_bar_never_runs_on_under_a_still_pointer() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let desktop = &mut app.config.desktop;
        let ids: Vec<SpaceId> = (0..12)
            .map(|n| create_space(desktop, &format!("S{n}"), Rect::new(n * 50, 100, 400, 200)))
            .collect();
        for (index, &source) in ids.iter().enumerate().skip(1) {
            apply(
                desktop,
                Command::MergeSpaces {
                    source,
                    target: ids[0],
                    index,
                },
            );
        }
        let dragged = ids[5];
        apply(desktop, Command::SelectTab { id: dragged });
        app.pointer.drag = Drag::Tab {
            id: dragged,
            origin: Point::ZERO,
            grab: Point::ZERO,
            start: 5,
            active: true,
        };
        let layout = app.title_tab_layout(dragged).unwrap();
        let origin = app.config.desktop.space(dragged).unwrap().rect().origin();
        let next = layout.slots[6].rect.center();
        let pointer = Point::new(origin.x + next.x, origin.y + 10);
        assert_eq!(app.tab_place_at(dragged, pointer), Some(6));
        apply(
            &mut app.config.desktop,
            Command::ReorderTab {
                id: dragged,
                index: 6,
            },
        );
        assert_eq!(
            app.tab_place_at(dragged, pointer),
            None,
            "the tab is under the pointer now"
        );
    }

    #[test]
    fn dragging_a_small_tab_out_of_a_large_group_fits_its_contents_and_keeps_grab_in_title() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let a = create_space(
            &mut app.config.desktop,
            "Big",
            Rect::new(100, 100, 900, 700),
        );
        let b = create_space(
            &mut app.config.desktop,
            "Small",
            Rect::new(100, 100, 900, 700),
        );
        crate::fixtures::add_item(&mut app.config.desktop, b, "C:/missing/one.txt");
        apply(
            &mut app.config.desktop,
            Command::MergeSpaces {
                source: b,
                target: a,
                index: 1,
            },
        );
        let grab = Point::new(750, 10);
        let pointer = Point::new(850, 300);
        app.pointer.drag = Drag::Tab {
            id: b,
            origin: Point::new(850, 110),
            grab,
            start: 1,
            active: true,
        };
        let effects = app.detach_dragged_tab_effects(b, grab, pointer);
        assert!(!effects.is_empty());
        let detached = app.config.desktop.space(b).unwrap();
        assert!(detached.tab().is_none());
        assert!(detached.rect().width < 900 && detached.rect().height < 700);
        let Drag::Space { id, grab: new_grab } = app.pointer.drag else {
            panic!("expected Drag::Space");
        };
        assert_eq!(id, b);
        assert!(new_grab.x >= 0 && new_grab.x < detached.rect().width);
        assert!(new_grab.y >= 0 && new_grab.y < detached.title_height);
    }
}
