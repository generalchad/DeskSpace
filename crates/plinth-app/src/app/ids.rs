//! Timer and popup-menu ids and the menu preset tables.

use plinth_core::{Column, SortKey, ViewMode};

/// The app's timers, delivered back as `Event::Timer` with the variant's
/// value as the id. Never renumber one; a new timer takes the highest value
/// plus one and joins `ALL`, and `App::on_timer`'s exhaustive match asks for
/// its handler. Each delay constant lives in the module that starts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Timer {
    /// The debounced configuration save.
    Autosave = 1,
    /// The blinking edit caret.
    Caret = 2,
    /// The delayed item info tip.
    InfoTip = 3,
    /// The periodic update check (`app/update.rs`).
    Update = 4,
    /// The settings-window highlight on a space.
    Highlight = 5,
    /// The deferred settings preview.
    Preview = 6,
    /// The type-to-select prefix buffer.
    Type = 7,
    /// The desktop-takeover health check.
    Health = 8,
    /// The quiet-moment poll of a downloaded automatic update
    /// (`app/update.rs`).
    UpdateIdle = 9,
    /// Hiding the zoom pop-up (`app/zoom.rs`).
    ZoomBar = 10,
    /// Moving new log lines into the debug window's console
    /// (`app/debug.rs`).
    DebugLog = 11,
    /// Reading the debug window's values again (`app/debug/`).
    DebugRefresh = 12,
    /// Looking for a rename Explorer started in its hidden desktop view
    /// (`app/rename.rs`).
    ExplorerRename = 13,
    /// Showing the icon-download consent question (`app/space_icons.rs`).
    IconConsent = 14,
    /// Clearing the spaces' notice bars (`app/lens.rs`).
    Notice = 15,
    /// Moving the lenses' "Modified" windows on (`app/lens.rs`).
    LensWindow = 16,
    /// Fold auto-open / auto-refold / idle-fold scheduler (`app/fold.rs`).
    FoldTick = 17,
    /// Masking a space again after the pointer left it (`app/privacy.rs`).
    PrivacyMask = 18,
    /// Checking whether a seasonal app icon started or ended (`app/seasonal.rs`).
    SeasonalIcon = 19,
    /// Measuring another batch of a lens's Details rows.
    FitColumns = 20,
    /// Reveal startup windows even if an icon or folder is slow.
    StartupIcons = 21,
}

impl Timer {
    pub(crate) const ALL: [Self; 21] = [
        Self::Autosave,
        Self::Caret,
        Self::InfoTip,
        Self::Update,
        Self::Highlight,
        Self::Preview,
        Self::Type,
        Self::Health,
        Self::UpdateIdle,
        Self::ZoomBar,
        Self::DebugLog,
        Self::DebugRefresh,
        Self::ExplorerRename,
        Self::IconConsent,
        Self::Notice,
        Self::LensWindow,
        Self::FoldTick,
        Self::PrivacyMask,
        Self::SeasonalIcon,
        Self::FitColumns,
        Self::StartupIcons,
    ];

    pub(crate) fn from_id(id: usize) -> Option<Self> {
        Self::ALL.into_iter().find(|timer| *timer as usize == id)
    }
}

/// The app's popup-menu ids, passed to the platform as the variant's value.
/// Never renumber one; a new entry takes the highest value plus one and joins
/// `ALL`. Every value stays below `0x8000`, where the shell's item-menu ids
/// start (`shell_items::SHELL_FIRST_ID`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum MenuId {
    Fold = 1,
    Lock = 2,
    NewSpace = 3,
    Settings = 4,
    ToggleVisible = 5,
    Exit = 6,
    Delete = 7,
    Fit = 8,
    // 9 was the item menu's "Remove from space"; it stays unused.
    Rename = 10,
    RenameItem = 11,
    CheckUpdates = 12,
    InstallUpdate = 13,
    Opacity100 = 20,
    Opacity80 = 21,
    Opacity60 = 22,
    Opacity40 = 23,
    Opacity20 = 24,
    SpaceTint = 25,
    SpaceText = 26,
    ResetAppearance = 27,
    SpaceSettings = 28,
    IconSizeSmall = 41,
    IconSizeMedium = 42,
    IconSizeLarge = 43,
    IconSizeXLarge = 44,
    // 30-36 were the one-off sort presets; they are never reused.
    NewShortcutApps = 45,
    NewShortcutCustom = 46,
    PasteShortcut = 47,
    AddFiles = 48,
    /// The tray's "Debug…", only with `--debug` (ROADMAP D14).
    Debug = 49,
    Undo = 50,
    Redo = 51,
    /// A lens's "Open folder".
    OpenFolder = 52,
    /// A lens's "Change folder…".
    ChangeFolder = 53,
    /// A space's "Folders first" toggle, in its Sort by submenu.
    FoldersFirst = 54,
    /// A lens's "Show hidden files" toggle, in its Sort by submenu.
    ShowHidden = 55,
    /// "New lens…", under New space in every menu that has it.
    NewLens = 56,
    /// The View submenu's icon views (D17).
    ViewIcons = 57,
    ViewExtraLargeIcons = 58,
    ViewLargeIcons = 59,
    ViewMediumIcons = 60,
    /// Small icons: inline cells placed by order.
    ViewSmallIcons = 68,
    /// List: inline cells in columns that scroll sideways.
    ViewList = 69,
    /// Details: full-width rows under a header.
    ViewDetails = 70,
    /// The View submenu's "Status bar" toggle.
    StatusBar = 71,
    /// Tiles.
    ViewTiles = 72,
    /// Content.
    ViewContent = 73,
    /// The Sort by submenu's keys (D17).
    SortByName = 61,
    SortByModified = 62,
    SortByKind = 63,
    SortBySize = 64,
    /// The Sort by submenu's direction.
    SortAscending = 65,
    SortDescending = 66,
    /// A space's "Keep sorted" toggle, last in its Sort by submenu (D17).
    KeepSorted = 67,
    /// The Sort by submenu's "Date created", after Size.
    SortByCreated = 74,
    /// The View submenu's "File name extensions" check.
    FileExtensions = 75,
    /// The Details header menu's check per column.
    ColumnName = 76,
    ColumnModified = 77,
    ColumnKind = 78,
    ColumnSize = 79,
    ColumnCreated = 80,
    /// The View submenu's "Compact view" check.
    CompactView = 81,
    /// The Group by submenu: no grouping, the keys, and the direction.
    GroupNone = 82,
    GroupByName = 83,
    GroupByModified = 84,
    GroupByKind = 85,
    GroupBySize = 86,
    GroupByCreated = 87,
    GroupAscending = 88,
    GroupDescending = 89,
    /// The Details header menu's "Size all columns to fit" (D25).
    SizeColumnsToFit = 90,
    SortByStatus = 91,
    ColumnStatus = 92,
    GroupByStatus = 93,
    /// The tray's "Peek spaces" / "Dismiss peek" entry (D32).
    Peek = 94,
    /// A space's "Filter items…" entry (D33).
    FilterItems = 95,
    /// A browsed lens's "Go to lens folder" entry (F-75).
    GoToLensFolder = 96,
    /// The View submenu's "File thumbnails" check (F-100, D51).
    FileThumbnails = 97,
    /// The Tabs submenu's "Show tabs" toggle (F-49, D45).
    TabsToggle = 98,
    /// The Tabs submenu's "Previous page" entry (F-49, D45).
    TabsPrevPage = 99,
    /// The Tabs submenu's "Next page" entry (F-49, D45).
    TabsNextPage = 100,
    /// A grouped space's "Detach tab" entry (D45).
    DetachTab = 101,
    /// A lens's "New filter tab" presets (F-102, D45), in `FILTER_PRESETS`.
    FilterTabPictures = 102,
    FilterTabDocuments = 103,
    FilterTabVideos = 104,
    FilterTabMusic = 105,
    FilterTabArchives = 106,
    FilterTabInstallers = 107,
    /// A lens's "New filter tab" entry that opens the new tab's Folder page.
    FilterTabCustom = 108,
    /// Keeps a temporarily unfolded space permanently open (D36).
    PinUnfolded = 109,
    /// The space Privacy submenu's "Privacy mode" check (D34).
    PrivacyMode = 110,
    /// The space Privacy submenu's "Hide from screen capture" check (D34).
    HideFromCapture = 111,
    /// The tray's "Privacy mode" check, for every space (D34).
    GlobalPrivacy = 112,
    /// The tray's "Quick-hide" toggle, hiding spaces and desktop icons (D35).
    QuickHide = 113,
    /// The space menu's "Never hide" check, keeping the space visible during
    /// Quick-hide (D35).
    NeverHide = 114,
}

impl MenuId {
    pub(crate) const ALL: [Self; 95] = [
        Self::Fold,
        Self::Lock,
        Self::NewSpace,
        Self::Settings,
        Self::ToggleVisible,
        Self::Exit,
        Self::Delete,
        Self::Fit,
        Self::Rename,
        Self::RenameItem,
        Self::CheckUpdates,
        Self::InstallUpdate,
        Self::Opacity100,
        Self::Opacity80,
        Self::Opacity60,
        Self::Opacity40,
        Self::Opacity20,
        Self::SpaceTint,
        Self::SpaceText,
        Self::ResetAppearance,
        Self::SpaceSettings,
        Self::IconSizeSmall,
        Self::IconSizeMedium,
        Self::IconSizeLarge,
        Self::IconSizeXLarge,
        Self::NewShortcutApps,
        Self::NewShortcutCustom,
        Self::PasteShortcut,
        Self::AddFiles,
        Self::Debug,
        Self::Undo,
        Self::Redo,
        Self::OpenFolder,
        Self::ChangeFolder,
        Self::FoldersFirst,
        Self::ShowHidden,
        Self::NewLens,
        Self::ViewIcons,
        Self::ViewExtraLargeIcons,
        Self::ViewLargeIcons,
        Self::ViewMediumIcons,
        Self::SortByName,
        Self::SortByModified,
        Self::SortByKind,
        Self::SortBySize,
        Self::SortAscending,
        Self::SortDescending,
        Self::KeepSorted,
        Self::ViewSmallIcons,
        Self::ViewList,
        Self::ViewDetails,
        Self::StatusBar,
        Self::ViewTiles,
        Self::ViewContent,
        Self::SortByCreated,
        Self::FileExtensions,
        Self::ColumnName,
        Self::ColumnModified,
        Self::ColumnKind,
        Self::ColumnSize,
        Self::ColumnCreated,
        Self::CompactView,
        Self::GroupNone,
        Self::GroupByName,
        Self::GroupByModified,
        Self::GroupByKind,
        Self::GroupBySize,
        Self::GroupByCreated,
        Self::GroupAscending,
        Self::GroupDescending,
        Self::SizeColumnsToFit,
        Self::SortByStatus,
        Self::ColumnStatus,
        Self::GroupByStatus,
        Self::Peek,
        Self::FilterItems,
        Self::GoToLensFolder,
        Self::FileThumbnails,
        Self::TabsToggle,
        Self::TabsPrevPage,
        Self::TabsNextPage,
        Self::DetachTab,
        Self::FilterTabPictures,
        Self::FilterTabDocuments,
        Self::FilterTabVideos,
        Self::FilterTabMusic,
        Self::FilterTabArchives,
        Self::FilterTabInstallers,
        Self::FilterTabCustom,
        Self::PinUnfolded,
        Self::PrivacyMode,
        Self::HideFromCapture,
        Self::GlobalPrivacy,
        Self::QuickHide,
        Self::NeverHide,
    ];

    pub(crate) fn from_id(id: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|menu| *menu as u32 == id)
    }
}

/// A block of popup-menu ids for entries made one per element of a list,
/// such as a lens's pages: the entry for element `index` is `base + index`,
/// for at most `limit` elements, so a long list never makes an oversized
/// menu. Each block stays below `shell_items::SHELL_FIRST_ID`, and no two
/// overlap (`menu_ids_stay_below_the_shell_range`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MenuRange {
    base: u32,
    pub(crate) limit: usize,
}

impl MenuRange {
    /// The id of element `index`, or `None` past the limit.
    pub(crate) fn id(self, index: usize) -> Option<u32> {
        (index < self.limit).then(|| self.base + index as u32)
    }

    /// The element `id` stands for, or `None` for an id outside the block.
    pub(crate) fn index(self, id: u32) -> Option<usize> {
        let index = id.checked_sub(self.base)? as usize;
        (index < self.limit).then_some(index)
    }
}

/// The Tabs submenu's page entries (F-49, D45).
pub(crate) const TAB_PAGE_MENU: MenuRange = MenuRange {
    base: 2000,
    limit: 64,
};
/// The "Add to group" submenu's entries, one per other space (D45).
pub(crate) const ADD_TO_GROUP_MENU: MenuRange = MenuRange {
    base: 2100,
    limit: 64,
};

/// A way to make a new shortcut in a space (F-53, F-54).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NewShortcut {
    /// Pick apps from the Applications folder.
    Apps,
    /// Describe the target by hand.
    Custom,
    /// Shortcut to the items on the clipboard.
    Paste,
}

/// The "New shortcut" submenu: menu id, label, and what it makes. Shared by
/// the space menu and the settings window's Items page.
pub(crate) const NEW_SHORTCUT_ENTRIES: [(MenuId, &str, NewShortcut); 3] = [
    (
        MenuId::NewShortcutApps,
        "From installed apps\u{2026}",
        NewShortcut::Apps,
    ),
    (
        MenuId::NewShortcutCustom,
        "Custom shortcut\u{2026}",
        NewShortcut::Custom,
    ),
    (MenuId::PasteShortcut, "Paste shortcut", NewShortcut::Paste),
];

/// The tint-opacity presets the Appearance submenu offers: menu id, label, and
/// the space's tint opacity in percent. Drives both the submenu and how a
/// choice is handled.
pub(crate) const OPACITY_PRESETS: [(MenuId, &str, u8); 5] = [
    (MenuId::Opacity100, "Opacity 100%", 100),
    (MenuId::Opacity80, "Opacity 80%", 80),
    (MenuId::Opacity60, "Opacity 60%", 60),
    (MenuId::Opacity40, "Opacity 40%", 40),
    (MenuId::Opacity20, "Opacity 20%", 20),
];

/// The filter tabs a lens's "New filter tab" submenu offers (F-102, D45):
/// menu id, the new tab's title, and its "Show only" patterns. Matching
/// ignores case.
pub(crate) const FILTER_PRESETS: [(MenuId, &str, &[&str]); 6] = [
    (
        MenuId::FilterTabPictures,
        "Pictures",
        &[
            "*.jpg", "*.jpeg", "*.png", "*.gif", "*.bmp", "*.webp", "*.heic", "*.heif", "*.tif",
            "*.tiff", "*.svg", "*.ico",
        ],
    ),
    (
        MenuId::FilterTabDocuments,
        "Documents",
        &[
            "*.pdf", "*.doc", "*.docx", "*.xls", "*.xlsx", "*.ppt", "*.pptx", "*.odt", "*.ods",
            "*.odp", "*.rtf", "*.txt", "*.md", "*.csv",
        ],
    ),
    (
        MenuId::FilterTabVideos,
        "Videos",
        &[
            "*.mp4", "*.m4v", "*.mov", "*.mkv", "*.avi", "*.wmv", "*.webm", "*.mpg", "*.mpeg",
        ],
    ),
    (
        MenuId::FilterTabMusic,
        "Music",
        &[
            "*.mp3", "*.m4a", "*.aac", "*.flac", "*.wav", "*.ogg", "*.opus", "*.wma",
        ],
    ),
    (
        MenuId::FilterTabArchives,
        "Archives",
        &[
            "*.zip", "*.7z", "*.rar", "*.tar", "*.gz", "*.tgz", "*.bz2", "*.xz", "*.cab",
        ],
    ),
    (
        MenuId::FilterTabInstallers,
        "Installers",
        &[
            "*.exe",
            "*.msi",
            "*.msix",
            "*.msixbundle",
            "*.appx",
            "*.appxbundle",
        ],
    ),
];

/// The icon-size choices the "Icon size" submenu offers: menu id, label, and
/// the space's icon size in percent.
pub(crate) const ICON_SIZE_PRESETS: [(MenuId, &str, u8); 4] = [
    (MenuId::IconSizeSmall, "Small", 75),
    (MenuId::IconSizeMedium, "Medium", 100),
    (MenuId::IconSizeLarge, "Large", 150),
    (MenuId::IconSizeXLarge, "Extra large", 200),
];

/// Converts an `ICON_SIZE_PRESETS` percentage (relative to 48 px at 96 DPI)
/// into logical 96-DPI pixels for `SpaceView.icon_size`.
pub(crate) fn icon_size_preset_px(percent: u8) -> u16 {
    ((u32::from(percent) * plinth_platform::ITEM_ICON_SIZE as u32 + 50) / 100) as u16
}

/// The Sort by submenu's key choices: menu id and the key it picks, in
/// `SORT_KEYS` order. Drives both the submenu and how a choice is handled.
pub(crate) const SORT_MENU_IDS: [(MenuId, SortKey); 6] = [
    (MenuId::SortByName, SortKey::Name),
    (MenuId::SortByModified, SortKey::Modified),
    (MenuId::SortByKind, SortKey::Kind),
    (MenuId::SortBySize, SortKey::Size),
    (MenuId::SortByCreated, SortKey::Created),
    (MenuId::SortByStatus, SortKey::Status),
];

/// The Group by submenu's keys, in `SORT_KEYS`'s order.
pub(crate) const GROUP_MENU_IDS: [(MenuId, SortKey); 6] = [
    (MenuId::GroupByName, SortKey::Name),
    (MenuId::GroupByModified, SortKey::Modified),
    (MenuId::GroupByKind, SortKey::Kind),
    (MenuId::GroupBySize, SortKey::Size),
    (MenuId::GroupByCreated, SortKey::Created),
    (MenuId::GroupByStatus, SortKey::Status),
];

/// The Details header menu's entries, in the order it lists them.
pub(crate) const COLUMN_MENU_IDS: [(MenuId, Column); 6] = [
    (MenuId::ColumnName, Column::Name),
    (MenuId::ColumnStatus, Column::Status),
    (MenuId::ColumnModified, Column::Modified),
    (MenuId::ColumnKind, Column::Kind),
    (MenuId::ColumnSize, Column::Size),
    (MenuId::ColumnCreated, Column::Created),
];

/// The View submenu's choices: one per view, in `VIEW_MODES` order.
pub(crate) const VIEW_PRESETS: [(MenuId, ViewMode); 9] = [
    (MenuId::ViewIcons, ViewMode::Icons),
    (MenuId::ViewExtraLargeIcons, ViewMode::ExtraLargeIcons),
    (MenuId::ViewLargeIcons, ViewMode::LargeIcons),
    (MenuId::ViewMediumIcons, ViewMode::MediumIcons),
    (MenuId::ViewSmallIcons, ViewMode::SmallIcons),
    (MenuId::ViewList, ViewMode::List),
    (MenuId::ViewDetails, ViewMode::Details),
    (MenuId::ViewTiles, ViewMode::Tiles),
    (MenuId::ViewContent, ViewMode::Content),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_ids_round_trip() {
        for timer in Timer::ALL {
            assert_eq!(Timer::from_id(timer as usize), Some(timer));
        }
        let next_free = Timer::ALL
            .iter()
            .map(|timer| *timer as usize)
            .max()
            .unwrap_or(0)
            + 1;
        assert_eq!(Timer::from_id(0), None);
        assert_eq!(Timer::from_id(next_free), None);
    }

    #[test]
    fn menu_ids_round_trip() {
        for menu in MenuId::ALL {
            assert_eq!(MenuId::from_id(menu as u32), Some(menu));
        }
        assert_eq!(MenuId::from_id(0), None);
        assert_eq!(MenuId::from_id(9), None);
    }

    #[test]
    fn menu_ids_stay_below_the_shell_range() {
        // `shell_items::SHELL_FIRST_ID`: the shell's item-menu ids start here.
        for menu in MenuId::ALL {
            assert!((menu as u32) < 0x8000, "{menu:?} is in the shell's range");
        }
        let ranges = [TAB_PAGE_MENU, ADD_TO_GROUP_MENU];
        for (index, range) in ranges.iter().enumerate() {
            let end = range.base + range.limit as u32;
            assert!(end <= 0x8000, "{range:?} reaches the shell's range");
            assert!(
                MenuId::ALL
                    .iter()
                    .all(|&menu| range.index(menu as u32).is_none()),
                "{range:?} holds a fixed id"
            );
            for other in &ranges[index + 1..] {
                assert!(end <= other.base || other.base + other.limit as u32 <= range.base);
            }
        }
        assert_eq!(TAB_PAGE_MENU.id(0), Some(2000));
        assert_eq!(TAB_PAGE_MENU.index(2003), Some(3));
        assert_eq!(TAB_PAGE_MENU.id(TAB_PAGE_MENU.limit), None);
        assert_eq!(TAB_PAGE_MENU.index(2000 + TAB_PAGE_MENU.limit as u32), None);
        assert_eq!(TAB_PAGE_MENU.index(1999), None);
    }

    #[test]
    fn filter_presets_fit_a_lens_s_pattern_list() {
        for (_, name, patterns) in FILTER_PRESETS {
            assert!(!patterns.is_empty(), "{name}");
            assert!(
                patterns.len() <= plinth_core::source::MAX_PATTERNS,
                "{name}"
            );
            assert!(
                patterns
                    .iter()
                    .all(|pattern| pattern.starts_with("*.") && *pattern == pattern.to_lowercase()),
                "{name}"
            );
        }
    }
}
