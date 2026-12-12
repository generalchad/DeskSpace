//! Privacy mode at run time (ROADMAP D34): the session-only switch for every
//! space, and which masked spaces the pointer, a rename, or the keyboard
//! reveals, and until when.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use deskspace_core::geometry::Point;
use deskspace_core::{Command, Space, SpaceId};
use deskspace_platform::{Masking, MenuEntry, Ui};

use super::fold::{FOLD_LEAVE_GRACE_MS, FOLD_TIMER_MIN_MS};
use super::menus::menu_item;
use super::{App, MenuId, Surface, Timer};
use crate::scene;

/// How long a space stays revealed after the pointer leaves it: the grace
/// hover-fold uses (D36), so moving into its menu does not mask it.
const MASK_GRACE: Duration = Duration::from_millis(FOLD_LEAVE_GRACE_MS);

/// Session-only Privacy mode state. Whether a space is masked is worked out
/// from it on every scene (`App::is_masked`), never stored.
#[derive(Debug, Default)]
pub(super) struct PrivacyRuntime {
    /// Privacy mode for every space, from the tray, the hotkey, or Settings.
    /// Never saved.
    global: bool,
    /// Spaces the pointer revealed: it is over them, or left them less than
    /// `MASK_GRACE` ago.
    revealed: HashSet<SpaceId>,
    /// When each space the pointer left masks again.
    pending: HashMap<SpaceId, Instant>,
    /// The space a key last acted in. It stays revealed while it keeps the
    /// selection, until the next press of a mouse button.
    keyboard: Option<SpaceId>,
    /// A menu is open, so no space masks until it closes.
    menu_open: bool,
}

impl PrivacyRuntime {
    pub(super) fn is_global(&self) -> bool {
        self.global
    }

    /// Turns Privacy mode for every space on or off. Returns whether it
    /// changed.
    fn set_global(&mut self, on: bool) -> bool {
        std::mem::replace(&mut self.global, on) != on
    }

    /// Whether `space` masks its items when nothing reveals them.
    pub(super) fn wants_mask(&self, space: &Space) -> bool {
        self.global || space.privacy()
    }

    /// Reveals `id` under the pointer. Returns whether that cancelled a
    /// pending mask, so the timer is armed again.
    fn reveal(&mut self, id: SpaceId) -> bool {
        self.revealed.insert(id);
        self.pending.remove(&id).is_some()
    }

    /// The pointer left `id`: it masks again after `MASK_GRACE`. Returns
    /// whether a mask was scheduled, which only a revealed space needs.
    fn schedule_mask(&mut self, id: SpaceId, now: Instant) -> bool {
        if !self.revealed.contains(&id) {
            return false;
        }
        self.pending.insert(id, now + MASK_GRACE);
        true
    }

    /// When the next space masks, unless a menu holds them all.
    fn next_deadline(&self) -> Option<Instant> {
        if self.menu_open {
            return None;
        }
        self.pending.values().min().copied()
    }

    /// Ends the reveal of every space whose grace ran out by `now`, and
    /// returns them in id order. Nothing masks while a menu is open.
    fn due(&mut self, now: Instant) -> Vec<SpaceId> {
        if self.menu_open {
            return Vec::new();
        }
        let mut due: Vec<SpaceId> = self
            .pending
            .iter()
            .filter(|(_, at)| now >= **at)
            .map(|(id, _)| *id)
            .collect();
        due.sort_unstable();
        for id in &due {
            self.pending.remove(id);
            self.revealed.remove(id);
        }
        due
    }

    /// Forgets a space that is gone.
    pub(super) fn forget(&mut self, id: SpaceId) {
        self.revealed.remove(&id);
        self.pending.remove(&id);
        if self.keyboard == Some(id) {
            self.keyboard = None;
        }
    }
}

impl App {
    /// Whether `surface` is masked: a space in Privacy mode, its own or every
    /// space's, that neither the pointer (while the choices let it), a
    /// rename in it, nor the keyboard reveals. The desktop layer's loose
    /// icons never are (D34).
    pub(super) fn is_masked(&self, surface: Surface) -> bool {
        let Surface::Space(id) = surface else {
            return false;
        };
        let pointed_at =
            self.config.window.privacy.reveal_on_hover && self.privacy.revealed.contains(&id);
        self.config
            .desktop
            .space(id)
            .is_some_and(|space| self.privacy.wants_mask(space))
            && !pointed_at
            && self.edit.surface() != Some(surface)
            && !(self.privacy.keyboard == Some(id)
                && self.selection.surface == Some(surface)
                && !self.selection.items.is_empty())
    }

    /// What Privacy mode hides on `surface` now: what the user chose while
    /// it is masked, and nothing otherwise.
    pub(super) fn masking(&self, surface: Surface) -> Masking {
        if self.is_masked(surface) {
            scene::hides(self.config.window.privacy)
        } else {
            Masking::default()
        }
    }

    /// The pointer is over space `id`: a masked space shows its items at
    /// once, unless the choices keep pointing from revealing it.
    pub(super) fn reveal_under_pointer(&mut self, ui: &mut Ui, id: SpaceId) {
        let surface = Surface::Space(id);
        let wanted = self
            .config
            .desktop
            .space(id)
            .is_some_and(|space| self.privacy.wants_mask(space));
        if !wanted || !self.config.window.privacy.reveal_on_hover {
            return;
        }
        let was_masked = self.is_masked(surface);
        if self.privacy.reveal(id) {
            self.arm_privacy_timer(ui, Instant::now());
        }
        if was_masked {
            self.refresh_surface(ui, surface);
        }
    }

    /// The pointer left space `id`: it masks again after the grace.
    pub(super) fn mask_after_leave(&mut self, ui: &mut Ui, id: SpaceId) {
        let now = Instant::now();
        if self.privacy.schedule_mask(id, now) {
            self.arm_privacy_timer(ui, now);
        }
    }

    /// A key acted in the current space: it counts as fold activity, and a
    /// masked space shows its items while the keyboard works in it (D34).
    pub(super) fn on_space_keys(&mut self, ui: &mut Ui) {
        let Some(Surface::Space(id)) = self.selection.surface else {
            return;
        };
        self.record_fold_activity(ui, id);
        let surface = Surface::Space(id);
        let was_masked = self.is_masked(surface);
        self.privacy.keyboard = Some(id);
        if was_masked && !self.is_masked(surface) {
            self.refresh_surface(ui, surface);
        }
    }

    /// A mouse button went down: the keyboard no longer keeps a space
    /// revealed, and the pointer reveals what it is over.
    pub(super) fn end_keyboard_reveal(&mut self, ui: &mut Ui) {
        let Some(id) = self.privacy.keyboard.take() else {
            return;
        };
        if self.is_masked(Surface::Space(id)) {
            self.refresh_surface(ui, Surface::Space(id));
        }
    }

    /// Holds back fold's re-fold and Privacy mode's re-mask while a menu is
    /// open, so moving into the menu changes nothing under it, and arms both
    /// again once it closes.
    pub(super) fn hold_for_menu(&mut self, ui: &mut Ui, open: bool) {
        self.fold.set_menu_open(open);
        self.privacy.menu_open = open;
        if !open {
            let now = Instant::now();
            self.arm_fold_timer(ui, now);
            self.arm_privacy_timer(ui, now);
        }
    }

    fn arm_privacy_timer(&mut self, ui: &mut Ui, now: Instant) {
        match self.privacy.next_deadline() {
            Some(at) => {
                let wait_ms = at
                    .saturating_duration_since(now)
                    .as_millis()
                    .clamp(u128::from(FOLD_TIMER_MIN_MS), u128::from(u32::MAX))
                    as u32;
                Self::set_timer(ui, Timer::PrivacyMask, wait_ms);
            }
            None => Self::clear_timer(ui, Timer::PrivacyMask),
        }
    }

    /// `Timer::PrivacyMask`: masks the spaces whose grace ran out.
    pub(super) fn on_privacy_tick(&mut self, ui: &mut Ui, now: Instant) {
        for id in self.privacy.due(now) {
            if self.is_masked(Surface::Space(id)) {
                self.refresh_surface(ui, Surface::Space(id));
            }
        }
        self.arm_privacy_timer(ui, now);
    }

    /// Turns Privacy mode for every space on or off: from Settings, at once
    /// and for this session only.
    pub(super) fn set_global_privacy(&mut self, ui: &mut Ui, on: bool) {
        if self.privacy.set_global(on) {
            self.repaint_spaces(ui);
            self.refresh_settings(ui);
        }
    }

    /// Flips Privacy mode for every space, from the tray or the hotkey.
    pub(super) fn toggle_global_privacy(&mut self, ui: &mut Ui) {
        self.set_global_privacy(ui, !self.privacy.global);
    }

    /// The tray's "Privacy mode" check, for every space.
    pub(super) fn privacy_entry(&self) -> MenuEntry {
        menu_item(MenuId::GlobalPrivacy, "Privacy mode").checked(self.privacy.global)
    }

    /// Turns space `id`'s own Privacy mode on or off, as one undo step.
    pub(super) fn toggle_space_privacy(&mut self, ui: &mut Ui, id: SpaceId, at: Point) {
        let Some(on) = self.config.desktop.space(id).map(|space| !space.privacy()) else {
            return;
        };
        let label = if on {
            "Turn on privacy mode"
        } else {
            "Turn off privacy mode"
        };
        let effects =
            self.record_effects(label, Command::SetSpacePrivacy { id, on }, at, Vec::new());
        self.run(ui, effects);
    }

    /// Keeps space `id` out of screen captures, or lets it back in, as one
    /// undo step.
    pub(super) fn toggle_space_exclude_capture(&mut self, ui: &mut Ui, id: SpaceId, at: Point) {
        let Some(on) = self
            .config
            .desktop
            .space(id)
            .map(|space| !space.exclude_capture())
        else {
            return;
        };
        let label = if on {
            "Hide from screen capture"
        } else {
            "Show in screen capture"
        };
        let command = Command::SetSpaceExcludeCapture { id, on };
        let effects = self.record_effects(label, command, at, Vec::new());
        self.run(ui, effects);
    }
}

#[cfg(test)]
mod tests {
    use deskspace_config::{Config, ConfigStore};
    use deskspace_core::geometry::Rect;

    use crate::app::rename::{EditSession, EditTarget};
    use crate::fixtures;

    use super::*;

    fn app_with_space() -> (App, SpaceId) {
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = fixtures::create_space(&mut app.config.desktop, "Work", Rect::new(0, 0, 240, 180));
        fixtures::add_item(&mut app.config.desktop, id, "C:/missing/report.txt");
        (app, id)
    }

    #[test]
    fn a_space_masks_in_its_own_or_global_privacy_mode_and_the_desktop_never() {
        let (mut app, id) = app_with_space();
        let surface = Surface::Space(id);
        assert!(!app.is_masked(surface));

        fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpacePrivacy { id, on: true },
        );
        assert!(app.is_masked(surface));
        assert_eq!(
            app.view_for(surface).masked,
            scene::hides(app.config.window.privacy)
        );

        fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpacePrivacy { id, on: false },
        );
        assert!(app.privacy.set_global(true));
        assert!(!app.privacy.set_global(true), "already on");
        assert!(app.is_masked(surface));
        assert!(!app.is_masked(Surface::Desktop));
    }

    #[test]
    fn the_pointer_reveals_and_the_grace_masks_again() {
        let (mut app, id) = app_with_space();
        app.privacy.set_global(true);
        let surface = Surface::Space(id);
        let t0 = Instant::now();

        assert!(!app.privacy.schedule_mask(id, t0), "nothing to mask");
        assert!(!app.privacy.reveal(id));
        assert!(!app.is_masked(surface));

        assert!(app.privacy.schedule_mask(id, t0));
        assert_eq!(app.privacy.next_deadline(), Some(t0 + MASK_GRACE));
        assert!(app.privacy.due(t0 + Duration::from_millis(399)).is_empty());
        assert!(!app.is_masked(surface), "still revealed in the grace");

        assert_eq!(app.privacy.due(t0 + MASK_GRACE), vec![id]);
        assert!(app.is_masked(surface));
        assert_eq!(app.privacy.next_deadline(), None);
    }

    #[test]
    fn a_masked_space_hides_what_the_choices_say_and_a_revealed_one_nothing() {
        let (mut app, id) = app_with_space();
        let surface = Surface::Space(id);
        app.privacy.set_global(true);
        app.config.window.privacy.hide_titles = true;
        app.config.window.privacy.blur_icons = false;
        assert_eq!(
            app.masking(surface),
            Masking {
                icons: false,
                names: true,
                titles: true,
            }
        );
        app.privacy.reveal(id);
        assert_eq!(app.masking(surface), Masking::default());
    }

    #[test]
    fn without_reveal_on_hover_the_pointer_leaves_a_space_masked() {
        let (mut app, id) = app_with_space();
        let surface = Surface::Space(id);
        app.privacy.set_global(true);
        app.config.window.privacy.reveal_on_hover = false;
        app.privacy.reveal(id);
        assert!(app.is_masked(surface), "pointing does not reveal it");

        app.config.window.privacy.reveal_on_hover = true;
        assert!(!app.is_masked(surface), "with the choice back on, it does");
    }

    #[test]
    fn coming_back_in_the_grace_cancels_the_mask() {
        let mut runtime = PrivacyRuntime::default();
        let id = SpaceId(1);
        let t0 = Instant::now();
        runtime.reveal(id);
        runtime.schedule_mask(id, t0);
        assert!(runtime.reveal(id), "the pending mask is cancelled");
        assert!(runtime.due(t0 + MASK_GRACE).is_empty());
        assert!(runtime.revealed.contains(&id));
    }

    #[test]
    fn an_open_menu_holds_the_mask_until_it_closes() {
        let mut runtime = PrivacyRuntime::default();
        let id = SpaceId(1);
        let t0 = Instant::now();
        runtime.reveal(id);
        runtime.schedule_mask(id, t0);
        runtime.menu_open = true;
        assert_eq!(runtime.next_deadline(), None);
        assert!(runtime.due(t0 + Duration::from_secs(5)).is_empty());

        runtime.menu_open = false;
        assert_eq!(runtime.next_deadline(), Some(t0 + MASK_GRACE));
        assert_eq!(runtime.due(t0 + Duration::from_secs(5)), vec![id]);
    }

    #[test]
    fn a_rename_or_keyboard_selection_keeps_a_space_revealed() {
        let (mut app, id) = app_with_space();
        app.privacy.set_global(true);
        let surface = Surface::Space(id);
        let item = app.config.desktop.space(id).unwrap().items()[0].id;

        app.selection.select_only(surface, item);
        assert!(app.is_masked(surface), "a selection made by the pointer");
        app.privacy.keyboard = Some(id);
        assert!(!app.is_masked(surface), "the keyboard works in it");

        app.selection.clear();
        assert!(app.is_masked(surface), "no selection left to keep");

        app.edit.begin(EditSession {
            surface,
            target: EditTarget::Title,
            text: deskspace_platform::TextEdit::new("Work"),
        });
        assert!(!app.is_masked(surface), "renaming its title");
    }

    #[test]
    fn a_forgotten_space_leaves_nothing_behind() {
        let mut runtime = PrivacyRuntime::default();
        let id = SpaceId(1);
        runtime.reveal(id);
        runtime.schedule_mask(id, Instant::now());
        runtime.keyboard = Some(id);
        runtime.forget(id);
        assert!(runtime.revealed.is_empty());
        assert_eq!(runtime.next_deadline(), None);
        assert_eq!(runtime.keyboard, None);
    }
}
