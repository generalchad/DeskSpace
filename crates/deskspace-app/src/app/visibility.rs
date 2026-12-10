//! `App` visibility: showing and hiding spaces, the desktop entry, and
//! start-with-Windows.

use deskspace_core::Desktop;
use deskspace_core::animation::Kind;
use deskspace_platform::{
    DesktopVerb, MenuEntry, Ui, Way, set_desktop_verbs, set_start_with_windows,
};

use super::menus::menu_item;
use super::{App, MenuId};

pub(crate) fn tray_tooltip(desktop: &Desktop) -> String {
    let spaces = desktop.spaces().len();
    let items = desktop.space_item_count();
    let space_word = if spaces == 1 { "space" } else { "spaces" };
    let item_word = if items == 1 { "item" } else { "items" };
    format!("DeskSpace \u{2014} {spaces} {space_word}, {items} {item_word}")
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
    pub(super) show_spaces: bool,
    pub(super) hide_spaces: bool,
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

    pub(super) fn toggle(&mut self, spaces_visible: bool, on_top: bool) -> PeekTransition {
        if self.active {
            return self.dismiss(PeekDismiss::Hotkey).unwrap_or_default();
        }
        self.active = true;
        self.was_hidden = !spaces_visible;
        self.promoted_zorder = !on_top;
        PeekTransition {
            show_spaces: !spaces_visible,
            hide_spaces: false,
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
            show_spaces: false,
            hide_spaces: was_hidden && reason != PeekDismiss::VisibilityChange,
            set_peek_zorder: promoted_zorder.then_some(false),
        })
    }
}

impl App {
    pub(super) fn toggle_peek(&mut self, ui: &mut Ui) {
        let transition = self.peek.toggle(self.visible, ui.is_on_top());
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
        if transition.show_spaces {
            self.set_visible(ui, true);
        }
        if let Some(active) = transition.set_peek_zorder {
            ui.set_peek(active);
        }
        if transition.hide_spaces {
            self.set_visible(ui, false);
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
        if !visible {
            self.dismiss_peek(ui, PeekDismiss::VisibilityChange);
        }
        self.dismiss_info_tip(ui);
        if !visible {
            self.clear_selection(ui);
        }
        self.visible = visible;
        let way = if visible { Way::In } else { Way::Out };
        ui.set_spaces_visible(visible, self.play(Kind::Startup, way));
        self.sync_desktop_verbs();
        tracing::info!(visible, "toggled space visibility");
    }

    /// Writes the desktop background verbs: New space and DeskSpace Settings
    /// always, and Show DeskSpace spaces only while the spaces are hidden, so
    /// each entry is there exactly when it can do something.
    pub(super) fn sync_desktop_verbs(&self) {
        if !self.shell_entries {
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let exe = exe.to_string_lossy();
        let verbs = desktop_verbs(&exe, !self.visible);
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

    /// Writes or clears the per-user `Run` value that starts DeskSpace at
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
        let label = if self.visible {
            "Hide spaces"
        } else {
            "Show spaces"
        };
        menu_item(MenuId::ToggleVisible, label)
    }
}

/// The desktop verbs for the executable at `exe`: New space and DeskSpace
/// Settings always, and Show DeskSpace spaces only while `hidden`. Pure, so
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
            label: "DeskSpace Settings",
            command: command("--settings"),
            icon: icon.clone(),
        },
    ];
    if hidden {
        verbs.push(DesktopVerb {
            key: "ShowSpaces",
            label: "Show DeskSpace spaces",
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
        let shown = desktop_verbs(r"C:\Apps\deskspace.exe", false);
        assert_eq!(
            shown.iter().map(|verb| verb.key).collect::<Vec<_>>(),
            ["NewSpace", "Settings"]
        );
        assert_eq!(shown[0].label, "New space");
        assert_eq!(shown[0].command, r#""C:\Apps\deskspace.exe" --new-space"#);
        assert_eq!(shown[0].icon, r#""C:\Apps\deskspace.exe",0"#);
        assert_eq!(shown[1].command, r#""C:\Apps\deskspace.exe" --settings"#);

        let hidden = desktop_verbs(r"C:\Apps\deskspace.exe", true);
        assert_eq!(hidden.last().map(|verb| verb.key), Some("ShowSpaces"));
        assert_eq!(
            hidden.last().unwrap().command,
            r#""C:\Apps\deskspace.exe" --show"#
        );
    }

    #[test]
    fn peek_state_toggles_and_restores_hidden_spaces() {
        let mut peek = PeekState::default();
        assert!(!peek.is_active());
        assert_eq!(peek.dismiss(PeekDismiss::Hotkey), None);

        // Visible spaces, not on-top: promotes z-order without showing/hiding.
        assert_eq!(
            peek.toggle(true, false),
            PeekTransition {
                show_spaces: false,
                hide_spaces: false,
                set_peek_zorder: Some(true),
            }
        );
        assert!(peek.is_active());

        // Toggle off with hotkey: demotes z-order, leaves spaces visible.
        assert_eq!(
            peek.toggle(true, false),
            PeekTransition {
                show_spaces: false,
                hide_spaces: false,
                set_peek_zorder: Some(false),
            }
        );
        assert!(!peek.is_active());

        // Hidden spaces: temporarily show on enter, re-hide on dismiss.
        assert_eq!(
            peek.toggle(false, false),
            PeekTransition {
                show_spaces: true,
                hide_spaces: false,
                set_peek_zorder: Some(true),
            }
        );
        for reason in [
            PeekDismiss::Hotkey,
            PeekDismiss::Escape,
            PeekDismiss::OutsideClick,
            PeekDismiss::ItemOpen,
            PeekDismiss::DragOut,
            PeekDismiss::Shutdown,
        ] {
            let mut p = PeekState::default();
            p.toggle(false, false);
            assert_eq!(
                p.dismiss(reason),
                Some(PeekTransition {
                    show_spaces: false,
                    hide_spaces: true,
                    set_peek_zorder: Some(false),
                }),
                "{reason:?}"
            );
            assert!(!p.is_active());
        }

        // VisibilityChange already hid spaces, so it does not re-hide again.
        let mut p = PeekState::default();
        p.toggle(false, false);
        assert_eq!(
            p.dismiss(PeekDismiss::VisibilityChange),
            Some(PeekTransition {
                show_spaces: false,
                hide_spaces: false,
                set_peek_zorder: Some(false),
            })
        );
    }

    #[test]
    fn peek_state_leaves_on_top_zorder_untouched() {
        let mut peek = PeekState::default();
        assert_eq!(
            peek.toggle(true, true),
            PeekTransition {
                show_spaces: false,
                hide_spaces: false,
                set_peek_zorder: None,
            }
        );
        assert_eq!(
            peek.dismiss(PeekDismiss::Hotkey),
            Some(PeekTransition {
                show_spaces: false,
                hide_spaces: false,
                set_peek_zorder: None,
            })
        );

        // Hidden + on_top still temporarily shows and re-hides without changing z-order.
        assert_eq!(
            peek.toggle(false, true),
            PeekTransition {
                show_spaces: true,
                hide_spaces: false,
                set_peek_zorder: None,
            }
        );
        assert_eq!(
            peek.dismiss(PeekDismiss::Hotkey),
            Some(PeekTransition {
                show_spaces: false,
                hide_spaces: true,
                set_peek_zorder: None,
            })
        );
    }
}
