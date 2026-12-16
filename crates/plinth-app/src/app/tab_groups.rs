//! `App` tab groups (D45 Phase 2): keeping each group's windows in line with
//! the model, so only its shown tab is on screen, and the title bar's tabs:
//! what they show, and a press or the wheel on them.

use std::collections::HashSet;

use plinth_core::geometry::{Point, Rect};
use plinth_core::space::DEFAULT_TITLE_HEIGHT;
use plinth_core::theme::Palette;
use plinth_core::{Command, Desktop, ResizeEdges, Space, SpaceId};
use plinth_platform::{TitleTabs, Ui};

use crate::scene::{
    TabMember, TabSlot, back_button_rect, tab_bar, tab_bar_within, tab_slots, title_icon_rect,
    title_icon_rect_of, title_picture, title_tab_at, title_tabs,
};

use super::drag::Drag;
use super::effect::Effect;
use super::menus::GroupTarget;
use super::{App, RESIZE_BORDER, Surface, WHEEL_DELTA};

/// Where a grouped space's title bar puts its group's tabs.
pub(super) struct TitleTabLayout {
    pub(super) bar: Rect,
    /// Each member's tab, in tab order, in the space's coordinates.
    pub(super) slots: Vec<TabSlot>,
    pub(super) members: Vec<SpaceId>,
    /// The space's own tab among them.
    pub(super) own: usize,
    /// The tab the bar's scroll keeps in view: the own tab, except where a
    /// drag of it began while it is dragged, so a reorder never scrolls the
    /// bar under the pointer.
    pub(super) in_view: usize,
}

/// One change to bring the windows in line with which tabs the model shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TabChange {
    /// Show `id` again, in the z-order slot of `over`, the tab of its group
    /// that is still on screen and about to hide.
    Show { id: SpaceId, over: Option<SpaceId> },
    /// Hide `id`, a tab its group no longer shows.
    Hide(SpaceId),
}

impl App {
    /// Brings the windows in line with the tab groups: each tab its group
    /// does not show is hidden, and a tab that is shown again takes the
    /// place of the one it replaces. Call it after any change that can make,
    /// break, or switch a group, as `sync_watches` is called for lenses.
    pub(super) fn sync_groups(&mut self, ui: &mut Ui) {
        let hidden: HashSet<SpaceId> = ui.hidden_tabs().into_iter().map(SpaceId).collect();
        for change in tab_changes(&self.config.desktop, &hidden) {
            match change {
                TabChange::Show { id, over } => ui.show_tab(id.0, over.map(|over| over.0)),
                TabChange::Hide(id) => {
                    ui.hide_tab(id.0);
                    self.leave_hidden_tab(ui, id);
                }
            }
        }
    }

    /// The spaces `id`'s menu offers to join, in the order of the space list:
    /// every space outside its group.
    pub(super) fn group_targets(&self, id: SpaceId) -> Vec<GroupTarget> {
        self.joinable(id)
            .filter_map(|target| self.config.desktop.space(target))
            .map(|space| GroupTarget {
                title: space.title().to_owned(),
                enabled: !space.locked(),
            })
            .collect()
    }

    /// "Add to group": puts `id`, with any group it is in, after the last tab
    /// of the group of its menu's `index`th target, as one undo entry.
    pub(super) fn join_group(&mut self, id: SpaceId, index: usize) -> Vec<Effect> {
        let Some(target) = self.joinable(id).nth(index) else {
            return Vec::new();
        };
        let command = Command::MergeSpaces {
            source: id,
            target,
            index: usize::MAX,
        };
        let at = self.space_center(target);
        self.record_effects("Merge tabs", command, at, Vec::new())
    }

    /// Size a detached tab to fit its own contents up to the monitor area cap.
    pub(super) fn detach_size(&self, id: SpaceId, at: Point) -> Option<plinth_core::Size> {
        let space = self.config.desktop.space(id)?;
        let work = plinth_platform::work_area_at(at);
        Some(plinth_core::layout::detach_fit_size(
            space,
            self.metrics_of(id),
            self.shown_grouping(space),
            self.layout_for(id),
            work,
        ))
    }

    /// "Detach tab": takes `id` out of its group to stand alone, moved one
    /// title bar down and right of the group so both show, sized to fit its
    /// contents up to the screen area cap, as one undo entry.
    pub(super) fn detach_tab(&mut self, id: SpaceId) -> Vec<Effect> {
        let Some(space) = self.config.desktop.space(id) else {
            return Vec::new();
        };
        let step = space.title_height;
        let origin = space.rect().origin();
        let size = self
            .detach_size(id, origin)
            .unwrap_or_else(|| space.rect().size());
        let rect = Rect::new(origin.x + step, origin.y + step, size.width, size.height);
        let command = Command::DetachTab { id, rect };
        self.record_effects("Detach tab", command, rect.center(), Vec::new())
    }

    /// Every space outside `id`'s group, in the order of the space list.
    fn joinable(&self, id: SpaceId) -> impl Iterator<Item = SpaceId> + '_ {
        let group = self
            .config
            .desktop
            .space(id)
            .and_then(Space::tab)
            .map(|tab| tab.group);
        self.config
            .desktop
            .spaces()
            .iter()
            .filter(move |space| {
                space.id != id && (group.is_none() || space.tab().map(|tab| tab.group) != group)
            })
            .map(|space| space.id)
    }

    /// The title bar's tabs for `id` when it is a tab of a group, drawn in
    /// `palette`. Call it inside `id`'s icon scene, so the icons the tabs ask
    /// for load for its window.
    pub(super) fn title_tabs_for(&mut self, id: SpaceId, palette: &Palette) -> Option<TitleTabs> {
        let hovered = self
            .pointer
            .title_tab_hover
            .filter(|(owner, _)| *owner == id)
            .map(|(_, index)| index);
        let layout = self.title_tab_layout(id)?;
        let title_height = self.config.desktop.space(id)?.title_height;
        let control_style = self.theme_for(id).control_style;
        let glyph_color = if control_style == plinth_core::ControlStyle::Classic {
            plinth_core::Color::rgb(0x00, 0x00, 0x00)
        } else {
            palette.title_text
        };
        let size = title_icon_rect(title_height).width;
        let mut members = Vec::with_capacity(layout.members.len());
        for &member in &layout.members {
            let Some(space) = self.config.desktop.space(member) else {
                continue;
            };
            let glyph = self
                .space_icons
                .space_icon(space, glyph_color, title_height);
            let unavailable = self.unavailable_lenses.get(&member).copied();
            let icons = &mut self.icons;
            let icon = title_picture(space, glyph, unavailable, || {
                icons.folder_icon(&space.folder_view()?.path, size, unavailable)
            });
            let has_icon_slot = icon.is_some() || self.is_renaming_title(member);
            members.push(TabMember {
                label: space.title().to_owned(),
                icon,
                has_icon_slot,
            });
        }
        Some(title_tabs(
            layout.bar,
            members,
            (layout.own, layout.in_view),
            hovered,
            palette.tint,
            palette.title_fill,
            palette.title_text,
            control_style,
        ))
    }

    /// Where `id`'s active title tab pill sits, when it is a tab of a group.
    pub(super) fn active_title_tab_rect(&self, id: SpaceId) -> Option<Rect> {
        let layout = self.title_tab_layout(id)?;
        layout.slots.get(layout.own).map(|slot| slot.rect)
    }

    /// Where `id`'s title icon goes, in its own coordinates: in its tab when
    /// it is a tab of a group.
    pub(super) fn title_icon_rect(&self, id: SpaceId) -> Option<Rect> {
        match self.title_tab_layout(id) {
            Some(layout) => layout.slots.get(layout.own).map(|slot| slot.icon),
            None => self
                .config
                .desktop
                .space(id)
                .map(|space| title_icon_rect_of(space, self.is_browsed(id))),
        }
    }

    /// The tab of `id`'s group at `point` (desktop coordinates), as its index
    /// and member, yielding to a resize edge there.
    pub(super) fn title_tab_at_point(&self, id: SpaceId, point: Point) -> Option<(usize, SpaceId)> {
        let space = self.config.desktop.space(id)?;
        if space.resize_edges_at(point, RESIZE_BORDER) != ResizeEdges::NONE {
            return None;
        }
        let origin = space.rect().origin();
        let layout = self.title_tab_layout(id)?;
        let local = Point::new(point.x - origin.x, point.y - origin.y);
        let index = title_tab_at(layout.bar, &layout.slots, local)?;
        Some((index, *layout.members.get(index)?))
    }

    /// Press handler in `SPACE_PRESS_TARGETS`: a press on another tab of
    /// `id`'s group shows that tab, and one on its own tab starts dragging
    /// it (`tab_drag.rs`). The free bar beside the tabs is left to move the
    /// group.
    pub(super) fn title_tab_pressed(&mut self, ui: &mut Ui, id: SpaceId, point: Point) -> bool {
        if let Some(member) = self.tab_to_press(id, point) {
            self.select_tab(ui, member);
            return true;
        }
        self.title_tab_at_point(id, point).is_some() && self.begin_tab_drag(ui, id, point)
    }

    /// Over `id`'s title bar, when it is a tab of a group, the wheel shows a
    /// tab before or after its own. Returns whether the pointer was over such
    /// a bar, which takes the wheel even at its ends.
    pub(super) fn title_tab_wheel(
        &mut self,
        ui: &mut Ui,
        id: SpaceId,
        point: Point,
        delta: i32,
    ) -> bool {
        let Some(target) = self.tab_to_wheel(id, point, delta) else {
            return false;
        };
        if let Some(member) = target {
            self.select_tab(ui, member);
        }
        true
    }

    /// The tab a press at `point` on `id` shows: another tab of its group.
    fn tab_to_press(&self, id: SpaceId, point: Point) -> Option<SpaceId> {
        self.title_tab_at_point(id, point)
            .map(|(_, member)| member)
            .filter(|&member| member != id)
    }

    /// What the wheel at `point` on `id` does: `None` off a grouped space's
    /// title bar, else the tab it shows, `delta`'s notches before (rolled
    /// away from the user) or after `id`'s own, and `Some(None)` past an end.
    fn tab_to_wheel(&self, id: SpaceId, point: Point, delta: i32) -> Option<Option<SpaceId>> {
        let space = self.config.desktop.space(id)?;
        if !self.effective_title_bar(space).contains(point) {
            return None;
        }
        let layout = self.title_tab_layout(id)?;
        let steps = usize::try_from((delta / WHEEL_DELTA).unsigned_abs())
            .unwrap_or(usize::MAX)
            .max(1);
        let last = layout.members.len().saturating_sub(1);
        let target = if delta > 0 {
            layout.own.saturating_sub(steps)
        } else {
            layout.own.saturating_add(steps).min(last)
        };
        Some((delta != 0 && target != layout.own).then(|| layout.members[target]))
    }

    /// Shows tab `id`. Switching tabs is not an undo step.
    fn select_tab(&mut self, ui: &mut Ui, id: SpaceId) {
        let at = self.space_center(id);
        self.commit(ui, Command::SelectTab { id }, at);
    }

    /// The layout of `id`'s title tabs, when it is a tab of a group.
    pub(super) fn title_tab_layout(&self, id: SpaceId) -> Option<TitleTabLayout> {
        let space = self.config.desktop.space(id)?;
        let filter = self.filter_bar_layout_for(id);
        if filter.is_some_and(|layout| layout.replaces_title) {
            return None;
        }
        let members = self.config.desktop.tab_members(space.tab()?.group);
        let own = members.iter().position(|&member| member == id)?;
        let back = self
            .is_browsed(id)
            .then(|| back_button_rect(space.title_height));
        let bar = match filter {
            Some(filter) => {
                let gap = (6.0 * (space.title_height as f32 / DEFAULT_TITLE_HEIGHT as f32))
                    .round()
                    .max(2.0) as i32;
                tab_bar_within(filter.rect.x - gap, space.title_height, back)
            }
            None => tab_bar(space.rect().width, space.title_height, space.locked(), back),
        };
        let in_view = match self.pointer.drag {
            Drag::Tab {
                id: dragged, start, ..
            } if dragged == id => start,
            _ => own,
        };
        // A pill's place does not depend on its icon.
        let slots = tab_slots(bar, &vec![true; members.len()], in_view);
        Some(TitleTabLayout {
            bar,
            slots,
            members,
            own,
            in_view,
        })
    }

    /// Lets go of tab `id` once it hides: a rename, a focused filter bar, or
    /// a selection there ends, so no key acts on a space nobody sees. If `id`
    /// was temporarily unfolded, hands the session-only unfold to the group's
    /// newly active tab so switching tabs keeps the group open.
    fn leave_hidden_tab(&mut self, ui: &mut Ui, id: SpaceId) {
        self.fold.clear_hover_for(id);
        self.fold.cancel_leave(id);
        if self.fold.temp_unfolded.remove(&id)
            && let Some(active) = self
                .config
                .desktop
                .space(id)
                .and_then(Space::tab)
                .and_then(|tab| self.config.desktop.active_tab(tab.group))
        {
            self.fold.temp_unfolded.insert(active);
        }
        let surface = Surface::Space(id);
        if self.edit.surface() == Some(surface) {
            self.cancel_edit(ui);
        }
        if self.filter.focused_space() == Some(id) {
            self.unfocus_filter_bar(ui);
        }
        if self.selection.surface == Some(surface) {
            self.clear_selection(ui);
        }
    }
}

/// What brings windows whose hidden tabs are `hidden` in line with
/// `desktop`: every show first, each over the tab of its group about to
/// hide, so a switch never leaves the group's frame empty, then the hides.
fn tab_changes(desktop: &Desktop, hidden: &HashSet<SpaceId>) -> Vec<TabChange> {
    let to_hide: Vec<&Space> = desktop
        .spaces()
        .iter()
        .filter(|space| space.is_hidden_tab() && !hidden.contains(&space.id))
        .collect();
    let shows = desktop
        .spaces()
        .iter()
        .filter(|space| hidden.contains(&space.id) && !space.is_hidden_tab())
        .map(|space| {
            let group = space.tab().map(|tab| tab.group);
            let over = to_hide
                .iter()
                .find(|other| group.is_some() && other.tab().map(|tab| tab.group) == group)
                .map(|other| other.id);
            TabChange::Show { id: space.id, over }
        });
    let hides = to_hide.iter().map(|space| TabChange::Hide(space.id));
    shows.chain(hides).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_core::CommandOutcome;

    use crate::fixtures;

    fn apply(desktop: &mut Desktop, command: Command) {
        let outcome = desktop.apply(command, Rect::new(0, 0, 3200, 2000));
        assert_eq!(outcome, CommandOutcome::Applied);
    }

    /// Three lone spaces, the first two of them merged with `b` shown.
    fn grouped() -> (Desktop, SpaceId, SpaceId, SpaceId) {
        let mut desktop = Desktop::new();
        let a = fixtures::create_space(&mut desktop, "A", Rect::new(0, 0, 300, 200));
        let b = fixtures::create_space(&mut desktop, "B", Rect::new(400, 0, 300, 200));
        let c = fixtures::create_space(&mut desktop, "C", Rect::new(800, 0, 300, 200));
        apply(
            &mut desktop,
            Command::MergeSpaces {
                source: b,
                target: a,
                index: 1,
            },
        );
        (desktop, a, b, c)
    }

    fn hidden(ids: &[SpaceId]) -> HashSet<SpaceId> {
        ids.iter().copied().collect()
    }

    /// An app with three spaces side by side, the last two merged into the
    /// first's group, which shows the last.
    fn app_with_group() -> (App, [SpaceId; 3]) {
        let store = plinth_config::ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(plinth_config::Config::new(), store, false);
        let desktop = &mut app.config.desktop;
        let a = fixtures::create_space(desktop, "A", Rect::new(100, 100, 400, 200));
        let b = fixtures::create_space(desktop, "B", Rect::new(600, 100, 300, 200));
        let c = fixtures::create_space(desktop, "C", Rect::new(1000, 100, 300, 200));
        for (source, index) in [(b, 1), (c, 2)] {
            apply(
                desktop,
                Command::MergeSpaces {
                    source,
                    target: a,
                    index,
                },
            );
        }
        (app, [a, b, c])
    }

    /// The center of tab `index` of the group shown by `id`, in desktop
    /// coordinates.
    fn tab_center(app: &App, id: SpaceId, index: usize) -> Point {
        let layout = app.title_tab_layout(id).unwrap();
        let origin = app.config.desktop.space(id).unwrap().rect().origin();
        let center = layout.slots[index].rect.center();
        Point::new(origin.x + center.x, origin.y + center.y)
    }

    #[test]
    fn a_press_on_another_tab_shows_it_and_one_on_its_own_is_left_to_drag() {
        let (app, [a, b, c]) = app_with_group();
        assert!(app.config.desktop.space(c).unwrap().tab().unwrap().active);
        assert_eq!(app.tab_to_press(c, tab_center(&app, c, 0)), Some(a));
        assert_eq!(app.tab_to_press(c, tab_center(&app, c, 1)), Some(b));
        assert_eq!(app.tab_to_press(c, tab_center(&app, c, 2)), None);
        let body = app.config.desktop.space(c).unwrap().rect().center();
        assert_eq!(app.tab_to_press(c, body), None);
    }

    #[test]
    fn the_wheel_on_the_bar_steps_through_the_tabs_and_stops_at_the_ends() {
        let (app, [a, b, c]) = app_with_group();
        let bar = tab_center(&app, c, 1);
        assert_eq!(app.tab_to_wheel(c, bar, WHEEL_DELTA), Some(Some(b)));
        assert_eq!(app.tab_to_wheel(c, bar, 2 * WHEEL_DELTA), Some(Some(a)));
        assert_eq!(
            app.tab_to_wheel(c, bar, -WHEEL_DELTA),
            Some(None),
            "at the end"
        );
        let body = app.config.desktop.space(c).unwrap().rect().center();
        assert_eq!(
            app.tab_to_wheel(c, body, WHEEL_DELTA),
            None,
            "the body scrolls"
        );
    }

    #[test]
    fn a_lone_space_has_no_tabs_and_its_icon_stays_at_the_left() {
        let (mut app, ..) = app_with_group();
        let lone = fixtures::create_space(
            &mut app.config.desktop,
            "Lone",
            Rect::new(100, 500, 300, 200),
        );
        assert!(app.title_tab_layout(lone).is_none());
        assert_eq!(app.title_icon_rect(lone), Some(title_icon_rect(28)));
    }

    #[test]
    fn a_grouped_title_icon_sits_in_its_own_tab() {
        let (app, [_, b, c]) = app_with_group();
        let layout = app.title_tab_layout(b).unwrap();
        assert_eq!(app.title_icon_rect(b), Some(layout.slots[1].icon));
        let palette = app.palette_for(c);
        let mut app = app;
        let tabs = app.title_tabs_for(c, &palette).unwrap();
        let labels: Vec<&str> = tabs.tabs.iter().map(|tab| tab.label.as_str()).collect();
        assert_eq!(labels, ["A", "B", "C"]);
        assert_eq!(tabs.active().map(|tab| tab.label.as_str()), Some("C"));
    }

    #[test]
    fn the_menu_offers_every_space_outside_the_group() {
        let (mut app, [a, b, c]) = app_with_group();
        let d = fixtures::create_space(&mut app.config.desktop, "D", Rect::new(100, 500, 300, 200));
        let titles = |app: &App, id| -> Vec<String> {
            app.group_targets(id)
                .into_iter()
                .map(|target| target.title)
                .collect()
        };
        assert_eq!(titles(&app, b), ["D"]);
        assert_eq!(titles(&app, d), ["A", "B", "C"]);
        assert_eq!(app.joinable(d).collect::<Vec<_>>(), [a, b, c]);
    }

    #[test]
    fn joining_a_group_adds_the_space_as_its_last_tab_in_one_undo_entry() {
        let (mut app, [a, _, c]) = app_with_group();
        let d = fixtures::create_space(&mut app.config.desktop, "D", Rect::new(100, 500, 300, 200));
        let effects = app.join_group(d, 0);
        assert!(!effects.is_empty(), "the merge applied");
        let group = app.config.desktop.space(a).unwrap().tab().unwrap().group;
        let members = app.config.desktop.tab_members(group);
        assert_eq!(members.last(), Some(&d));
        assert!(app.config.desktop.space(d).unwrap().tab().unwrap().active);
        assert!(!app.config.desktop.space(c).unwrap().tab().unwrap().active);
        assert_eq!(app.undo.undo_label(), Some("Merge tabs"));
        assert!(app.join_group(d, 99).is_empty(), "no such target");
    }

    #[test]
    fn a_detached_tab_stands_alone_beside_the_group() {
        let (mut app, [a, b, c]) = app_with_group();
        let frame = app.config.desktop.space(c).unwrap().rect();
        let effects = app.detach_tab(c);
        assert!(!effects.is_empty(), "the detach applied");
        let detached = app.config.desktop.space(c).unwrap();
        assert!(detached.tab().is_none());
        assert!(detached.rect().x > frame.x && detached.rect().y > frame.y);
        assert_eq!(app.config.desktop.space(a).unwrap().rect(), frame);
        assert!(
            app.config.desktop.space(b).unwrap().tab().unwrap().active,
            "the tab before shows"
        );
        assert_eq!(app.undo.undo_label(), Some("Detach tab"));
    }

    #[test]
    fn a_merge_hides_the_tab_it_covers() {
        let (desktop, a, ..) = grouped();
        assert_eq!(tab_changes(&desktop, &hidden(&[])), [TabChange::Hide(a)]);
    }

    #[test]
    fn windows_in_line_need_nothing() {
        let (desktop, a, ..) = grouped();
        assert_eq!(tab_changes(&desktop, &hidden(&[a])), []);
    }

    #[test]
    fn switching_tabs_shows_the_new_one_over_the_old_before_hiding_it() {
        let (mut desktop, a, b, _) = grouped();
        apply(&mut desktop, Command::SelectTab { id: a });
        assert_eq!(
            tab_changes(&desktop, &hidden(&[a])),
            [
                TabChange::Show {
                    id: a,
                    over: Some(b)
                },
                TabChange::Hide(b),
            ]
        );
    }

    #[test]
    fn a_detached_hidden_tab_shows_on_its_own() {
        let (mut desktop, a, ..) = grouped();
        apply(
            &mut desktop,
            Command::DetachTab {
                id: a,
                rect: Rect::new(900, 600, 300, 200),
            },
        );
        assert_eq!(
            tab_changes(&desktop, &hidden(&[a])),
            [TabChange::Show { id: a, over: None }]
        );
    }

    #[test]
    fn a_show_never_lands_over_another_group_s_tab() {
        let (mut desktop, a, b, c) = grouped();
        let d = fixtures::create_space(&mut desktop, "D", Rect::new(0, 600, 300, 200));
        apply(
            &mut desktop,
            Command::MergeSpaces {
                source: d,
                target: c,
                index: 1,
            },
        );
        apply(&mut desktop, Command::SelectTab { id: a });
        // Group one switches to `a`; group two's `c` is newly hidden.
        let changes = tab_changes(&desktop, &hidden(&[a]));
        assert_eq!(
            changes,
            [
                TabChange::Show {
                    id: a,
                    over: Some(b)
                },
                TabChange::Hide(b),
                TabChange::Hide(c),
            ]
        );
    }

    #[test]
    fn renaming_an_iconless_active_tab_reserves_its_icon_slot_without_overlap() {
        use crate::app::rename::{EditSession, EditTarget};
        use plinth_config::{Config, ConfigStore};
        use plinth_core::SpaceIcon;
        use plinth_platform::TextEdit;

        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let a = fixtures::create_space(&mut app.config.desktop, "One", Rect::new(0, 0, 320, 200));
        let b = fixtures::create_space(&mut app.config.desktop, "Two", Rect::new(40, 40, 320, 200));
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpaceIcon {
                id: a,
                icon: SpaceIcon::None,
            },
        );
        fixtures::apply(
            &mut app.config.desktop,
            Command::MergeSpaces {
                source: b,
                target: a,
                index: 1,
            },
        );
        app.edit.begin(EditSession {
            surface: Surface::Space(a),
            target: EditTarget::Title,
            text: TextEdit::new("One"),
        });

        let palette = app.palette_for(a);
        let tabs = app.title_tabs_for(a, &palette).expect("title tabs");
        let active = tabs.active().expect("active tab");
        let icon = app.title_icon_rect(a).expect("tab icon slot");
        let edit = app.title_edit_rect(a).expect("tab edit box");
        assert!(active.text.x > active.icon_rect.right());
        assert!(edit.x > icon.right());
        assert!(!icon.intersects(edit));
    }
}
