use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Context;
use plinth_config::{Config, ConfigError, ConfigStore, PackKind, SettingsBackup, ThemeFile};
use plinth_core::placement::{DEFAULT_SPACE_GAP, new_space_origin};
use plinth_core::{Command, Rect, Size, SpaceIcon, app_icon_for_date, lens_title};
use plinth_platform::{
    Placement, RunOptions, Verb, VerbDelivery, claim_instance, cursor_pos, downloads_directory,
    instance_key, local_today, system_uses_dark_mode, work_area_at,
};

use crate::app::{App, DebugTools, LayerState, tray_tooltip};
use crate::cli::Cli;
use crate::debug_log::DebugLog;
use crate::storage::ItemStore;

/// Explicit commands and unattended starts must never block on a dialog.
fn should_welcome(cli: &Cli, verbs: &[Verb]) -> bool {
    (cli.config.is_none() || cli.welcome)
        && !cli.reset
        && !cli.hidden
        && !cli.no_icons
        && verbs.is_empty()
}

#[derive(Default)]
struct Welcome {
    starter: bool,
    start_with_windows: bool,
    check_for_updates: bool,
}

impl Welcome {
    fn from_answer(answer: Option<(usize, [bool; 2])>) -> Self {
        let Some((choice, [start_with_windows, check_for_updates])) = answer else {
            return Self::default();
        };
        Self {
            starter: choice == 1,
            start_with_windows,
            check_for_updates,
        }
    }
}

fn welcome(config: &mut Config, store: &ConfigStore) -> anyhow::Result<()> {
    let choice = Welcome::from_answer(plinth_platform::choose_with_options(
        "Welcome to Plinth",
        "How would you like to start?",
        "Plinth will show your desktop icons where they are. Right-click the desktop to create a space or open Settings.\n\n\
        The starter layout adds an empty Apps space and a live view of Downloads. Your files stay in place.",
        &["Keep my layout", "Create starter layout"],
        [
            "Start Plinth with Windows",
            "Check for updates automatically",
        ],
    ));
    config.window.start_with_windows = choice.start_with_windows;
    config.window.check_for_updates = choice.check_for_updates;
    if choice.starter {
        let downloads = downloads_directory()
            .inspect_err(|error| tracing::warn!(%error, "could not locate Downloads"))
            .ok()
            .filter(|path| ItemStore::new(store.storage_dir()).allows_lens(path));
        if !add_starter_layout(config, downloads, work_area_at(cursor_pos())) {
            plinth_platform::alert(
                "Starter layout",
                "Plinth couldn't add the Downloads lens. Choose New lens from the tray menu to select a folder.",
            );
        }
    }
    // Remember even a dismissal before registering startup or checking for updates.
    store.save(config).inspect_err(|error| {
        plinth_platform::alert(
            LOAD_FAILED_TITLE,
            &format!(
                "Could not save your setup to {}\n\n{error}",
                store.path().display()
            ),
        );
    })?;
    Ok(())
}

/// The first spaces have no title icon so the welcome choice never requests
/// a download. Only the lens reads files, through the normal folder watch.
fn add_starter_layout(config: &mut Config, downloads: Option<PathBuf>, bounds: Rect) -> bool {
    let window = &config.window;
    let size = Size::new(window.new_space_width, window.new_space_height);
    let first = new_space_origin(&[], size, bounds, DEFAULT_SPACE_GAP).unwrap_or(bounds.origin());
    let apps = Command::CreateSpace {
        title: "Apps".into(),
        at: first,
        size,
        locked: window.new_space_locked,
        icon: SpaceIcon::None,
        view: window.new_space_view.clone(),
    };
    let id = config.desktop.next_space_id();
    if !config.desktop.apply(apps, bounds).is_applied() {
        return false;
    }
    // Startup reflows every space. Keep the empty drop target at its chosen
    // size, with Fit to contents available just as after a manual resize.
    config.desktop.apply(Command::KeepSize { id }, bounds);
    let Some(path) = downloads else { return false };
    let occupied = [Rect::from_point_size(first, size)];
    let Some(at) = new_space_origin(&occupied, size, bounds, DEFAULT_SPACE_GAP) else {
        return false;
    };
    let defaults = &window.new_lens;
    let folder = defaults.folder_view(path);
    let lens = Command::CreateLens {
        title: lens_title(&folder, "Downloads", Path::new("")),
        at,
        size,
        folder,
        locked: window.new_space_locked,
        view: defaults.view.clone(),
    };
    config.desktop.apply(lens, bounds).is_applied()
}

const LOAD_FAILED_TITLE: &str = "Plinth did not start";

/// What the user is told when the configuration exists but could not be read,
/// or could not be backed up safely.
fn load_failed_text(path: &Path, error: &ConfigError) -> String {
    // A read error names the settings file. A failed copy names its target.
    let problem = match error {
        ConfigError::Io { path: failed, .. } if failed != path => "back up",
        ConfigError::NotBackedUp { .. } => "back up",
        _ => "read",
    };
    format!(
        "Plinth could not {problem} its settings file, so it did not start.\n\n\
         {}\n\n{error}\n\n\
         The file was left unchanged. If another program has it open, or it is \
         still syncing, close that program or wait, then start Plinth again.",
        path.display()
    )
}

/// How long a second launch waits for the running instance's controller
/// window before it gives up and exits.
const HAND_OFF_TIMEOUT: Duration = Duration::from_secs(5);
const HAND_OFF_RETRY: Duration = Duration::from_millis(100);

/// Refuses a verb this launch can already tell would fail. The running
/// instance answers a verb before it acts on it, so a script would
/// otherwise learn of the failure only from an alert on screen.
fn check_verb(verb: &Verb, store: &ConfigStore) -> anyhow::Result<()> {
    match verb {
        Verb::ImportSettings(file) => {
            // The error names the file; a context would hide it, since the
            // log shows only the outermost message.
            SettingsBackup::load(file)
                .map_err(|error| anyhow::anyhow!("cannot import the settings: {error}"))?;
        }
        Verb::ApplyTheme(file) => {
            ThemeFile::resolve_in(file, &store.pack_dir(PackKind::Theme))
                .map_err(|error| anyhow::anyhow!("cannot apply the theme: {error}"))?;
        }
        Verb::Show | Verb::Hide | Verb::NewSpace | Verb::Settings | Verb::ExportSettings(_) => {}
    }
    Ok(())
}

/// Starting is how this instance answers the `show` and `hide` verbs that
/// lead the list: the last of them settles whether the spaces start shown,
/// so a stale desktop entry still works after an unclean exit. The verbs
/// after them run in order once the spaces exist, as a running instance
/// would run them.
fn start_visibility(verbs: Vec<Verb>) -> (Option<bool>, Vec<Verb>) {
    let mut shown = None;
    let mut verbs = verbs.into_iter().peekable();
    while let Some(verb) = verbs.next_if(|verb| matches!(verb, Verb::Show | Verb::Hide)) {
        shown = Some(verb == Verb::Show);
    }
    (shown, verbs.collect())
}

/// Hands `verbs` to the running instance for `key`, in order. `Ok(false)`
/// when none is running, so this launch starts and does them itself; an
/// error when the instance refuses one or does not answer, so this launch
/// neither starts a second copy nor pretends it worked.
fn send_verbs(key: &str, verbs: &[Verb]) -> anyhow::Result<bool> {
    for verb in verbs {
        let delivery = plinth_platform::signal_verb(key, verb);
        let words = || verb.to_args().join(" ");
        match delivery {
            VerbDelivery::Taken => {}
            VerbDelivery::NoInstance => return Ok(false),
            VerbDelivery::Refused => {
                anyhow::bail!("the running Plinth refused `{}`", words())
            }
            VerbDelivery::NoAnswer => {
                anyhow::bail!("the running Plinth did not answer `{}`", words())
            }
        }
    }
    Ok(true)
}

/// Hands `verbs` to the running instance for `key`, retrying while it makes
/// its controller window. Exits anyway after `HAND_OFF_TIMEOUT`, so a launch
/// that cannot reach it never starts a second copy.
fn hand_off(key: &str, verbs: &[Verb]) -> anyhow::Result<()> {
    let deadline = Instant::now() + HAND_OFF_TIMEOUT;
    while !send_verbs(key, verbs)? {
        if Instant::now() >= deadline {
            tracing::warn!(
                key,
                "another Plinth holds the settings file but did not answer"
            );
            break;
        }
        std::thread::sleep(HAND_OFF_RETRY);
    }
    Ok(())
}

pub fn run(cli: Cli, debug_log: Option<DebugLog>) -> anyhow::Result<()> {
    plinth_platform::enable_per_monitor_awareness();

    let store = match &cli.config {
        Some(path) => ConfigStore::with_path(PathBuf::from(path)),
        None => ConfigStore::discover()
            .context("could not find the per-user configuration directory")?,
    };
    // One instance per settings file: the key names its mutex and titles its
    // controller window.
    let key = instance_key(store.path());

    // `--show`, `--new-space`, `--settings`, and `--verb` from the desktop
    // menu, a shortcut, or a script: hand them to the running instance for
    // this settings file and exit, rather than starting a second copy. With
    // no instance running this process starts and does them itself.
    let verbs = cli.verbs()?;
    for verb in &verbs {
        check_verb(verb, &store)?;
    }
    if !verbs.is_empty() && send_verbs(&key, &verbs)? {
        return Ok(());
    }

    // A plain launch with the same settings file behaves as `--show`: the
    // running instance shows its spaces and this process exits. The first
    // instance may not have made its controller yet, so keep trying.
    let Some(guard) = claim_instance(store.path()) else {
        let verbs = if verbs.is_empty() {
            vec![Verb::Show]
        } else {
            verbs
        };
        return hand_off(&key, &verbs);
    };

    let mut config = if cli.reset {
        if store.exists() {
            match store.backup("reset") {
                Ok(path) => {
                    tracing::info!(backup = %path.display(), "previous configuration backed up")
                }
                Err(error) => {
                    return Err(error).context(
                        "refusing to reset: could not back up the existing configuration",
                    );
                }
            }
        }
        Config::new()
    } else {
        let migration_ok = cli.config.is_some() || store.migrate_from_legacy()
            .inspect_err(|error| tracing::warn!(%error, "could not migrate configuration from DeskSpace"))
            .is_ok();
        match store.load_profile() {
            Ok(Some(config)) => config,
            Ok(None) => {
                let mut config = Config::fresh_install();
                if migration_ok && should_welcome(&cli, &verbs) {
                    welcome(&mut config, &store)?;
                }
                config
            }
            Err(error) => {
                // A release build has no console, so the box is the only way
                // the user learns why nothing started.
                plinth_platform::alert(LOAD_FAILED_TITLE, &load_failed_text(store.path(), &error));
                return Err(error).context(
                    "refusing to start: the configuration could not be read or backed up",
                );
            }
        }
    };

    tracing::debug!(
        elapsed_ms = plinth_platform::startup_millis(),
        spaces = config.desktop.spaces().len(),
        items = config
            .desktop
            .spaces()
            .iter()
            .map(|space| space.items().len())
            .sum::<usize>(),
        "startup: config loaded"
    );

    // Per-space overrides from before customized looks become a look now.
    // The palette they were shown with depends on the Windows color mode.
    let theme = config.theme.clone();
    if config
        .desktop
        .merge_legacy_overrides(&theme, system_uses_dark_mode())
        && let Err(error) = store.save(&config)
    {
        tracing::warn!(%error, "could not save the converted space appearance");
    }

    let (shown, verbs) = start_visibility(verbs);
    let hidden = shown.map_or(cli.hidden || config.window.start_hidden, |shown| !shown);
    let placement = cli.placement().unwrap_or(Placement::TopLevel);
    let today = local_today();
    let app_icon = app_icon_for_date(today.month, today.day);
    let options = RunOptions {
        placement,
        click_through: cli.click_through,
        on_top: cli.on_top,
        tray_tooltip: tray_tooltip(&config.desktop),
        app_icon,
        instance_key: key,
    };

    let mut app = App::new(config, store, hidden);
    app.app_icon = app_icon;
    app.layer = LayerState::new(cli.takeover_layer, cli.takeover);
    app.shell_entries = cli.config.is_none();
    app.verbs_on_start = verbs;
    app.debug = debug_log.map(|log| DebugTools::new(log, cli.config.is_none()));
    tracing::info!(
        path = %app.store.path().display(),
        storage = %app.storage.root().display(),
        "starting Plinth"
    );
    let install_on_exit = app.install_on_exit();
    let result =
        plinth_platform::run(options, Box::new(app)).context("the Plinth UI runtime failed");
    // Let go of the settings file before the installer relaunches Plinth,
    // so the new process does not find the old claim and exit.
    drop(guard);
    // An update queued by the app runs only now, after the teardown has
    // restored the desktop; the installer then relaunches Plinth.
    install_on_exit.install(&cli.relaunch_args());
    result?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    const BOUNDS: Rect = Rect::new(0, 0, 1920, 1040);

    #[test]
    fn a_failed_load_names_the_file_and_says_it_was_left_alone() {
        let path = Path::new(r"C:\Users\me\AppData\Roaming\Plinth\plinth.toml");
        let error = ConfigError::io(
            path,
            std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        );

        let text = load_failed_text(path, &error);

        assert!(text.contains("could not read"), "{text}");
        assert!(text.contains(&path.display().to_string()), "{text}");
        assert!(text.contains(&error.to_string()), "{text}");
        assert!(text.contains("left unchanged"), "{text}");
    }

    #[test]
    fn a_failed_backup_names_both_files_and_explains_why_startup_stopped() {
        let path = Path::new(r"C:\scratch\plinth.toml");
        let backup = path.with_extension("toml.newer-123.bak");
        let error = ConfigError::io(&backup, std::io::ErrorKind::PermissionDenied.into());
        let text = load_failed_text(path, &error);
        assert!(text.contains("could not back up"), "{text}");
        assert!(text.lines().any(|line| line == path.to_string_lossy()));
        assert!(text.contains(&error.to_string()), "{text}");
        assert!(text.contains("left unchanged"), "{text}");
    }

    #[test]
    fn an_import_or_theme_whose_file_does_not_load_fails_the_launch() {
        let store = ConfigStore::with_path(std::env::temp_dir().join("plinth-bootstrap.toml"));
        let missing = std::env::temp_dir().join(format!(
            "plinth-bootstrap-no-such-{}.toml",
            std::process::id()
        ));
        for verb in [
            Verb::ImportSettings(missing.clone()),
            Verb::ApplyTheme(missing.clone()),
        ] {
            let error = check_verb(&verb, &store).unwrap_err();
            assert!(
                error.to_string().contains(&missing.display().to_string()),
                "{error:#}"
            );
        }
        assert!(check_verb(&Verb::ExportSettings(missing), &store).is_ok());
    }

    #[test]
    fn a_theme_whose_file_loads_goes_ahead() {
        let store = ConfigStore::with_path(std::env::temp_dir().join("plinth-bootstrap.toml"));
        let file = std::env::temp_dir().join(format!(
            "plinth-bootstrap-good-{}.plinth-theme.toml",
            std::process::id()
        ));
        ThemeFile::new("Good", plinth_core::SpaceLook::default())
            .save(&file)
            .unwrap();
        let checked = check_verb(&Verb::ApplyTheme(file.clone()), &store);
        let _ = std::fs::remove_file(&file);
        checked.unwrap();
    }

    #[test]
    fn an_import_whose_file_loads_goes_ahead() {
        let store = ConfigStore::with_path(std::env::temp_dir().join("plinth-bootstrap.toml"));
        let file = std::env::temp_dir().join(format!(
            "plinth-bootstrap-good-{}.plinth-settings.toml",
            std::process::id()
        ));
        SettingsBackup::new("Good", &Config::new())
            .save(&file)
            .unwrap();
        let checked = check_verb(&Verb::ImportSettings(file.clone()), &store);
        let _ = std::fs::remove_file(&file);
        checked.unwrap();
    }

    #[test]
    fn the_leading_show_and_hide_verbs_settle_how_the_spaces_start() {
        assert_eq!(start_visibility(Vec::new()), (None, Vec::new()));
        assert_eq!(
            start_visibility(vec![Verb::Show, Verb::NewSpace]),
            (Some(true), vec![Verb::NewSpace])
        );
        assert_eq!(
            start_visibility(vec![Verb::Hide]),
            (Some(false), Vec::new())
        );
        assert_eq!(
            start_visibility(vec![Verb::Show, Verb::Hide]),
            (Some(false), Vec::new())
        );
        // A new space shows the spaces, so a later `hide` must still run.
        assert_eq!(
            start_visibility(vec![Verb::NewSpace, Verb::Hide]),
            (None, vec![Verb::NewSpace, Verb::Hide])
        );
    }

    #[test]
    fn with_no_instance_running_a_launch_does_its_verbs_itself() {
        let key = instance_key(Path::new(r"C:\no\such\plinth-bootstrap-test.toml"));
        assert!(!send_verbs(&key, &[Verb::NewSpace, Verb::Show]).unwrap());
    }

    #[test]
    fn only_a_plain_first_launch_offers_setup() {
        let plain = Cli::parse_from(["plinth"]);
        assert!(should_welcome(&plain, &[]));
        let dev = Cli::parse_from(["plinth", "--config", "scratch.toml", "--welcome"]);
        assert!(should_welcome(&dev, &[]));
        for args in [
            vec!["--config", "scratch.toml"],
            vec!["--hidden"],
            vec!["--reset"],
            vec!["--no-icons"],
            vec!["--show"],
            vec!["--new-space"],
            vec!["--settings"],
            vec!["--verb", "hide"],
        ] {
            let cli = Cli::parse_from(std::iter::once("plinth").chain(args));
            assert!(!should_welcome(&cli, &cli.verbs().unwrap()));
        }
    }

    #[test]
    fn dismissing_keeps_the_desktop_and_both_opt_ins_require_a_choice() {
        for answer in [None, Some((0, [false, false]))] {
            let choice = Welcome::from_answer(answer);
            assert!(!choice.starter && !choice.start_with_windows && !choice.check_for_updates);
        }
        let keep = Welcome::from_answer(Some((0, [true, false])));
        assert!(!keep.starter && keep.start_with_windows && !keep.check_for_updates);
        let starter = Welcome::from_answer(Some((1, [false, true])));
        assert!(starter.starter && !starter.start_with_windows && starter.check_for_updates);
    }

    #[test]
    fn starter_uses_the_redirected_folder_and_never_imports_desktop_items() {
        let mut config = Config::fresh_install();
        let downloads = PathBuf::from(r"D:\Cloud\Downloads");
        assert!(add_starter_layout(
            &mut config,
            Some(downloads.clone()),
            BOUNDS
        ));
        let id = config.desktop.spaces()[0].id;
        config.desktop.apply(Command::Reflow { id }, BOUNDS);
        let [apps, lens] = config.desktop.spaces() else {
            panic!()
        };
        assert_eq!(apps.title(), "Apps");
        assert!(!apps.is_lens());
        assert_eq!(lens.folder_view().unwrap().path, downloads);
        assert_eq!(lens.title(), "Downloads");
        assert!(lens.view().status_bar);
        assert!(!apps.rect().intersects(lens.rect()));
        for space in [apps, lens] {
            assert!(space.items().is_empty() && space.icon().is_none());
            assert_eq!(space.rect().size(), Size::new(320, 200));
        }
    }

    #[test]
    fn unavailable_downloads_leaves_only_an_empty_apps_space() {
        let mut config = Config::fresh_install();
        assert!(!add_starter_layout(&mut config, None, BOUNDS));
        let [apps] = config.desktop.spaces() else {
            panic!()
        };
        assert!(apps.items().is_empty() && !apps.is_lens());
    }

    #[test]
    fn check_verb_accepts_builtin_os_theme_names() {
        let store = ConfigStore::with_path(std::env::temp_dir().join("plinth-bootstrap.toml"));
        check_verb(&Verb::ApplyTheme(PathBuf::from("Windows 95-98")), &store).unwrap();
        check_verb(&Verb::ApplyTheme(PathBuf::from("WINDOWS XP")), &store).unwrap();
        assert!(
            check_verb(
                &Verb::ApplyTheme(PathBuf::from("no-such-theme-here.toml")),
                &store
            )
            .is_err()
        );
    }

    #[test]
    fn check_verb_accepts_parsed_builtin_and_user_themes_from_store() {
        let root = std::env::temp_dir().join(format!(
            "plinth-bootstrap-user-themes-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let store = ConfigStore::with_path(root.join("plinth.toml"));
        let themes_dir = store.ensure_pack_dir(PackKind::Theme).unwrap();
        ThemeFile::new("My Sunset", plinth_core::SpaceLook::default())
            .save(&themes_dir.join("sunset.plinth-theme.toml"))
            .unwrap();

        let builtin = Verb::parse(&["apply-theme".to_owned(), "Windows 95-98".to_owned()]).unwrap();
        check_verb(&builtin, &store).unwrap();

        let user = Verb::parse(&["apply-theme".to_owned(), "My Sunset".to_owned()]).unwrap();
        check_verb(&user, &store).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }
}
