//! `App` visibility: showing and hiding spaces, the desktop entry, and
//! start-with-Windows.

use plinth_core::animation::Kind;
use plinth_core::geometry::Point;
use plinth_core::{Command, Desktop, Space, SpaceId};
use plinth_platform::{DesktopVerb, MenuEntry, Ui, Way, set_desktop_verbs, set_start_with_windows};

use super::menus::menu_item;
use super::{App, MenuId, Surface};

pub(crate) fn tray_tooltip(desktop: &Desktop) -> String {
    let spaces = desktop.spaces().len();
    let items = desktop.space_item_count();
    let space_word = if spaces == 1 { "space" } else { "spaces" };
    let item_word = if items == 1 { "item" } else { "items" };
    format!("Plinth \u{2014} {spaces} {space_word}, {items} {item_word}")
}

/// How Plinth is hiding surfaces (ROADMAP D9, D35).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum HideMode {
    #[default]
    None,
    /// "Hide spaces" (D9): hides every space; desktop icons stay visible.
    SpacesOnly,
    /// Quick-hide (D35): hides spaces without `never_hide`, and hides loose
    /// desktop icons unless `keep_loose_icons_visible` is set.
    QuickHide,
}

/// What spaces and loose desktop icons should be visible now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VisibilityPlan {
    pub(super) spaces_visible: bool,
    pub(super) keep_never_hide: bool,
    pub(super) hide_loose_icons: bool,
}

/// Pure visibility plan from `hide_mode`, active `peeking`, and the user's
/// `keep_loose_icons_visible` setting. Peek reveals spaces temporarily without
/// restoring desktop icons hidden by Quick-hide (D32, D35).
pub(super) fn visibility_plan(
    hide_mode: HideMode,
    peeking: bool,
    keep_loose_icons_visible: bool,
) -> VisibilityPlan {
    VisibilityPlan {
        spaces_visible: peeking || hide_mode == HideMode::None,
        keep_never_hide: !peeking && hide_mode == HideMode::QuickHide,
        hide_loose_icons: hide_mode == HideMode::QuickHide && !keep_loose_icons_visible,
    }
}

/// Next hide mode when Quick-hide is toggled (D35).
pub(super) fn toggle_quick_hide_mode(current: HideMode) -> HideMode {
    match current {
        HideMode::QuickHide => HideMode::None,
        HideMode::None | HideMode::SpacesOnly => HideMode::QuickHide,
    }
}

/// Why an active Peek session ended (D32).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PeekDismiss {
    Hotkey,
    Escape,
    OutsideClick,
    ItemOpen,
    DragOut,
    VisibilityChange,
    Shutdown,
}

/// What entering or leaving Peek asks the platform to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct PeekTransition {
    pub(super) animate_spaces: Option<Way>,
    pub(super) set_peek_zorder: Option<bool>,
}

/// Pure session state for the Peek overlay (D32).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct PeekState {
    active: bool,
    was_hidden: bool,
    promoted_zorder: bool,
}

impl PeekState {
    pub(super) fn is_active(&self) -> bool {
        self.active
    }

    pub(super) fn toggle(&mut self, hide_mode: HideMode, on_top: bool) -> PeekTransition {
        if self.active {
            return self.dismiss(PeekDismiss::Hotkey).unwrap_or_default();
        }
        let was_hidden = hide_mode != HideMode::None;
        self.active = true;
        self.was_hidden = was_hidden;
        self.promoted_zorder = !on_top;
        PeekTransition {
            animate_spaces: was_hidden.then_some(Way::In),
            set_peek_zorder: (!on_top).then_some(true),
        }
    }

    pub(super) fn dismiss(&mut self, reason: PeekDismiss) -> Option<PeekTransition> {
        if !self.active {
            return None;
        }
        let was_hidden = self.was_hidden;
        let promoted_zorder = self.promoted_zorder;
        *self = Self::default();
        Some(PeekTransition {
            animate_spaces: (was_hidden && reason != PeekDismiss::VisibilityChange)
                .then_some(Way::Out),
            set_peek_zorder: promoted_zorder.then_some(false),
        })
    }
}

impl App {
    pub(super) fn spaces_visible(&self) -> bool {
        self.hide_mode == HideMode::None
    }

    pub(super) fn is_quick_hidden(&self) -> bool {
        self.hide_mode == HideMode::QuickHide
    }

    pub(super) fn visibility_plan(&self) -> VisibilityPlan {
        visibility_plan(
            self.hide_mode,
            self.peek.is_active(),
            self.committed_window().keep_loose_icons_visible,
        )
    }

    /// Whether `space` should be on screen now (visible, not a hidden tab,
    /// and kept when Quick-hidden if `never_hide`).
    pub(super) fn space_is_shown(&self, space: &Space) -> bool {
        if space.is_hidden_tab() {
            return false;
        }
        let plan = self.visibility_plan();
        plan.spaces_visible || (plan.keep_never_hide && space.never_hide())
    }

    fn keep_visible_ids(&self, plan: VisibilityPlan) -> Vec<u64> {
        if !plan.keep_never_hide {
            return Vec::new();
        }
        self.config
            .desktop
            .spaces()
            .iter()
            .filter(|space| space.never_hide())
            .map(|space| space.id.0)
            .collect()
    }

    fn apply_space_visibility(&mut self, ui: &mut Ui, way: Way) {
        if self.startup.take().is_some() {
            Self::clear_timer(ui, super::Timer::StartupIcons);
        }
        let plan = self.visibility_plan();
        let keep = self.keep_visible_ids(plan);
        ui.set_spaces_visible(plan.spaces_visible, &keep, |id| {
            self.space_play(SpaceId(id), Kind::Startup, way)
        });
    }

    fn is_surface_hidden(&self, surface: Surface) -> bool {
        match surface {
            Surface::Space(id) => self
                .config
                .desktop
                .space(id)
                .is_some_and(|space| !self.space_is_shown(space)),
            Surface::Desktop => self.visibility_plan().hide_loose_icons,
        }
    }

    pub(super) fn focused_filter_is_hidden(&self) -> bool {
        self.filter
            .focused_space()
            .is_some_and(|id| self.is_surface_hidden(Surface::Space(id)))
    }

    fn clear_hidden_interaction(&mut self, ui: &mut Ui) {
        // The selection may already be clear while the bar still owns the keys.
        if self.focused_filter_is_hidden() {
            self.unfocus_filter_bar(ui);
        }
        if self
            .selection
            .surface
            .is_some_and(|surface| self.is_surface_hidden(surface))
        {
            self.clear_selection(ui);
        }
        if self
            .edit
            .surface()
            .is_some_and(|surface| self.is_surface_hidden(surface))
        {
            self.cancel_edit(ui);
        }
    }

    pub(super) fn toggle_peek(&mut self, ui: &mut Ui) {
        let transition = self.peek.toggle(self.hide_mode, ui.is_on_top());
        self.apply_peek_transition(ui, transition);
        tracing::debug!(active = self.peek.is_active(), "toggled peek");
    }

    pub(super) fn dismiss_peek(&mut self, ui: &mut Ui, reason: PeekDismiss) -> bool {
        let Some(transition) = self.peek.dismiss(reason) else {
            return false;
        };
        self.apply_peek_transition(ui, transition);
        tracing::debug!(?reason, "dismissed peek");
        true
    }

    fn apply_peek_transition(&mut self, ui: &mut Ui, transition: PeekTransition) {
        if transition.animate_spaces == Some(Way::In) {
            self.apply_space_visibility(ui, Way::In);
        }
        if let Some(active) = transition.set_peek_zorder {
            ui.set_peek(active);
        }
        if transition.animate_spaces == Some(Way::Out) {
            self.clear_hidden_interaction(ui);
            self.apply_space_visibility(ui, Way::Out);
        }
    }

    pub(super) fn peek_entry(&self) -> MenuEntry {
        let label = if self.peek.is_active() {
            "Dismiss peek"
        } else {
            "Peek spaces"
        };
        menu_item(MenuId::Peek, label)
    }

    pub(super) fn set_visible(&mut self, ui: &mut Ui, visible: bool) {
        let mode = if visible {
            HideMode::None
        } else {
            HideMode::SpacesOnly
        };
        self.set_hide_mode(ui, mode);
    }

    pub(super) fn toggle_quick_hide(&mut self, ui: &mut Ui) {
        self.set_hide_mode(ui, toggle_quick_hide_mode(self.hide_mode));
    }

    pub(super) fn set_hide_mode(&mut self, ui: &mut Ui, mode: HideMode) {
        self.dismiss_peek(ui, PeekDismiss::VisibilityChange);
        self.dismiss_info_tip(ui);
        self.hide_mode = mode;
        self.clear_hidden_interaction(ui);
        let way = if mode == HideMode::None {
            Way::In
        } else {
            Way::Out
        };
        self.apply_space_visibility(ui, way);
        self.sync_desktop_icons_visibility(ui);
        self.sync_desktop_verbs();
        tracing::info!(?mode, "updated space visibility");
    }

    /// Refreshes which spaces are shown when a space's `never_hide` flag
    /// changes while Quick-hide is active.
    pub(super) fn sync_quick_hide_visibility(&mut self, ui: &mut Ui) {
        if !self.is_quick_hidden() || self.peek.is_active() {
            return;
        }
        self.clear_hidden_interaction(ui);
        self.apply_space_visibility(ui, Way::Out);
    }

    /// Toggles whether Quick-hide leaves space `id` visible, as one undo
    /// step.
    pub(super) fn toggle_space_never_hide(&mut self, ui: &mut Ui, id: SpaceId, at: Point) {
        let Some(on) = self
            .config
            .desktop
            .space(id)
            .map(|space| !space.never_hide())
        else {
            return;
        };
        let label = if on {
            "Keep visible during quick-hide"
        } else {
            "Allow quick-hide to hide"
        };
        let (applied, effects) =
            self.record_outcome(label, Command::SetSpaceNeverHide { id, on }, at, Vec::new());
        self.run(ui, effects);
        if applied {
            self.sync_quick_hide_visibility(ui);
            self.resnapshot_settings(ui, id);
        }
    }

    /// Writes the desktop background verbs: New space and Plinth Settings
    /// always, and Show Plinth spaces only while the spaces are hidden, so
    /// each entry is there exactly when it can do something.
    pub(super) fn sync_desktop_verbs(&self) {
        if !self.shell_entries {
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let exe = exe.to_string_lossy();
        let verbs = desktop_verbs(&exe, !self.spaces_visible());
        if let Err(error) = set_desktop_verbs(&verbs) {
            tracing::warn!(%error, "could not update the desktop menu entries");
        }
    }

    /// Removes every desktop background verb, so a clean exit does not leave
    /// menu items that can only start a fresh instance.
    pub(super) fn remove_desktop_verbs(&self) {
        if !self.shell_entries {
            return;
        }
        if let Err(error) = set_desktop_verbs(&[]) {
            tracing::warn!(%error, "could not remove the desktop menu entries");
        }
    }

    /// Writes or clears the per-user `Run` value that starts Plinth at
    /// sign-in. Rewriting it on every start keeps the stored path current.
    pub(super) fn sync_start_with_windows(&self, enabled: bool) {
        if !self.shell_entries {
            return;
        }
        if let Err(error) = set_start_with_windows(enabled) {
            tracing::warn!(%error, "could not update the start-with-Windows entry");
        }
    }

    pub(super) fn visibility_entry(&self) -> MenuEntry {
        let label = if self.spaces_visible() {
            "Hide spaces"
        } else {
            "Show spaces"
        };
        menu_item(MenuId::ToggleVisible, label)
    }

    pub(super) fn quick_hide_entry(&self) -> MenuEntry {
        menu_item(MenuId::QuickHide, "Quick-hide").checked(self.is_quick_hidden())
    }
}

/// The desktop verbs for the executable at `exe`: New space and Plinth
/// Settings always, and Show Plinth spaces only while `hidden`. Pure, so
/// the set is tested without the registry.
fn desktop_verbs(exe: &str, hidden: bool) -> Vec<DesktopVerb> {
    let icon = format!("\"{exe}\",0");
    let command = |flag: &str| format!("\"{exe}\" {flag}");
    let mut verbs = vec![
        DesktopVerb {
            key: "NewSpace",
            label: "New space",
            command: command("--new-space"),
            icon: icon.clone(),
        },
        DesktopVerb {
            key: "Settings",
            label: "Plinth Settings",
            command: command("--settings"),
            icon: icon.clone(),
        },
    ];
    if hidden {
        verbs.push(DesktopVerb {
            key: "ShowSpaces",
            label: "Show Plinth spaces",
            command: command("--show"),
            icon,
        });
    }
    verbs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_verbs_offer_new_space_settings_and_show_only_when_hidden() {
        let shown = desktop_verbs(r"C:\Apps\plinth.exe", false);
        assert_eq!(
            shown.iter().map(|verb| verb.key).collect::<Vec<_>>(),
            ["NewSpace", "Settings"]
        );
        assert_eq!(shown[0].label, "New space");
        assert_eq!(shown[0].command, r#""C:\Apps\plinth.exe" --new-space"#);
        assert_eq!(shown[0].icon, r#""C:\Apps\plinth.exe",0"#);
        assert_eq!(shown[1].command, r#""C:\Apps\plinth.exe" --settings"#);

        let hidden = desktop_verbs(r"C:\Apps\plinth.exe", true);
        assert_eq!(hidden.last().map(|verb| verb.key), Some("ShowSpaces"));
        assert_eq!(
            hidden.last().unwrap().command,
            r#""C:\Apps\plinth.exe" --show"#
        );
    }

    #[test]
    fn peek_state_toggles_and_restores_hidden_spaces() {
        let mut peek = PeekState::default();
        assert!(!peek.is_active());
        assert_eq!(peek.dismiss(PeekDismiss::Hotkey), None);

        // Visible spaces, not on-top: promotes z-order without showing/hiding.
        assert_eq!(
            peek.toggle(HideMode::None, false),
            PeekTransition {
                animate_spaces: None,
                set_peek_zorder: Some(true),
            }
        );
        assert!(peek.is_active());

        // Toggle off with hotkey: demotes z-order, leaves spaces visible.
        assert_eq!(
            peek.toggle(HideMode::None, false),
            PeekTransition {
                animate_spaces: None,
                set_peek_zorder: Some(false),
            }
        );
        assert!(!peek.is_active());

        // Hidden spaces (SpacesOnly or QuickHide): temporarily show on enter, re-hide on dismiss.
        for hidden_mode in [HideMode::SpacesOnly, HideMode::QuickHide] {
            assert_eq!(
                peek.toggle(hidden_mode, false),
                PeekTransition {
                    animate_spaces: Some(Way::In),
                    set_peek_zorder: Some(true),
                }
            );
            assert!(peek.dismiss(PeekDismiss::Hotkey).is_some());
            for reason in [
                PeekDismiss::Hotkey,
                PeekDismiss::Escape,
                PeekDismiss::OutsideClick,
                PeekDismiss::ItemOpen,
                PeekDismiss::DragOut,
                PeekDismiss::Shutdown,
            ] {
                let mut p = PeekState::default();
                p.toggle(hidden_mode, false);
                assert_eq!(
                    p.dismiss(reason),
                    Some(PeekTransition {
                        animate_spaces: Some(Way::Out),
                        set_peek_zorder: Some(false),
                    }),
                    "{hidden_mode:?} {reason:?}"
                );
                assert!(!p.is_active());
            }
        }

        // VisibilityChange already hid spaces, so it does not re-hide again.
        let mut p = PeekState::default();
        p.toggle(HideMode::QuickHide, false);
        assert_eq!(
            p.dismiss(PeekDismiss::VisibilityChange),
            Some(PeekTransition {
                animate_spaces: None,
                set_peek_zorder: Some(false),
            })
        );
    }

    #[test]
    fn peek_state_leaves_on_top_zorder_untouched() {
        let mut peek = PeekState::default();
        assert_eq!(
            peek.toggle(HideMode::None, true),
            PeekTransition {
                animate_spaces: None,
                set_peek_zorder: None,
            }
        );
        assert_eq!(
            peek.dismiss(PeekDismiss::Hotkey),
            Some(PeekTransition {
                animate_spaces: None,
                set_peek_zorder: None,
            })
        );

        // Hidden + on_top still temporarily shows and re-hides without changing z-order.
        assert_eq!(
            peek.toggle(HideMode::QuickHide, true),
            PeekTransition {
                animate_spaces: Some(Way::In),
                set_peek_zorder: None,
            }
        );
        assert_eq!(
            peek.dismiss(PeekDismiss::Hotkey),
            Some(PeekTransition {
                animate_spaces: Some(Way::Out),
                set_peek_zorder: None,
            })
        );
    }

    #[test]
    fn visibility_plan_and_quick_hide_toggle_follow_d35() {
        assert_eq!(toggle_quick_hide_mode(HideMode::None), HideMode::QuickHide);
        assert_eq!(
            toggle_quick_hide_mode(HideMode::SpacesOnly),
            HideMode::QuickHide
        );
        assert_eq!(toggle_quick_hide_mode(HideMode::QuickHide), HideMode::None);

        assert_eq!(
            visibility_plan(HideMode::None, false, false),
            VisibilityPlan {
                spaces_visible: true,
                keep_never_hide: false,
                hide_loose_icons: false,
            }
        );
        assert_eq!(
            visibility_plan(HideMode::SpacesOnly, false, false),
            VisibilityPlan {
                spaces_visible: false,
                keep_never_hide: false,
                hide_loose_icons: false,
            }
        );
        assert_eq!(
            visibility_plan(HideMode::QuickHide, false, false),
            VisibilityPlan {
                spaces_visible: false,
                keep_never_hide: true,
                hide_loose_icons: true,
            }
        );
        assert_eq!(
            visibility_plan(HideMode::QuickHide, false, true),
            VisibilityPlan {
                spaces_visible: false,
                keep_never_hide: true,
                hide_loose_icons: false,
            }
        );
        // Peeking while Quick-hidden shows spaces without showing desktop icons.
        assert_eq!(
            visibility_plan(HideMode::QuickHide, true, false),
            VisibilityPlan {
                spaces_visible: true,
                keep_never_hide: false,
                hide_loose_icons: true,
            }
        );
    }

    #[test]
    fn quick_hide_keeps_never_hide_spaces_shown_and_hides_tabs() {
        use crate::fixtures;
        use plinth_config::{Config, ConfigStore};
        use plinth_core::Rect;

        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let normal =
            fixtures::create_space(&mut app.config.desktop, "Normal", Rect::new(0, 0, 200, 150));
        let pinned = fixtures::create_space(
            &mut app.config.desktop,
            "Pinned",
            Rect::new(220, 0, 200, 150),
        );
        let hidden_tab =
            fixtures::create_space(&mut app.config.desktop, "Tab", Rect::new(440, 0, 200, 150));
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpaceNeverHide {
                id: pinned,
                on: true,
            },
        );
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpaceNeverHide {
                id: hidden_tab,
                on: true,
            },
        );
        fixtures::apply(
            &mut app.config.desktop,
            Command::MergeSpaces {
                source: hidden_tab,
                target: normal,
                index: 1,
            },
        );
        fixtures::apply(&mut app.config.desktop, Command::SelectTab { id: normal });

        app.hide_mode = HideMode::QuickHide;
        let plan = app.visibility_plan();
        assert!(!app.space_is_shown(app.config.desktop.space(normal).unwrap()));
        assert!(app.space_is_shown(app.config.desktop.space(pinned).unwrap()));
        assert!(!app.space_is_shown(app.config.desktop.space(hidden_tab).unwrap()));
        assert_eq!(app.keep_visible_ids(plan), vec![pinned.0, hidden_tab.0]);

        app.hide_mode = HideMode::SpacesOnly;
        assert!(!app.space_is_shown(app.config.desktop.space(pinned).unwrap()));
        assert!(app.keep_visible_ids(app.visibility_plan()).is_empty());

        app.peek.toggle(HideMode::QuickHide, false);
        assert!(app.space_is_shown(app.config.desktop.space(normal).unwrap()));
        assert!(app.space_is_shown(app.config.desktop.space(pinned).unwrap()));
        assert!(!app.space_is_shown(app.config.desktop.space(hidden_tab).unwrap()));
    }
}
