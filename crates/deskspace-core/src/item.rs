use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::geometry::Point;
use crate::id::ItemId;
use crate::lenient::known_or_default;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ItemKind {
    File,
    Folder,
    Shortcut,
    Drive,
    #[default]
    Other,
}

impl ItemKind {
    /// The kind of `path`: a folder when the caller found one there, otherwise
    /// decided by the extension alone.
    pub fn classify(path: &Path, is_folder: bool) -> Self {
        if is_folder {
            return Self::Folder;
        }
        match path
            .extension()
            .and_then(OsStr::to_str)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("lnk") | Some("url") => Self::Shortcut,
            Some(_) => Self::File,
            None => Self::Other,
        }
    }
}

/// Whether `path` names a shortcut file (`.lnk` or `.url`, in any case), by
/// its extension alone, so a drop target and the app that handles the drop
/// agree without reading the disk. A normal space holds shortcuts: a plain
/// drop moves a shortcut file into its store and links to anything else
/// (ROADMAP D3).
pub fn is_shortcut_file(path: &Path) -> bool {
    ItemKind::classify(path, false) == ItemKind::Shortcut
}

/// How items are ordered: the field a `SortRule` compares first. The saved
/// spelling is part of a space's config, so a variant is never renamed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortKey {
    #[default]
    Name,
    Kind,
    Size,
    Modified,
    /// When the item was created; Explorer's "Date created".
    Created,
    /// OneDrive cloud availability state in a OneDrive lens.
    Status,
}

/// OneDrive cloud availability state of an item, read from file attributes
/// without opening or hydrating placeholders. Outside OneDrive, items stay
/// `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudStatus {
    #[default]
    None,
    /// Placeholder stored in the cloud (`FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`,
    /// `FILE_ATTRIBUTE_OFFLINE`, or `FILE_ATTRIBUTE_RECALL_ON_OPEN` /
    /// `FILE_ATTRIBUTE_UNPINNED` / `System.StorageProviderState == 1` on a
    /// OneDrive folder).
    OnlineOnly,
    /// Locally available in a OneDrive folder (`Available on this device`).
    Available,
    /// Pinned for offline use (`FILE_ATTRIBUTE_PINNED`).
    AlwaysAvailable,
}

impl CloudStatus {
    /// Whether no cloud status applies, so serialization leaves it out.
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }

    /// Explorer's Status tooltip wording for this state, or `None` outside
    /// OneDrive.
    pub const fn label(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::OnlineOnly => Some("Available when online"),
            Self::Available => Some("Available on this device"),
            Self::AlwaysAvailable => Some("Always available on this device"),
        }
    }
}

/// What the file system knows about an item's path, read by the caller (core
/// does no IO). The default is what an unreadable path yields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ItemFacts {
    pub is_folder: bool,
    /// Size in bytes; `None` for folders.
    pub size: Option<u64>,
    /// Last modification time in seconds since the Unix epoch.
    pub modified: Option<u64>,
    /// Creation time in seconds since the Unix epoch.
    pub created: Option<u64>,
    pub compressed: bool,
    pub encrypted: bool,
    pub cloud_status: CloudStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: ItemId,
    pub path: PathBuf,
    pub label: String,
    #[serde(default, deserialize_with = "known_or_default")]
    pub kind: ItemKind,
    /// Top-left of the item's grid cell, relative to its space's content area.
    #[serde(default)]
    pub position: Point,
    /// File size in bytes, from the `ItemFacts` the item was created with.
    /// `None` for folders and paths that cannot be read.
    #[serde(default)]
    pub size: Option<u64>,
    /// Last modification time in seconds since the Unix epoch, from the
    /// item's `ItemFacts`. `None` when unavailable.
    #[serde(default)]
    pub modified: Option<u64>,
    /// Creation time in seconds since the Unix epoch, from the item's
    /// `ItemFacts`. `None` when unavailable, and for an item saved before it
    /// was recorded.
    #[serde(default)]
    pub created: Option<u64>,
    /// NTFS compressed attribute, for Explorer's compressed label color
    /// (`SSF_SHOWCOMPCOLOR`).
    #[serde(default)]
    pub compressed: bool,
    /// NTFS encrypted attribute, for Explorer's encrypted label color.
    #[serde(default)]
    pub encrypted: bool,
    /// OneDrive cloud availability state, from `ItemFacts`.
    #[serde(
        default,
        skip_serializing_if = "CloudStatus::is_none",
        deserialize_with = "known_or_default"
    )]
    pub cloud_status: CloudStatus,
}

impl Item {
    pub fn new(id: ItemId, path: impl Into<PathBuf>, facts: ItemFacts) -> Self {
        let path = path.into();
        Self {
            id,
            kind: ItemKind::classify(&path, facts.is_folder),
            label: default_label(&path),
            path,
            position: Point::ZERO,
            size: facts.size,
            modified: facts.modified,
            created: facts.created,
            compressed: facts.compressed,
            encrypted: facts.encrypted,
            cloud_status: facts.cloud_status,
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn with_kind(mut self, kind: ItemKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn file_name(&self) -> Option<&str> {
        self.path.file_name().and_then(OsStr::to_str)
    }
}

fn default_label(path: &Path) -> String {
    path.file_stem()
        .or_else(|| path.file_name())
        .and_then(OsStr::to_str)
        .unwrap_or("Unknown")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_strips_extension() {
        let item = Item::new(
            ItemId(1),
            "C:/Users/me/Desktop/report.docx",
            ItemFacts::default(),
        );
        assert_eq!(item.label, "report");
    }

    #[test]
    fn shortcut_kind_detected_by_extension() {
        assert_eq!(
            ItemKind::classify(Path::new("thing.lnk"), false),
            ItemKind::Shortcut
        );
    }

    #[test]
    fn shortcut_files_are_recognized_in_any_case() {
        assert!(is_shortcut_file(Path::new(r"C:\Start\Notepad.lnk")));
        assert!(is_shortcut_file(Path::new(r"C:\Links\Docs.URL")));
        assert!(!is_shortcut_file(Path::new(r"C:\Desktop\notes.txt")));
        assert!(!is_shortcut_file(Path::new(r"C:\Desktop\lnk")));
    }

    #[test]
    fn a_folder_is_a_folder_whatever_its_extension() {
        assert_eq!(
            ItemKind::classify(Path::new("archive.zip"), true),
            ItemKind::Folder
        );
    }

    #[test]
    fn new_item_takes_its_facts() {
        let facts = ItemFacts {
            size: Some(42),
            modified: Some(7),
            created: Some(5),
            compressed: true,
            ..ItemFacts::default()
        };
        let item = Item::new(ItemId(1), "C:/a.txt", facts);
        assert_eq!(item.kind, ItemKind::File);
        assert_eq!((item.size, item.modified), (Some(42), Some(7)));
        assert_eq!(item.created, Some(5));
        assert!(item.compressed && !item.encrypted);
    }

    #[test]
    fn cloud_status_round_trips_and_unknown_loads_as_none() {
        let plain = Item::new(ItemId(1), "C:/a.txt", ItemFacts::default());
        let text = toml::to_string(&plain).unwrap();
        assert!(!text.contains("cloud_status"), "{text}");
        assert_eq!(toml::from_str::<Item>(&text).unwrap(), plain);

        for status in [
            CloudStatus::OnlineOnly,
            CloudStatus::Available,
            CloudStatus::AlwaysAvailable,
        ] {
            let item = Item::new(
                ItemId(2),
                "C:/b.txt",
                ItemFacts {
                    cloud_status: status,
                    ..ItemFacts::default()
                },
            );
            let serialized = toml::to_string(&item).unwrap();
            assert_eq!(toml::from_str::<Item>(&serialized).unwrap(), item);
        }

        let unknown = "id = 3\npath = 'C:/c.txt'\nlabel = 'c'\ncloud_status = 'future_sync'\n";
        assert_eq!(
            toml::from_str::<Item>(unknown).unwrap().cloud_status,
            CloudStatus::None
        );
    }
}
