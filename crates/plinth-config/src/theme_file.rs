//! Theme files (ROADMAP F-58): a whole `SpaceLook` in one TOML file, so a
//! look can be saved, loaded, and shared without forking the configuration.
//!
//! The format is the pack header (`format = 1`, a `name`, an optional
//! `author`) and a `[look]` table holding a `SpaceLook`. Missing fields
//! default, out-of-range values clamp on load, and unknown keys are ignored.
//! A newer `format` still loads, with a warning, as the configuration does.

use std::path::{Component, Path};

use plinth_core::animation::Animations;
use plinth_core::{BUILTIN_THEMES, BuiltinTheme, SpaceLook, ThemeDefaults, builtin_theme};
use serde::{Deserialize, Serialize};

use crate::error::ConfigError;
use crate::pack::{self, PackHeader, PackKind};

/// The theme-file format this build writes.
pub const FORMAT: u32 = 1;

/// One shared look. `look` is the whole theme plus the grid spacing,
/// padding, title bar height, and optional space typography, the same unit a
/// customized space stores. Optional `animations` and `defaults` apply when
/// setting a theme globally (All spaces).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeFile {
    #[serde(flatten)]
    pub header: PackHeader,
    pub look: SpaceLook,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animations: Option<Animations>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaults: Option<ThemeDefaults>,
}

impl Default for ThemeFile {
    fn default() -> Self {
        Self {
            header: PackHeader {
                format: FORMAT,
                ..PackHeader::default()
            },
            look: SpaceLook::default(),
            animations: None,
            defaults: None,
        }
    }
}

impl ThemeFile {
    /// A theme named `name` holding `look`, in this build's format.
    pub fn new(name: impl Into<String>, look: SpaceLook) -> Self {
        let mut theme = Self {
            look,
            ..Self::default()
        };
        theme.header.name = name.into();
        theme
    }

    /// Compiled-in Windows OS-era themes, ordered from Windows 11 to 95–98.
    pub fn builtins() -> Vec<Self> {
        BUILTIN_THEMES.iter().map(Self::from_builtin).collect()
    }

    /// Resolves either a compiled-in theme name (e.g. `"Windows XP"` or
    /// `"windows 95-98"`) or a `.plinth-theme.toml` file path.
    pub fn resolve(spec: &Path) -> Result<Self, ConfigError> {
        if !spec.is_file()
            && let Some(text) = spec.to_str()
            && let Some(entry) = builtin_theme(text)
        {
            return Ok(Self::from_builtin(entry));
        }
        Self::load(spec)
    }

    /// Resolves a theme file path, a compiled-in theme name, or a bare user
    /// theme name / file stem inside `themes_dir`.
    pub fn resolve_in(spec: &Path, themes_dir: &Path) -> Result<Self, ConfigError> {
        if spec.is_file() {
            return Self::load(spec);
        }
        if let Some(text) = spec.to_str() {
            if let Some(entry) = builtin_theme(text) {
                return Ok(Self::from_builtin(entry));
            }
            if is_bare_name(spec) {
                let direct = themes_dir.join(spec);
                if direct.is_file() {
                    return Self::load(&direct);
                }
                let with_ext = PackKind::Theme.with_extension(&direct);
                if with_ext.is_file() {
                    return Self::load(&with_ext);
                }
                let needle = text.to_lowercase();
                if let Some(listed) = pack::list(themes_dir, PackKind::Theme)
                    .into_iter()
                    .find(|listed| listed.header.name.to_lowercase() == needle)
                {
                    return Self::load(&listed.path);
                }
            }
        }
        Self::load(spec)
    }

    fn from_builtin(entry: &BuiltinTheme) -> Self {
        let mut theme = Self::new(entry.name, entry.look());
        theme.header.author = Some("Plinth".to_owned());
        theme
    }

    /// Reads and clamps the theme at `path`. A newer format loads with a
    /// warning rather than failing, so an older build still shows the look.
    /// A file over the theme kind's limit is refused before it is parsed, and
    /// a long `name` or `author` is cut rather than rejected.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let theme: Self = pack::parse(path, PackKind::Theme)?;
        theme.header.warn_if_newer(path, FORMAT);
        Ok(Self {
            header: theme.header.clamped(),
            look: theme.look.clamped(),
            animations: theme.animations.map(Animations::clamped),
            defaults: theme.defaults,
        })
    }

    /// Writes the theme at `path`, creating its folder.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        pack::save(self, path, PackKind::Theme)
    }

    /// Every theme file directly in `dir`, by name, as `pack::list` finds
    /// them. A file that does not load is skipped with a warning, so one bad
    /// file never hides the others.
    pub fn list(dir: &Path) -> Vec<Self> {
        pack::list(dir, PackKind::Theme)
            .into_iter()
            .filter_map(|listed| match Self::load(&listed.path) {
                Ok(theme) => Some(Self {
                    header: listed.header,
                    ..theme
                }),
                Err(error) => {
                    tracing::warn!(
                        %error,
                        path = %listed.path.display(),
                        "could not load a theme file"
                    );
                    None
                }
            })
            .collect()
    }
}

fn is_bare_name(path: &Path) -> bool {
    let mut components = path.components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_core::layout::GAP_RANGE;

    fn theme_path(dir: &tempfile::TempDir) -> std::path::PathBuf {
        dir.path().join("sunset.plinth-theme.toml")
    }

    fn named(name: &str) -> ThemeFile {
        ThemeFile::new(name, SpaceLook::default())
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = theme_path(&dir);
        let mut theme = named("Sunset");
        theme.header.author = Some("me".to_owned());
        theme.save(&path).unwrap();
        assert_eq!(ThemeFile::load(&path).unwrap(), theme);
    }

    #[test]
    fn a_theme_without_an_author_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = theme_path(&dir);
        let theme = named("Sunset");
        theme.save(&path).unwrap();
        assert_eq!(ThemeFile::load(&path).unwrap(), theme);
    }

    #[test]
    fn the_header_is_written_at_the_top_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = theme_path(&dir);
        named("Sunset").save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with("format = 1\nname = \"Sunset\"\n"),
            "flattening keeps the format theme files were shared in:\n{text}"
        );
    }

    #[test]
    fn missing_fields_default_and_unknown_keys_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = theme_path(&dir);
        std::fs::write(&path, "name = \"Bare\"\nextra = 3\n[look]\nextra = true\n").unwrap();
        let theme = ThemeFile::load(&path).unwrap();
        assert_eq!(theme, named("Bare"));
    }

    #[test]
    fn out_of_range_values_clamp() {
        let dir = tempfile::tempdir().unwrap();
        let path = theme_path(&dir);
        std::fs::write(&path, "[look]\ngap = 100000\npadding = -5\n").unwrap();
        let theme = ThemeFile::load(&path).unwrap();
        assert_eq!(theme.look.gap, GAP_RANGE.1);
        assert_eq!(theme.look.padding, GAP_RANGE.0);
    }

    #[test]
    fn a_newer_format_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let path = theme_path(&dir);
        std::fs::write(&path, "format = 99\nname = \"Future\"\n").unwrap();
        let theme = ThemeFile::load(&path).unwrap();
        assert_eq!(theme.header.format, 99);
        assert_eq!(theme.header.name, "Future");
    }

    #[test]
    fn an_oversized_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = theme_path(&dir);
        let limit = PackKind::Theme.max_bytes();
        let padding = " ".repeat(limit as usize);
        std::fs::write(&path, format!("name = \"Huge\"\n{padding}")).unwrap();

        match ThemeFile::load(&path).unwrap_err() {
            ConfigError::TooLarge {
                size,
                limit: refused,
                ..
            } => {
                assert!(size > refused);
                assert_eq!(refused, limit);
            }
            other => panic!("expected TooLarge, got {other:?}"),
        }
    }

    #[test]
    fn a_long_name_and_author_are_cut() {
        let dir = tempfile::tempdir().unwrap();
        let path = theme_path(&dir);
        let long = "x".repeat(150);
        std::fs::write(&path, format!("name = \"{long}\"\nauthor = \"{long}\"\n")).unwrap();

        let theme = ThemeFile::load(&path).unwrap();
        assert_eq!(theme.header.name, "x".repeat(100));
        assert_eq!(theme.header.author, Some("x".repeat(100)));
    }

    #[test]
    fn a_parse_error_names_the_theme_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = theme_path(&dir);
        std::fs::write(&path, "[look]\ngap = \"wide\"\n").unwrap();
        let message = ThemeFile::load(&path).unwrap_err().to_string();
        assert!(
            message.starts_with("theme file ") && message.contains("is not usable"),
            "{message}"
        );
    }

    #[test]
    fn a_listing_loads_each_theme_and_skips_one_whose_look_does_not_load() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["Zebra", "apple"] {
            named(name)
                .save(&dir.path().join(format!("{name}.plinth-theme.toml")))
                .unwrap();
        }
        // The header reads, so only loading the whole file can refuse it.
        std::fs::write(
            dir.path().join("bad-look.plinth-theme.toml"),
            "name = \"Bad look\"\n[look]\ngap = \"wide\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("wide.plinth-theme.toml"),
            "[look]\ngap = 12\n",
        )
        .unwrap();

        let themes = ThemeFile::list(dir.path());
        let names: Vec<&str> = themes
            .iter()
            .map(|theme| theme.header.name.as_str())
            .collect();
        assert_eq!(names, ["apple", "wide", "Zebra"]);
        assert_eq!(themes[1].look.gap, 12, "the whole theme is loaded");
    }

    #[test]
    fn save_creates_missing_folders() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/themes/sunset.plinth-theme.toml");
        ThemeFile::default().save(&path).unwrap();
        assert!(path.is_file());
    }

    #[test]
    fn resolve_in_finds_builtins_user_themes_and_explicit_paths() {
        let dir = tempfile::tempdir().unwrap();
        let themes_dir = dir.path().join("themes");
        std::fs::create_dir_all(&themes_dir).unwrap();

        let mut sunset = named("My Sunset");
        sunset.look.gap = 14;
        sunset
            .save(&themes_dir.join("sunset.plinth-theme.toml"))
            .unwrap();

        let mut legacy = named("Autumn Breeze");
        legacy.look.gap = 18;
        legacy
            .save(&themes_dir.join("autumn-file.deskspace-theme.toml"))
            .unwrap();

        let external_dir = dir.path().join("external");
        std::fs::create_dir_all(&external_dir).unwrap();
        let external_path = external_dir.join("outside.plinth-theme.toml");
        let mut outside = named("Outside");
        outside.look.gap = 22;
        outside.save(&external_path).unwrap();

        std::fs::write(
            themes_dir.join("broken.plinth-theme.toml"),
            "[look]\ngap = \"wide\"\n",
        )
        .unwrap();

        // Built-in name (case-insensitive).
        assert_eq!(
            ThemeFile::resolve_in(Path::new("windows xp"), &themes_dir)
                .unwrap()
                .header
                .name,
            "Windows XP"
        );

        // Bare stem in themes_dir.
        assert_eq!(
            ThemeFile::resolve_in(Path::new("sunset"), &themes_dir)
                .unwrap()
                .look
                .gap,
            14
        );

        // Exact file name in themes_dir.
        assert_eq!(
            ThemeFile::resolve_in(Path::new("sunset.plinth-theme.toml"), &themes_dir)
                .unwrap()
                .look
                .gap,
            14
        );

        // Header display name differing from file name, including legacy extension.
        assert_eq!(
            ThemeFile::resolve_in(Path::new("autumn breeze"), &themes_dir)
                .unwrap()
                .look
                .gap,
            18
        );

        // Explicit path outside themes_dir.
        assert_eq!(
            ThemeFile::resolve_in(&external_path, &themes_dir)
                .unwrap()
                .look
                .gap,
            22
        );

        // Malformed theme file in themes_dir surfaces its parse error.
        let broken_err = ThemeFile::resolve_in(Path::new("broken"), &themes_dir).unwrap_err();
        assert!(
            matches!(broken_err, ConfigError::Pack { .. }),
            "{broken_err}"
        );

        // Relative path with a separator does not search themes_dir.
        let sub_err = ThemeFile::resolve_in(Path::new("sub/sunset.plinth-theme.toml"), &themes_dir)
            .unwrap_err();
        assert!(matches!(sub_err, ConfigError::Io { .. }), "{sub_err}");

        // Unknown name reports an error naming the spec.
        let missing = ThemeFile::resolve_in(Path::new("No Such Theme"), &themes_dir).unwrap_err();
        assert!(missing.to_string().contains("No Such Theme"), "{missing}");
    }
}
