use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Context;
use plinth_config::{Config, ConfigError, ConfigStore, PackKind, SettingsBackup, ThemeFile};
use plinth_core::{Command, Desktop, ItemFacts, Rect, app_icon_for_date};
use plinth_platform::{
    Placement, RunOptions, Verb, VerbDelivery, claim_instance, enumerate_desktop_items,
    instance_key, local_today, system_uses_dark_mode, work_area_at,
};

use crate::app::{App, DebugTools, LayerState, tray_tooltip};
use crate::cli::Cli;
use crate::debug_log::DebugLog;

const INITIAL_SPACE: &str = "Desktop";
const INITIAL_RECT: Rect = Rect::new(60, 60, 440, 320);

/// One desktop item to seed: its path, what the file system says about it,
/// and the shell's display name for it.
struct SeedEntry {
    path: PathBuf,
    facts: ItemFacts,
    label: String,
}

pub fn seed_default_desktop(desktop: &mut Desktop, with_icons: bool) {
    let entries = if with_icons {
        desktop_entries()
    } else {
        Vec::new()
    };
    seed_space(desktop, entries, work_area_at(INITIAL_RECT.center()));
}

fn desktop_entries() -> Vec<SeedEntry> {
    match enumerate_desktop_items() {
        Ok(entries) => entries
            .into_iter()
            .map(|entry| SeedEntry {
                facts: entry.facts,
                path: entry.path,
                label: entry.label,
            })
            .collect(),
        Err(error) => {
            tracing::warn!(%error, "could not enumerate desktop items");
            Vec::new()
        }
    }
}

/// Creates the initial space holding `entries`, arranged, through `Command`s
/// alone. `AddItem` labels an item with its file stem, so a `RenameItem`
/// follows it to keep the shell's display name, as Explorer shows it.
fn seed_space(desktop: &mut Desktop, entries: Vec<SeedEntry>, bounds: Rect) {
    let id = desktop.next_space_id();
    let create = Command::CreateSpace {
        title: INITIAL_SPACE.to_owned(),
        at: INITIAL_RECT.origin(),
        size: INITIAL_RECT.size(),
        locked: false,
        icon: plinth_core::SpaceIcon::None,
        view: plinth_core::SpaceView::default(),
    };
    if !apply_seed(desktop, create, bounds) {
        return;
    }
    for entry in entries {
        let item = desktop.next_item_id();
        let add = Command::AddItem {
            space: id,
            path: entry.path.clone(),
            facts: entry.facts,
        };
        if apply_seed(desktop, add, bounds) {
            let label = Command::RenameItem {
                id: item,
                path: entry.path,
                label: entry.label,
            };
            apply_seed(desktop, label, bounds);
        }
    }
    apply_seed(desktop, Command::AutoArrange { id }, bounds);
}

fn apply_seed(desktop: &mut Desktop, command: Command, bounds: Rect) -> bool {
    let outcome = desktop.apply(command, bounds);
    if !outcome.is_applied() {
        tracing::warn!(
            ?outcome,
            "a command seeding the initial space did not apply"
        );
    }
    outcome.is_applied()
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
        if cli.config.is_none()
            && let Err(error) = store.migrate_from_legacy()
        {
            tracing::warn!(%error, "could not migrate configuration from DeskSpace");
        }
        match store.load_or_default() {
            Ok(config) => config,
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

    if config.desktop.spaces().is_empty() {
        seed_default_desktop(&mut config.desktop, !cli.no_icons);
    }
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
    use plinth_core::ItemKind;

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

    fn entry(path: &str, label: &str, is_folder: bool) -> SeedEntry {
        SeedEntry {
            path: PathBuf::from(path),
            facts: ItemFacts {
                is_folder,
                ..ItemFacts::default()
            },
            label: label.to_owned(),
        }
    }

    #[test]
    fn a_fresh_desktop_gets_one_arranged_desktop_space() {
        let mut desktop = Desktop::new();
        let entries = vec![
            entry(r"C:\Users\me\Desktop\report.docx", "report.docx", false),
            entry(r"C:\Users\me\Desktop\Projects", "Projects", true),
            entry(r"C:\Users\me\Desktop\Notes.lnk", "Notes", false),
        ];

        seed_space(&mut desktop, entries, BOUNDS);

        let [space] = desktop.spaces() else {
            panic!("expected one space, got {}", desktop.spaces().len());
        };
        assert_eq!(space.title(), INITIAL_SPACE);
        assert!(space.icon().is_none(), "the first launch never asks");
        assert_eq!(space.rect().origin(), INITIAL_RECT.origin());
        let seeded: Vec<(&str, ItemKind)> = space
            .items()
            .iter()
            .map(|item| (item.label.as_str(), item.kind))
            .collect();
        assert_eq!(
            seeded,
            [
                ("report.docx", ItemKind::File),
                ("Projects", ItemKind::Folder),
                ("Notes", ItemKind::Shortcut),
            ]
        );

        let arranged = desktop.clone();
        let id = space.id;
        assert!(
            desktop
                .apply(Command::AutoArrange { id }, BOUNDS)
                .is_applied()
        );
        assert_eq!(desktop, arranged, "the seeded space is already arranged");
    }

    #[test]
    fn seeding_without_icons_gives_an_empty_desktop_space() {
        let mut desktop = Desktop::new();

        seed_space(&mut desktop, Vec::new(), BOUNDS);

        let [space] = desktop.spaces() else {
            panic!("expected one space, got {}", desktop.spaces().len());
        };
        assert_eq!(space.title(), INITIAL_SPACE);
        assert!(space.items().is_empty());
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
