//! Where a space's items come from: the space itself, or a folder it mirrors.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::id::ItemId;
use crate::item::{CloudStatus, Item, ItemFacts, ItemKind};
use crate::lenient::known_or_default;

/// What fills a space. `Items` is a normal space whose items DeskSpace owns;
/// `Folder` is a lens, a live view of a real folder that DeskSpace never
/// moves, copies, or duplicates (ROADMAP D3, M4).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpaceSource {
    #[default]
    Items,
    Folder(FolderView),
}

impl SpaceSource {
    pub fn is_items(&self) -> bool {
        matches!(self, Self::Items)
    }

    pub fn folder(&self) -> Option<&FolderView> {
        match self {
            Self::Items => None,
            Self::Folder(view) => Some(view),
        }
    }
}

/// Why a lens's folder could not be opened or listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum UnavailableReason {
    /// The folder does not exist (deleted or moved off-volume).
    Missing,
    /// The folder's network share or mapped drive cannot be reached.
    Network,
    /// Any other failure (refused as the store, access denied, or unknown).
    Other,
}

impl UnavailableReason {
    /// The short heading shown in a lens's body, its title tooltip, and
    /// its Folder settings page note.
    pub const fn message(self) -> &'static str {
        match self {
            Self::Missing => "Folder not found",
            Self::Network => "Network location not available",
            Self::Other => "Folder not available",
        }
    }
}

/// How a lens derives its `Space.title` from its folder (ROADMAP D17). The
/// default is `Custom`, so a lens saved before this setting keeps its title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LensTitle {
    /// The folder's last part; a drive or share root keeps its whole path.
    FolderName,
    /// The path below the user's profile folder, or the profile's own name.
    ProfilePath,
    /// The folder's full path, with `\` separators.
    FullPath,
    /// The text the user typed.
    #[default]
    Custom,
}

/// A lens's bound folder and how its contents are shown. The view is saved
/// with the space; the items it produces are not (M4 phase 1). Its order
/// lives in `SpaceView.sort` (D17).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderView {
    /// The folder the lens mirrors.
    pub path: PathBuf,
    /// How the space's title follows the folder.
    #[serde(default, deserialize_with = "known_or_default")]
    pub title: LensTitle,
    pub show_hidden: bool,
    /// Whether non-Details views draw inline OneDrive availability glyphs
    /// before item labels. Details' Status column is controlled by its own
    /// column list.
    pub show_sync_status: bool,
    /// Whether the lens resizes to fit as its contents change. Off, it keeps
    /// its size and scrolls. A lens the user sized keeps its size either way.
    pub resize_to_fit: bool,
    /// "Show only": `*`/`?` patterns a file's name must match to be listed,
    /// when there are any. Folders are always listed, so they stay browsable
    /// (D18). Capped by `clamped`.
    pub include: Vec<String>,
    /// "Hide": `*`/`?` patterns whose matches are never listed, files and
    /// folders alike. Capped by `clamped`.
    pub exclude: Vec<String>,
    /// "Show at most": the most entries listed, counted after the filters in
    /// the lens's sort order, so "the 20 newest" is a sort by Date modified
    /// with a limit of 20. `0` lists every entry. Capped by `clamped`.
    pub limit: u32,
    /// "Modified": list only entries modified in the last this many days,
    /// files and folders alike; an entry with no modified time is left out.
    /// `0` lists entries of any age. Capped by `clamped`.
    pub modified_within_days: u32,
}

/// The most patterns each filter list keeps.
pub const MAX_PATTERNS: usize = 32;
/// The longest pattern kept, in characters: a Windows path's classic limit,
/// so any real name fits.
pub const MAX_PATTERN_LEN: usize = 260;
/// The largest "Show at most" kept: far past what a lens shows usefully.
pub const MAX_LENS_LIMIT: u32 = 100_000;
/// The longest "Modified" window kept, in days: about a century.
pub const MAX_MODIFIED_WITHIN_DAYS: u32 = 36_500;
/// How often a "Modified" window moves on, in seconds. The cutoff is
/// rounded down to this step, so the rules stay equal between steps and
/// the app only has the lists built again once a step passes.
pub const MODIFIED_WINDOW_STEP_SECS: u64 = 60 * 60;
const SECS_PER_DAY: u64 = 24 * 60 * 60;

impl Default for FolderView {
    fn default() -> Self {
        Self {
            path: PathBuf::new(),
            title: LensTitle::Custom,
            show_hidden: false,
            show_sync_status: true,
            resize_to_fit: false,
            include: Vec::new(),
            exclude: Vec::new(),
            limit: 0,
            modified_within_days: 0,
        }
    }
}

impl FolderView {
    /// The view with its filter lists made safe to match: each pattern
    /// trimmed and cut to `MAX_PATTERN_LEN` characters, empty and repeated
    /// ones dropped, and at most `MAX_PATTERNS` kept. A hand-edited config
    /// reaches these lists, so the cost of matching is bounded here. The
    /// limit and the "Modified" window are capped too.
    pub fn clamped(mut self) -> Self {
        self.include = clamp_patterns(self.include);
        self.exclude = clamp_patterns(self.exclude);
        self.limit = self.limit.min(MAX_LENS_LIMIT);
        self.modified_within_days = self.modified_within_days.min(MAX_MODIFIED_WITHIN_DAYS);
        self
    }

    /// The oldest modified time, in seconds since the Unix epoch, that the
    /// "Modified" window keeps at `now`, or `None` when the window is off.
    /// `now` is rounded down to `MODIFIED_WINDOW_STEP_SECS` first, so an entry
    /// can stay up to one step past its window.
    pub fn modified_after(&self, now: u64) -> Option<u64> {
        if self.modified_within_days == 0 {
            return None;
        }
        let step_start = now - now % MODIFIED_WINDOW_STEP_SECS;
        let window = u64::from(self.modified_within_days) * SECS_PER_DAY;
        Some(step_start.saturating_sub(window))
    }
}

fn clamp_patterns(patterns: Vec<String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for pattern in patterns {
        let pattern: String = pattern.trim().chars().take(MAX_PATTERN_LEN).collect();
        if !pattern.is_empty() && !kept.contains(&pattern) {
            kept.push(pattern);
        }
        if kept.len() == MAX_PATTERNS {
            break;
        }
    }
    kept
}

/// The title a lens shows for `view`, given its current title text and the
/// user's profile folder.
pub fn lens_title(view: &FolderView, current: &str, profile: &Path) -> String {
    match view.title {
        LensTitle::FolderName => folder_name(&view.path),
        LensTitle::ProfilePath => profile_path(&view.path, profile),
        LensTitle::FullPath => full_path(&view.path),
        LensTitle::Custom => current.to_owned(),
    }
}

/// The last part of `path`, or the whole path for a drive or share root.
fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| full_path(path))
}

/// The path below `profile`, the profile's own name for the profile itself,
/// or the whole path when `path` is outside it. Comparison is without case,
/// and `/` and `\` are alike.
fn profile_path(path: &Path, profile: &Path) -> String {
    let full = full_path(path);
    let profile_full = full_path(profile);
    let path_parts: Vec<&str> = full.trim_end_matches('\\').split('\\').collect();
    let profile_parts: Vec<&str> = profile_full.trim_end_matches('\\').split('\\').collect();
    if path_parts.len() < profile_parts.len()
        || !path_parts[..profile_parts.len()]
            .iter()
            .zip(&profile_parts)
            .all(|(a, b)| a.to_lowercase() == b.to_lowercase())
    {
        return full;
    }
    if path_parts.len() == profile_parts.len() {
        return folder_name(profile);
    }
    path_parts[profile_parts.len()..].join("\\")
}

/// `path` with `\` separators.
fn full_path(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\")
}

/// One entry the platform read from a lens's folder. Core does no IO, so the
/// watch worker hands these to a `LensBuilder`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderEntry {
    pub path: PathBuf,
    /// The shell's display name. Empty means the file stem.
    pub label: String,
    pub kind: ItemKind,
    /// Size in bytes; `None` for folders.
    pub size: Option<u64>,
    /// Last modification time in seconds since the Unix epoch.
    pub modified: Option<u64>,
    /// Creation time in seconds since the Unix epoch.
    pub created: Option<u64>,
    pub hidden: bool,
    pub cloud_status: CloudStatus,
}

impl FolderEntry {
    /// The item this entry becomes when it is new to the lens.
    pub fn into_item(self, id: ItemId) -> Item {
        let facts = ItemFacts {
            is_folder: self.kind == ItemKind::Folder,
            size: self.size,
            modified: self.modified,
            created: self.created,
            cloud_status: self.cloud_status,
            ..ItemFacts::default()
        };
        let item = Item::new(id, self.path, facts).with_kind(self.kind);
        if self.label.is_empty() {
            item
        } else {
            item.with_label(self.label)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_space_starts_with_its_own_items() {
        assert!(SpaceSource::default().is_items());
        assert!(SpaceSource::default().folder().is_none());
    }

    #[test]
    fn a_folder_lens_reports_its_view() {
        let view = FolderView {
            path: "C:/Users/me/Documents".into(),
            ..FolderView::default()
        };
        let source = SpaceSource::Folder(view.clone());
        assert!(!source.is_items());
        assert_eq!(source.folder(), Some(&view));
    }

    #[test]
    fn an_entry_becomes_an_item_with_its_facts_and_label() {
        let entry = FolderEntry {
            path: "C:/Users/me/Documents/report.docx".into(),
            label: "Report".into(),
            kind: ItemKind::File,
            size: Some(42),
            modified: Some(7),
            created: Some(5),
            hidden: false,
            cloud_status: CloudStatus::OnlineOnly,
        };
        let item = entry.into_item(ItemId(3));
        assert_eq!(item.id, ItemId(3));
        assert_eq!(item.label, "Report");
        assert_eq!(item.kind, ItemKind::File);
        assert_eq!(item.size, Some(42));
        assert_eq!(item.modified, Some(7));
        assert_eq!(item.created, Some(5));
        assert_eq!(item.cloud_status, CloudStatus::OnlineOnly);
    }

    #[test]
    fn an_entry_without_a_label_uses_the_file_stem() {
        let entry = FolderEntry {
            path: "C:/Users/me/Documents/report.docx".into(),
            label: String::new(),
            kind: ItemKind::File,
            size: None,
            modified: None,
            created: None,
            hidden: false,
            cloud_status: CloudStatus::None,
        };
        assert_eq!(entry.into_item(ItemId(1)).label, "report");
    }

    fn view(path: &str, title: LensTitle) -> FolderView {
        FolderView {
            path: path.into(),
            title,
            ..FolderView::default()
        }
    }

    #[test]
    fn a_lens_title_follows_the_folder_name() {
        let profile = Path::new("C:/Users/me");
        assert_eq!(
            lens_title(
                &view("C:/Users/me/Downloads", LensTitle::FolderName),
                "",
                profile
            ),
            "Downloads"
        );
        assert_eq!(
            lens_title(&view(r"D:\", LensTitle::FolderName), "", profile),
            r"D:\"
        );
        assert_eq!(
            lens_title(&view(r"\\server\share", LensTitle::FolderName), "", profile),
            r"\\server\share"
        );
    }

    #[test]
    fn a_lens_title_can_follow_the_path_below_the_profile() {
        let profile = Path::new(r"C:\Users\me");
        assert_eq!(
            lens_title(
                &view(r"C:\Users\me\Documents\Work", LensTitle::ProfilePath),
                "",
                profile
            ),
            r"Documents\Work"
        );
        assert_eq!(
            lens_title(&view(r"C:\Users\me", LensTitle::ProfilePath), "", profile),
            "me"
        );
        assert_eq!(
            lens_title(&view(r"D:\Stuff", LensTitle::ProfilePath), "", profile),
            r"D:\Stuff"
        );
        assert_eq!(
            lens_title(
                &view("c:/users/ME/Documents/Work", LensTitle::ProfilePath),
                "",
                profile
            ),
            r"Documents\Work"
        );
    }

    #[test]
    fn a_lens_title_can_be_the_full_path_or_custom_text() {
        let profile = Path::new("C:/Users/me");
        assert_eq!(
            lens_title(
                &view("C:/Users/me/Documents", LensTitle::FullPath),
                "",
                profile
            ),
            r"C:\Users\me\Documents"
        );
        assert_eq!(
            lens_title(
                &view("C:/Users/me/Documents", LensTitle::Custom),
                "Mine",
                profile
            ),
            "Mine"
        );
    }

    #[test]
    fn a_lens_without_a_title_setting_loads_as_custom() {
        let view: FolderView = toml::from_str("path = 'C:/Temp'\n").unwrap();
        assert_eq!(view.title, LensTitle::Custom);
    }

    #[test]
    fn a_lens_ignores_the_retired_sort_fields() {
        // The order moved to `SpaceView.sort`. Lenses are unreleased, so
        // an old file's fields are dropped rather than migrated.
        let view: FolderView = toml::from_str(
            "path = 'C:/Temp'\nsort = 'size'\ndescending = true\nfolders_first = true\n",
        )
        .unwrap();
        assert_eq!(view.path, PathBuf::from("C:/Temp"));
        assert!(!view.show_hidden);
    }

    #[test]
    fn a_lens_saved_before_smart_lenses_lists_everything() {
        let view: FolderView = toml::from_str("path = 'C:/Temp'\n").unwrap();
        assert_eq!(view.limit, 0);
        assert_eq!(view.modified_within_days, 0);
        assert_eq!(view.modified_after(1_000_000), None);
    }

    #[test]
    fn a_hostile_limit_and_window_load_capped() {
        let view: FolderView = toml::from_str(
            "path = 'C:/Temp'\nlimit = 4294967295\nmodified_within_days = 4294967295\n",
        )
        .unwrap();
        let view = view.clamped();
        assert_eq!(view.limit, MAX_LENS_LIMIT);
        assert_eq!(view.modified_within_days, MAX_MODIFIED_WITHIN_DAYS);
        assert_eq!(view.modified_after(5), Some(0), "never before the epoch");
    }

    #[test]
    fn the_modified_window_moves_on_once_a_step() {
        let view = FolderView {
            modified_within_days: 7,
            ..FolderView::default()
        };
        let step = MODIFIED_WINDOW_STEP_SECS;
        let week = 7 * SECS_PER_DAY;
        let now = 500_000 * step;
        assert_eq!(view.modified_after(now), Some(now - week));
        assert_eq!(
            view.modified_after(now + step - 1),
            Some(now - week),
            "equal within a step, so the rules do not change"
        );
        assert_eq!(view.modified_after(now + step), Some(now + step - week));
    }

    #[test]
    fn a_lens_without_show_sync_status_defaults_to_true_and_round_trips() {
        let saved: FolderView = toml::from_str("path = 'C:/Temp'\n").unwrap();
        assert!(saved.show_sync_status);

        let off = FolderView {
            path: "C:/Temp".into(),
            show_sync_status: false,
            ..FolderView::default()
        };
        let encoded = toml::to_string(&off).unwrap();
        let decoded: FolderView = toml::from_str(&encoded).unwrap();
        assert!(!decoded.show_sync_status);

        let on = FolderView {
            show_sync_status: true,
            ..off
        };
        let decoded_on: FolderView = toml::from_str(&toml::to_string(&on).unwrap()).unwrap();
        assert!(decoded_on.show_sync_status);
    }

    #[test]
    fn unavailable_reason_messages_describe_each_case() {
        assert_eq!(UnavailableReason::Missing.message(), "Folder not found");
        assert_eq!(
            UnavailableReason::Network.message(),
            "Network location not available"
        );
        assert_eq!(UnavailableReason::Other.message(), "Folder not available");
    }
}
