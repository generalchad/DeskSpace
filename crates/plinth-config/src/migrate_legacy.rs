use std::fs;
use std::path::Path;

use directories::ProjectDirs;

use crate::error::ConfigError;
use crate::pack::PackKind;
use crate::schema::Config;
use crate::store::{ConfigStore, write_atomic_bytes};

const LEGACY_ORGANIZATION: &str = "DeskSpace";
const LEGACY_APPLICATION: &str = "DeskSpace";
const LEGACY_FILE_NAME: &str = "deskspace.toml";

/// Copies an existing per-user DeskSpace configuration, storage, icon cache,
/// and pack folders into `target` on first run, without modifying or deleting
/// the legacy files.
pub(crate) fn migrate_from_legacy(target: &ConfigStore) -> Result<bool, ConfigError> {
    let Some(dirs) = ProjectDirs::from("", LEGACY_ORGANIZATION, LEGACY_APPLICATION) else {
        return Ok(false);
    };
    let legacy = ConfigStore::from_parts(
        dirs.config_dir().join(LEGACY_FILE_NAME),
        dirs.data_local_dir().join("storage"),
        dirs.data_local_dir().join("icons"),
    );
    migrate_from(&legacy, target)
}

pub(crate) fn migrate_from(
    legacy: &ConfigStore,
    target: &ConfigStore,
) -> Result<bool, ConfigError> {
    if target.exists() || !legacy.exists() {
        return Ok(false);
    }

    if legacy.storage_dir().is_dir() {
        copy_dir_non_destructive(legacy.storage_dir(), target.storage_dir())?;
    }
    if legacy.icons_dir().is_dir()
        && let Err(error) = copy_dir_non_destructive(legacy.icons_dir(), target.icons_dir())
    {
        tracing::warn!(%error, "could not copy DeskSpace icon cache during migration");
    }
    for kind in [PackKind::Theme, PackKind::Settings] {
        let from = legacy.pack_dir(kind);
        if from.is_dir()
            && let Err(error) = copy_dir_non_destructive(&from, &target.pack_dir(kind))
        {
            tracing::warn!(%error, kind = kind.noun(), "could not copy DeskSpace packs during migration");
        }
    }

    let bytes = fs::read(legacy.path())
        .map_err(|source| ConfigError::io(legacy.path().to_path_buf(), source))?;
    match std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| toml::from_str::<Config>(text).ok())
    {
        Some(mut config) if !config.is_from_newer_version() => {
            config.migrate();
            config
                .desktop
                .rewrite_item_path_prefix(legacy.storage_dir(), target.storage_dir());
            target.save(&config)?;
        }
        _ => {
            write_atomic_bytes(target.path(), &bytes)?;
        }
    }

    tracing::info!(
        from = %legacy.path().display(),
        to = %target.path().display(),
        "migrated configuration from DeskSpace"
    );
    Ok(true)
}

fn copy_dir_non_destructive(from: &Path, to: &Path) -> Result<(), ConfigError> {
    fs::create_dir_all(to).map_err(|source| ConfigError::io(to, source))?;
    let entries = fs::read_dir(from).map_err(|source| ConfigError::io(from, source))?;
    for entry in entries {
        let entry = entry.map_err(|source| ConfigError::io(from, source))?;
        let source_path = entry.path();
        let target_path = to.join(entry.file_name());
        let kind = entry
            .file_type()
            .map_err(|source| ConfigError::io(&source_path, source))?;
        if kind.is_dir() {
            copy_dir_non_destructive(&source_path, &target_path)?;
        } else if kind.is_file() && !target_path.exists() {
            fs::copy(&source_path, &target_path)
                .map_err(|source| ConfigError::io(&target_path, source))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_core::{Command, ItemFacts, Point, Rect, Size, SpaceIcon, SpaceView};

    fn make_stores(root: &Path) -> (ConfigStore, ConfigStore) {
        let legacy = ConfigStore::from_parts(
            root.join("legacy/roaming/config/deskspace.toml"),
            root.join("legacy/local/data/storage"),
            root.join("legacy/local/data/icons"),
        );
        let target = ConfigStore::from_parts(
            root.join("target/roaming/config/plinth.toml"),
            root.join("target/local/data/storage"),
            root.join("target/local/data/icons"),
        );
        (legacy, target)
    }

    #[test]
    fn migrates_config_storage_icons_and_packs_without_touching_legacy() {
        let dir = tempfile::tempdir().unwrap();
        let (legacy, target) = make_stores(dir.path());

        fs::create_dir_all(legacy.storage_dir()).unwrap();
        let stored_file = legacy.storage_dir().join("Notes.lnk");
        fs::write(&stored_file, "lnk-bytes").unwrap();
        fs::create_dir_all(legacy.icons_dir()).unwrap();
        fs::write(legacy.icons_dir().join("fluent-r1.json"), "{}").unwrap();
        fs::create_dir_all(legacy.pack_dir(PackKind::Theme)).unwrap();
        fs::write(
            legacy
                .pack_dir(PackKind::Theme)
                .join("sunset.deskspace-theme.toml"),
            "name = \"Sunset\"\n",
        )
        .unwrap();

        let mut config = Config::new();
        let bounds = Rect::new(0, 0, 1920, 1040);
        assert!(
            config
                .desktop
                .apply(
                    Command::CreateSpace {
                        title: "Work".to_owned(),
                        at: Point::ZERO,
                        size: Size::new(200, 200),
                        locked: false,
                        icon: SpaceIcon::None,
                        view: SpaceView::default(),
                    },
                    bounds,
                )
                .is_applied()
        );
        let space = config.desktop.spaces()[0].id;
        assert!(
            config
                .desktop
                .apply(
                    Command::AddItem {
                        space,
                        path: stored_file.clone(),
                        facts: ItemFacts::default(),
                    },
                    bounds,
                )
                .is_applied()
        );
        legacy.save(&config).unwrap();

        assert!(migrate_from(&legacy, &target).unwrap());
        assert!(target.exists());
        assert!(legacy.exists());
        assert!(stored_file.is_file());

        let loaded = target.load().unwrap();
        assert_eq!(
            loaded.desktop.spaces()[0].items()[0].path,
            target.storage_dir().join("Notes.lnk")
        );
        assert_eq!(
            fs::read_to_string(target.storage_dir().join("Notes.lnk")).unwrap(),
            "lnk-bytes"
        );
        assert!(target.icons_dir().join("fluent-r1.json").is_file());
        assert!(
            target
                .pack_dir(PackKind::Theme)
                .join("sunset.deskspace-theme.toml")
                .is_file()
        );
    }

    #[test]
    fn skips_migration_when_target_exists_or_legacy_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let (legacy, target) = make_stores(dir.path());
        assert!(!migrate_from(&legacy, &target).unwrap());

        legacy.save(&Config::new()).unwrap();
        target.save(&Config::new()).unwrap();
        assert!(!migrate_from(&legacy, &target).unwrap());
    }

    #[test]
    fn copies_unreadable_legacy_config_verbatim_for_backup_handling() {
        let dir = tempfile::tempdir().unwrap();
        let (legacy, target) = make_stores(dir.path());
        fs::create_dir_all(legacy.path().parent().unwrap()).unwrap();
        fs::write(legacy.path(), "not = [ valid toml").unwrap();

        assert!(migrate_from(&legacy, &target).unwrap());
        assert_eq!(
            fs::read_to_string(target.path()).unwrap(),
            "not = [ valid toml"
        );
    }
}
