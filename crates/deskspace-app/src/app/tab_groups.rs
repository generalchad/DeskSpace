//! `App` tab groups (D45 Phase 2): keeping each group's windows in line with
//! the model, so only its shown tab is on screen.

use std::collections::HashSet;

use deskspace_core::{Desktop, Space, SpaceId};
use deskspace_platform::Ui;

use super::{App, Surface};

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

    /// Lets go of tab `id` once it hides: a rename, a focused filter bar, or
    /// a selection there ends, so no key acts on a space nobody sees.
    fn leave_hidden_tab(&mut self, ui: &mut Ui, id: SpaceId) {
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
    use deskspace_core::geometry::Rect;
    use deskspace_core::{Command, CommandOutcome};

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
}
