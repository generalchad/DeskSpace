//! Packs (ROADMAP D46): files of data a user saves, loads, and shares, such
//! as themes. Every kind shares this header, size cap, and listing, so a new
//! kind adds a `PackKind` variant instead of another loader.
//!
//! A pack file is untrusted. It is refused over its kind's size before it is
//! parsed, its `name` and `author` are cut to a length, and a listing reads at
//! most [`MAX_PACK_FILES`] of one kind.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::ConfigError;

/// The most files of one kind a listing reads.
pub const MAX_PACK_FILES: usize = 100;

/// The longest `name` or `author` a pack keeps, in characters.
const MAX_TEXT_CHARS: usize = 100;

/// One kind of pack: where its files live, what they are called, and how
/// large one may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackKind {
    /// A whole space look (`ThemeFile`, ROADMAP F-58).
    Theme,
    /// Plinth's own settings without the spaces (`SettingsBackup`,
    /// ROADMAP F-99).
    Settings,
}

impl PackKind {
    /// What a file of this kind is called in a message: "theme file".
    pub fn noun(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::Settings => "settings backup",
        }
    }

    /// The folder beside the configuration that holds this kind's files
    /// (`ConfigStore::pack_dir`).
    pub fn folder(self) -> &'static str {
        match self {
            Self::Theme => "themes",
            Self::Settings => "backups",
        }
    }

    /// How a file of this kind's name ends: `sunset.plinth-theme.toml`.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Theme => ".plinth-theme.toml",
            Self::Settings => ".plinth-settings.toml",
        }
    }

    fn legacy_extension(self) -> &'static str {
        match self {
            Self::Theme => ".deskspace-theme.toml",
            Self::Settings => ".deskspace-settings.toml",
        }
    }

    /// The largest file of this kind that is read. The `full` reference
    /// theme is 799 bytes (2026-11-03), so 64 KiB leaves a wide margin; a
    /// settings backup holds a theme, fonts, and every preference, so it gets
    /// four times that (ROADMAP D50).
    pub fn max_bytes(self) -> u64 {
        match self {
            Self::Theme => 64 * 1024,
            Self::Settings => 256 * 1024,
        }
    }

    /// The name a pack takes from `path`: its file name without this kind's
    /// extension (or its legacy `.deskspace-*.toml` extension), without `.toml`,
    /// or the whole name.
    pub fn name_from_path(self, path: &Path) -> String {
        let Some(file) = path.file_name().and_then(OsStr::to_str) else {
            return String::new();
        };
        strip_ascii_suffix(file, self.extension())
            .or_else(|| strip_ascii_suffix(file, self.legacy_extension()))
            .or_else(|| strip_ascii_suffix(file, ".toml"))
            .unwrap_or(file)
            .to_owned()
    }

    /// `path` with this kind's extension, so a name typed without one still
    /// saves as a file `list` finds. A trailing `.toml` or legacy extension is
    /// replaced; any other dot in the name stays.
    pub fn with_extension(self, path: &Path) -> PathBuf {
        let Some(name) = path.file_name().and_then(OsStr::to_str) else {
            return path.to_owned();
        };
        if strip_ascii_suffix(name, self.extension()).is_some() {
            return path.to_owned();
        }
        let stem = strip_ascii_suffix(name, self.legacy_extension())
            .or_else(|| strip_ascii_suffix(name, ".toml"))
            .unwrap_or(name);
        path.with_file_name(format!("{stem}{}", self.extension()))
    }

    /// Whether `path` is a file named like this kind's, ignoring case.
    fn names(self, path: &Path) -> bool {
        path.is_file()
            && path
                .file_name()
                .and_then(OsStr::to_str)
                .is_some_and(|name| {
                    strip_ascii_suffix(name, self.extension()).is_some()
                        || strip_ascii_suffix(name, self.legacy_extension()).is_some()
                })
    }
}

/// What every pack file starts with. A kind's file type includes it with
/// `#[serde(flatten)]`, so these keys sit at the top of the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PackHeader {
    /// The version of its kind's format the file was written in. A file
    /// without one reads as format 1, the first of every kind.
    pub format: u32,
    pub name: String,
    pub author: Option<String>,
}

impl Default for PackHeader {
    fn default() -> Self {
        Self {
            format: 1,
            name: String::new(),
            author: None,
        }
    }
}

impl PackHeader {
    /// The header with `name` and `author` cut to their limit, never inside
    /// a character.
    pub(crate) fn clamped(self) -> Self {
        Self {
            name: cut_to_limit(&self.name),
            author: self.author.as_deref().map(cut_to_limit),
            ..self
        }
    }

    /// Warns when the file at `path` was written in a newer format than
    /// `supported`. It still loads, as the configuration does, so an older
    /// build shows what it can.
    pub(crate) fn warn_if_newer(&self, path: &Path, supported: u32) {
        if self.format > supported {
            tracing::warn!(
                path = %path.display(),
                format = self.format,
                supported,
                "pack file is newer than this build"
            );
        }
    }
}

/// A pack `list` found: where it is and what its header says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub path: PathBuf,
    /// The file's header, clamped. An empty `name` is filled from the path.
    pub header: PackHeader,
}

/// The text of `path`, refused before it is read when the file is over `max`
/// bytes, so a huge file never reaches the parser.
pub fn read_capped(path: &Path, max: u64) -> Result<String, ConfigError> {
    let size = std::fs::metadata(path)
        .map_err(|source| ConfigError::io(path, source))?
        .len();
    if size > max {
        return Err(ConfigError::TooLarge {
            path: path.to_owned(),
            size,
            limit: max,
        });
    }
    std::fs::read_to_string(path).map_err(|source| ConfigError::io(path, source))
}

/// Every `kind` file directly in `dir`, sorted by name without case. A
/// missing folder is empty, and a file whose header does not read is skipped
/// with a warning, so one bad file never hides the others. Only the header is
/// read; a kind loads the rest of the file it needs.
pub fn list(dir: &Path, kind: PackKind) -> Vec<Listed> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            kind.names(&path).then_some(path)
        })
        .collect();
    // Cap by file name before reading any, so a huge folder stays cheap.
    paths.sort_by_cached_key(|path| file_name_key(path));
    paths.truncate(MAX_PACK_FILES);
    let mut packs: Vec<Listed> = paths
        .into_iter()
        .filter_map(|path| match read_header(&path, kind) {
            Ok(mut header) => {
                if header.name.is_empty() {
                    header.name = kind.name_from_path(&path);
                }
                Some(Listed { path, header })
            }
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "could not read a pack file");
                None
            }
        })
        .collect();
    packs.sort_by_cached_key(|pack| pack.header.name.to_lowercase());
    packs
}

/// The `kind` file at `path` parsed as `T`, after `read_capped` with the
/// kind's limit. The value is not clamped; each kind clamps its own.
pub(crate) fn parse<T: serde::de::DeserializeOwned>(
    path: &Path,
    kind: PackKind,
) -> Result<T, ConfigError> {
    let text = read_capped(path, kind.max_bytes())?;
    toml::from_str(&text).map_err(|error| ConfigError::Pack {
        kind,
        path: path.to_owned(),
        reason: error.to_string(),
    })
}

/// Writes `pack` at `path` as a `kind` file, creating its folder, through
/// the configuration's atomic write.
pub(crate) fn save<T: Serialize>(pack: &T, path: &Path, kind: PackKind) -> Result<(), ConfigError> {
    let text = toml::to_string_pretty(pack).map_err(|error| ConfigError::Pack {
        kind,
        path: path.to_owned(),
        reason: error.to_string(),
    })?;
    crate::store::write_atomic(path, &text)
}

/// The clamped header of the `kind` file at `path`. Keys outside the header
/// are ignored.
fn read_header(path: &Path, kind: PackKind) -> Result<PackHeader, ConfigError> {
    parse::<PackHeader>(path, kind).map(PackHeader::clamped)
}

/// `text` without `suffix`, ignoring case, or `None`.
fn strip_ascii_suffix<'a>(text: &'a str, suffix: &str) -> Option<&'a str> {
    let end = text.len().checked_sub(suffix.len())?;
    text.get(end..)
        .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix))
        .then(|| &text[..end])
}

/// The key that sorts pack files by name without reading them.
fn file_name_key(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// `text` cut to [`MAX_TEXT_CHARS`] characters, never inside one.
fn cut_to_limit(text: &str) -> String {
    text.chars().take(MAX_TEXT_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEME: PackKind = PackKind::Theme;

    fn write_pack(dir: &Path, file: &str, text: &str) -> PathBuf {
        let path = dir.join(file);
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn a_header_reads_from_a_file_with_other_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_pack(
            dir.path(),
            "sunset.plinth-theme.toml",
            "format = 2\nname = \"Sunset\"\nauthor = \"me\"\nextra = 3\n[look]\ngap = 4\n",
        );
        let header = read_header(&path, THEME).unwrap();
        assert_eq!(
            header,
            PackHeader {
                format: 2,
                name: "Sunset".to_owned(),
                author: Some("me".to_owned()),
            }
        );
    }

    #[test]
    fn a_missing_header_reads_as_format_one_with_no_name() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_pack(dir.path(), "bare.plinth-theme.toml", "");
        assert_eq!(read_header(&path, THEME).unwrap(), PackHeader::default());
        assert_eq!(PackHeader::default().format, 1);
    }

    #[test]
    fn a_long_name_and_author_are_cut_without_splitting_a_character() {
        let long = "é".repeat(MAX_TEXT_CHARS + 50);
        let header = PackHeader {
            format: 1,
            name: long.clone(),
            author: Some(long),
        }
        .clamped();
        assert_eq!(header.name, "é".repeat(MAX_TEXT_CHARS));
        assert_eq!(header.author, Some("é".repeat(MAX_TEXT_CHARS)));
    }

    #[test]
    fn a_file_over_the_cap_is_refused_before_it_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_pack(dir.path(), "huge.toml", &" ".repeat(101));
        match read_capped(&path, 100).unwrap_err() {
            ConfigError::TooLarge { size, limit, .. } => assert_eq!((size, limit), (101, 100)),
            other => panic!("expected TooLarge, got {other:?}"),
        }
        assert_eq!(
            read_capped(&path, 101).unwrap().len(),
            101,
            "the cap is inclusive"
        );
    }

    #[test]
    fn a_listing_is_sorted_by_name_and_skips_what_does_not_read() {
        let dir = tempfile::tempdir().unwrap();
        write_pack(dir.path(), "z.plinth-theme.toml", "name = \"apple\"\n");
        write_pack(dir.path(), "a.plinth-theme.toml", "name = \"Zebra\"\n");
        write_pack(dir.path(), "broken.plinth-theme.toml", "not = [");
        write_pack(dir.path(), "wrong.plinth-theme.toml", "name = 3\n");
        write_pack(dir.path(), "notes.txt", "name = \"Not a pack\"\n");
        let huge = format!("name = \"Huge\"\n{}", " ".repeat(64 * 1024));
        write_pack(dir.path(), "huge.plinth-theme.toml", &huge);

        let names: Vec<String> = list(dir.path(), THEME)
            .into_iter()
            .map(|pack| pack.header.name)
            .collect();
        assert_eq!(names, ["apple", "Zebra"], "sorted without case");
    }

    #[test]
    fn a_listing_keeps_each_pack_s_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_pack(dir.path(), "a.plinth-theme.toml", "name = \"A\"\n");
        let packs = list(dir.path(), THEME);
        assert_eq!(packs.len(), 1);
        assert_eq!(packs[0].path, path);
    }

    #[test]
    fn a_nameless_pack_is_listed_under_its_file_name() {
        let dir = tempfile::tempdir().unwrap();
        write_pack(dir.path(), "sunset.PLINTH-THEME.TOML", "[look]\ngap = 1\n");
        let packs = list(dir.path(), THEME);
        assert_eq!(packs.len(), 1);
        assert_eq!(packs[0].header.name, "sunset");
    }

    #[test]
    fn a_listing_reads_at_most_the_cap_of_files() {
        let dir = tempfile::tempdir().unwrap();
        for index in 0..=MAX_PACK_FILES {
            write_pack(dir.path(), &format!("{index:03}.plinth-theme.toml"), "");
        }
        let packs = list(dir.path(), THEME);
        assert_eq!(packs.len(), MAX_PACK_FILES);
        assert_eq!(
            packs.last().unwrap().header.name,
            format!("{:03}", MAX_PACK_FILES - 1),
            "the files past the cap by name are the ones left out"
        );
    }

    #[test]
    fn a_missing_or_empty_folder_lists_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert!(list(&dir.path().join("missing"), THEME).is_empty());
        assert!(list(dir.path(), THEME).is_empty());
    }

    #[test]
    fn a_name_comes_from_the_file_without_its_extension() {
        assert_eq!(
            THEME.name_from_path(Path::new("C:/themes/sunset.plinth-theme.toml")),
            "sunset"
        );
        assert_eq!(THEME.name_from_path(Path::new("plain.toml")), "plain");
        assert_eq!(
            THEME.name_from_path(Path::new("no-extension")),
            "no-extension"
        );
        assert_eq!(
            THEME.name_from_path(Path::new("SUNSET.PLINTH-THEME.TOML")),
            "SUNSET"
        );
    }

    #[test]
    fn a_multibyte_file_name_is_not_split() {
        let name = "ThèmesThèmesThèmesThèmes.txt";
        assert_eq!(THEME.name_from_path(Path::new(name)), name);
    }

    #[test]
    fn a_saved_name_gets_the_kind_s_extension() {
        assert_eq!(
            THEME.with_extension(Path::new("C:/themes/sunset")),
            Path::new("C:/themes/sunset.plinth-theme.toml")
        );
        assert_eq!(
            THEME.with_extension(Path::new("C:/themes/sunset.toml")),
            Path::new("C:/themes/sunset.plinth-theme.toml")
        );
        assert_eq!(
            THEME.with_extension(Path::new("C:/themes/sunset.PLINTH-THEME.TOML")),
            Path::new("C:/themes/sunset.PLINTH-THEME.TOML")
        );
        assert_eq!(
            THEME.with_extension(Path::new("C:/themes/Sunset v1.2")),
            Path::new("C:/themes/Sunset v1.2.plinth-theme.toml"),
            "a dot in the name is not an extension"
        );
        assert_eq!(
            THEME.with_extension(Path::new("C:/themes/sunset.deskspace-theme.toml")),
            Path::new("C:/themes/sunset.plinth-theme.toml")
        );
    }

    #[test]
    fn legacy_deskspace_packs_still_list_and_name_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        write_pack(
            dir.path(),
            "autumn.deskspace-theme.toml",
            "[look]\ngap = 2\n",
        );
        let packs = list(dir.path(), THEME);
        assert_eq!(packs.len(), 1);
        assert_eq!(packs[0].header.name, "autumn");
        assert_eq!(
            PackKind::Settings.name_from_path(Path::new("C:/old/work.DESKSPACE-SETTINGS.TOML")),
            "work"
        );
    }
}
