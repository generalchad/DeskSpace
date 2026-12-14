//! Settings backups in the settings window (ROADMAP F-99, D50). Export
//! writes the settings the window shows. Import and Reset to defaults stage
//! a backup as edits: the spaces preview it, Cancel puts back what the
//! window opened with, and Apply asks before it changes what reaches outside
//! DeskSpace, copies the configuration to a `.bak`, and commits.

use deskspace_config::{Config, SettingsBackup};

use super::config_pages::{START_WITH_WINDOWS, TAKE_OVER_DESKTOP};
use super::session::Session;
use super::tables::HOTKEY_BINDINGS;

/// Where a staged backup came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restore {
    /// A backup file the user imported.
    Import,
    /// Reset to defaults.
    Reset,
}

impl Restore {
    /// The reason in the name of the configuration's copy Apply writes
    /// before it saves (`ConfigStore::backup`).
    pub fn reason(self) -> &'static str {
        match self {
            Self::Import => "import",
            Self::Reset => "reset",
        }
    }
}

/// The backup Export writes, named `name`: the settings the window shows,
/// with each hotkey as typed.
pub fn backup_to_export(config: &Config, session: &Session, name: &str) -> SettingsBackup {
    let mut backup = SettingsBackup::new(name, config);
    for (binding, text) in HOTKEY_BINDINGS.iter().zip(&session.hotkey_texts) {
        binding.set_text(&mut backup.window, text.trim().to_owned());
    }
    backup
}

/// Stages `backup`, from `from`, as edits to `config`. Cancel puts back the
/// settings and the recent colors the window opened with. A hotkey changes
/// only when Apply registers it, so the backup's wait among the texts Apply
/// reads, and the bindings in force stay in `config` until then.
pub fn stage_backup(
    config: &mut Config,
    session: &mut Session,
    backup: &SettingsBackup,
    from: Restore,
) {
    session
        .saved_recent_colors
        .get_or_insert_with(|| config.recent_colors.clone());
    let in_force = config.window.clone();
    backup.apply_to(config);
    for (slot, binding) in HOTKEY_BINDINGS.iter().enumerate() {
        session.hotkey_texts[slot] = binding.text(&config.window).to_owned();
        session.hotkey_errors[slot] = None;
        binding.set_text(&mut config.window, binding.text(&in_force).to_owned());
    }
    session.restore = Some(from);
    session.dirty = true;
}

/// The settings whose effect reaches outside DeskSpace (the sign-in `Run`
/// key, Explorer's desktop icons) that a staged backup turns on or off,
/// each with its new value. Empty when no backup is staged, so a box the
/// user ticks by hand applies without a question.
pub fn restored_system_changes(config: &Config, session: &Session) -> Vec<(&'static str, bool)> {
    if session.restore.is_none() {
        return Vec::new();
    }
    let (saved, staged) = (&session.saved_window, &config.window);
    [
        (
            START_WITH_WINDOWS.label,
            saved.start_with_windows,
            staged.start_with_windows,
        ),
        (
            TAKE_OVER_DESKTOP.label,
            saved.take_over_desktop,
            staged.take_over_desktop,
        ),
    ]
    .into_iter()
    .filter(|(_, saved, staged)| saved != staged)
    .map(|(label, _, staged)| (label, staged))
    .collect()
}

/// Keeps the settings `restored_system_changes` names as they were saved,
/// when the user declines them at Apply.
pub fn keep_system_settings(config: &mut Config, session: &Session) {
    config.window.start_with_windows = session.saved_window.start_with_windows;
    config.window.take_over_desktop = session.saved_window.take_over_desktop;
}

/// Stages `backup` as an import a script asked for (`import-settings`): as
/// the window's Import, but Start with Windows and Take over the desktop
/// stay as saved, so Apply asks nothing (ROADMAP D50).
pub fn stage_script_import(config: &mut Config, session: &mut Session, backup: &SettingsBackup) {
    stage_backup(config, session, backup, Restore::Import);
    keep_system_settings(config, session);
}

#[cfg(test)]
mod tests {
    use deskspace_core::{Backdrop, Color};

    use super::*;

    /// A backup whose every part differs from `opened()`'s, with the
    /// hotkey and the two system settings changed.
    fn imported() -> SettingsBackup {
        let mut config = Config::new();
        config.theme.backdrop = Backdrop::Solid;
        config.desktop.layout.gap = 4;
        config.recent_colors = vec![Color::rgb(9, 9, 9)];
        config.window.toggle_hotkey = "Ctrl+Alt+F".to_owned();
        config.window.start_with_windows = true;
        config.window.take_over_desktop = true;
        SettingsBackup::new("Home", &config)
    }

    fn opened() -> (Config, Session) {
        let mut config = Config::new();
        config.window.take_over_desktop = false;
        config.recent_colors = vec![Color::rgb(1, 1, 1)];
        let session = Session::new(&config);
        (config, session)
    }

    #[test]
    fn a_staged_backup_previews_its_settings() {
        let (mut config, mut session) = opened();
        stage_backup(&mut config, &mut session, &imported(), Restore::Import);
        assert_eq!(config.theme.backdrop, Backdrop::Solid);
        assert_eq!(config.desktop.layout.gap, 4);
        assert_eq!(config.recent_colors, [Color::rgb(9, 9, 9)]);
        assert!(config.window.take_over_desktop);
        assert!(session.dirty);
        assert_eq!(session.restore, Some(Restore::Import));
    }

    #[test]
    fn a_script_import_keeps_the_system_settings_and_asks_nothing() {
        let (mut config, mut session) = opened();
        stage_script_import(&mut config, &mut session, &imported());
        assert_eq!(config.theme.backdrop, Backdrop::Solid);
        assert_eq!(config.desktop.layout.gap, 4);
        assert!(!config.window.start_with_windows);
        assert!(!config.window.take_over_desktop);
        assert_eq!(session.restore, Some(Restore::Import));
        assert!(restored_system_changes(&config, &session).is_empty());
        assert_eq!(session.hotkey_texts[0], "Ctrl+Alt+F");
    }

    #[test]
    fn a_staged_hotkey_waits_for_apply_to_register_it() {
        let (mut config, mut session) = opened();
        session.hotkey_errors[0] = Some("in use".to_owned());
        stage_backup(&mut config, &mut session, &imported(), Restore::Import);
        assert_eq!(session.hotkey_texts[0], "Ctrl+Alt+F");
        assert_eq!(session.hotkey_errors[0], None);
        assert_eq!(
            config.window.toggle_hotkey,
            Config::new().window.toggle_hotkey,
            "the binding in force stays until Apply registers the new one"
        );
    }

    #[test]
    fn cancel_puts_back_the_settings_and_recent_colors_the_window_opened_with() {
        let (mut config, mut session) = opened();
        let before = config.clone();
        stage_backup(&mut config, &mut session, &imported(), Restore::Import);
        stage_backup(
            &mut config,
            &mut session,
            &SettingsBackup::default(),
            Restore::Reset,
        );
        session.revert(&mut config);
        assert_eq!(config, before);
    }

    #[test]
    fn cancel_keeps_a_color_picked_without_a_restore() {
        let (mut config, session) = opened();
        config.recent_colors.insert(0, Color::rgb(2, 2, 2));
        session.revert(&mut config);
        assert_eq!(config.recent_colors.len(), 2);
    }

    #[test]
    fn apply_forgets_the_restore() {
        let (mut config, mut session) = opened();
        stage_backup(&mut config, &mut session, &imported(), Restore::Reset);
        session.commit(&config);
        assert_eq!(session.restore, None);
        assert_eq!(session.saved_recent_colors, None);
        assert!(restored_system_changes(&config, &session).is_empty());
    }

    #[test]
    fn a_restore_that_changes_what_reaches_outside_asks_first() {
        let (mut config, mut session) = opened();
        stage_backup(&mut config, &mut session, &imported(), Restore::Import);
        assert_eq!(
            restored_system_changes(&config, &session),
            [
                (START_WITH_WINDOWS.label, true),
                (TAKE_OVER_DESKTOP.label, true)
            ]
        );
        keep_system_settings(&mut config, &session);
        assert!(!config.window.start_with_windows);
        assert!(!config.window.take_over_desktop);
        assert!(restored_system_changes(&config, &session).is_empty());
        assert_eq!(config.theme.backdrop, Backdrop::Solid, "the rest stays");
    }

    #[test]
    fn resetting_an_opt_out_asks_before_enabling_takeover() {
        let (mut config, mut session) = opened();
        stage_backup(
            &mut config,
            &mut session,
            &SettingsBackup::default(),
            Restore::Reset,
        );
        assert_eq!(
            restored_system_changes(&config, &session),
            [(TAKE_OVER_DESKTOP.label, true)]
        );
        keep_system_settings(&mut config, &session);
        assert!(!config.window.take_over_desktop);
    }

    #[test]
    fn a_box_ticked_by_hand_applies_without_a_question() {
        let (mut config, session) = opened();
        config.window.take_over_desktop = true;
        assert!(restored_system_changes(&config, &session).is_empty());
    }

    #[test]
    fn export_writes_what_the_window_shows_with_hotkeys_as_typed() {
        let (mut config, mut session) = opened();
        config.theme.backdrop = Backdrop::Solid;
        session.hotkey_texts[0] = " Ctrl+Alt+Q ".to_owned();
        let backup = backup_to_export(&config, &session, "Mine");
        assert_eq!(backup.header.name, "Mine");
        assert_eq!(backup.theme.backdrop, Backdrop::Solid);
        assert_eq!(backup.window.toggle_hotkey, "Ctrl+Alt+Q");
    }

    #[test]
    fn each_restore_names_its_copy() {
        assert_eq!(Restore::Import.reason(), "import");
        assert_eq!(Restore::Reset.reason(), "reset");
    }
}
