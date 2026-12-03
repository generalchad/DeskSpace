use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use deskspace_config::{Config, ConfigStore, IconDownloads, IconSetSpec, default_set};
use deskspace_core::geometry::Point;
use deskspace_core::{
    Column, Command, Desktop, ItemId, SortKey, Space, SpaceId, UnavailableReason, ViewMode,
};
use deskspace_platform::{
    ClipboardAction, Event, EventHandler, FactBatch, IconCache, IconUser, Play, SelectionKey,
    TrayEvent, Ui, WatchKey, Way, ZoomAction, cursor_pos, desktop_display_since, profile_directory,
};

use crate::settings::{self, HotkeyAction};
use crate::storage::ItemStore;
use effect::Effect;

mod animation;
mod clipboard;
mod columns;
mod debug;
mod drag;
mod effect;
mod facts;
mod files;
mod fonts;
mod hit;
mod hotkeys;
mod info_tip;
mod lens;
mod menus;
mod persist;
mod pointer;
mod rename;
mod selection;
mod settings_session;
mod space_icons;
mod title_icon;
mod undo;
mod update;
mod view;
mod visibility;
mod wheel;
mod zoom;

use animation::AnimationTweak;
pub(crate) use debug::DebugTools;
use hotkeys::Hotkeys;
use pointer::PointerState;
use rename::EditState;
use selection::Selection;
use settings_session::SettingsUi;
use space_icons::{IconStep, SpaceIcons};
use undo::UndoStack;
use update::UpdateState;
pub(crate) use view::{LayerState, SystemLook, ViewCache};

/// How many global hotkeys can be registered at once, one per binding.
/// Width of the band along a space's edges that starts a resize.
const RESIZE_BORDER: i32 = 6;
/// `WHEEL_DELTA`: one notch of a standard mouse wheel.
/// https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-mousewheel
const WHEEL_DELTA: i32 = 120;
/// Icon-size percent changed by one Ctrl+wheel notch.
const ICON_SIZE_WHEEL_STEP: i32 = 10;
/// Wake ids passed to `Ui::waker` by the worker threads: the update check
/// result, the download result, then an icon set that finished loading.
const UPDATE_WAKE: usize = 0;
const UPDATE_DOWNLOADED_WAKE: usize = 1;
const ICONS_WAKE: usize = 2;
/// How long the icon consent question waits, so a new space's animation
/// starts and an OLE drop returns first.
const ICON_CONSENT_DELAY_MS: u32 = 300;
/// The app's timers, delivered back as `Event::Timer` with the variant's
/// value as the id. Never renumber one; a new timer takes the highest value
/// plus one and joins `ALL`, and `App::on_timer`'s exhaustive match asks for
/// its handler. Each delay constant lives in the module that starts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum Timer {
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
}

impl Timer {
    const ALL: [Self; 16] = [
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
    ];

    fn from_id(id: usize) -> Option<Self> {
        Self::ALL.into_iter().find(|timer| *timer as usize == id)
    }
}

/// The app's popup-menu ids, passed to the platform as the variant's value.
/// Never renumber one; a new entry takes the highest value plus one and joins
/// `ALL`. Every value stays below `0x8000`, where the shell's item-menu ids
/// start (`shell_items::SHELL_FIRST_ID`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
enum MenuId {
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
}

impl MenuId {
    const ALL: [Self; 74] = [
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
    ];

    fn from_id(id: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|menu| *menu as u32 == id)
    }
}

/// A way to make a new shortcut in a space (F-53, F-54).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NewShortcut {
    /// Pick apps from the Applications folder.
    Apps,
    /// Describe the target by hand.
    Custom,
    /// Shortcut to the items on the clipboard.
    Paste,
}

/// The "New shortcut" submenu: menu id, label, and what it makes. Shared by
/// the space menu and the settings window's Items page.
const NEW_SHORTCUT_ENTRIES: [(MenuId, &str, NewShortcut); 3] = [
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
const OPACITY_PRESETS: [(MenuId, &str, u8); 5] = [
    (MenuId::Opacity100, "Opacity 100%", 100),
    (MenuId::Opacity80, "Opacity 80%", 80),
    (MenuId::Opacity60, "Opacity 60%", 60),
    (MenuId::Opacity40, "Opacity 40%", 40),
    (MenuId::Opacity20, "Opacity 20%", 20),
];

/// The icon-size choices the "Icon size" submenu offers: menu id, label, and
/// the space's icon size in percent.
const ICON_SIZE_PRESETS: [(MenuId, &str, u8); 4] = [
    (MenuId::IconSizeSmall, "Small", 75),
    (MenuId::IconSizeMedium, "Medium", 100),
    (MenuId::IconSizeLarge, "Large", 150),
    (MenuId::IconSizeXLarge, "Extra large", 200),
];

/// The Sort by submenu's key choices: menu id and the key it picks, in
/// `SORT_KEYS` order. Drives both the submenu and how a choice is handled.
const SORT_MENU_IDS: [(MenuId, SortKey); 6] = [
    (MenuId::SortByName, SortKey::Name),
    (MenuId::SortByModified, SortKey::Modified),
    (MenuId::SortByKind, SortKey::Kind),
    (MenuId::SortBySize, SortKey::Size),
    (MenuId::SortByCreated, SortKey::Created),
    (MenuId::SortByStatus, SortKey::Status),
];

/// The Group by submenu's keys, in `SORT_KEYS`'s order.
const GROUP_MENU_IDS: [(MenuId, SortKey); 6] = [
    (MenuId::GroupByName, SortKey::Name),
    (MenuId::GroupByModified, SortKey::Modified),
    (MenuId::GroupByKind, SortKey::Kind),
    (MenuId::GroupBySize, SortKey::Size),
    (MenuId::GroupByCreated, SortKey::Created),
    (MenuId::GroupByStatus, SortKey::Status),
];

/// The Details header menu's entries, in the order it lists them.
const COLUMN_MENU_IDS: [(MenuId, Column); 6] = [
    (MenuId::ColumnName, Column::Name),
    (MenuId::ColumnStatus, Column::Status),
    (MenuId::ColumnModified, Column::Modified),
    (MenuId::ColumnKind, Column::Kind),
    (MenuId::ColumnSize, Column::Size),
    (MenuId::ColumnCreated, Column::Created),
];

/// The View submenu's choices: one per view, in `VIEW_MODES` order.
const VIEW_PRESETS: [(MenuId, ViewMode); 9] = [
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

/// The event id the platform gives the chrome-less desktop layer window
/// (`Ui::create_desktop_layer`). Real spaces get ids from `Desktop::next_space_id`
/// starting at 1, so 0 is free to mean the loose-desktop surface.
const DESKTOP_LAYER_ID: SpaceId = SpaceId(0);

/// Where item interaction happens: a space's window, or the desktop layer that
/// holds the loose desktop items (ROADMAP D7). Hit-testing, selection, hover,
/// drag, and drop go through this so one item path serves both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Surface {
    Space(SpaceId),
    Desktop,
}

impl Surface {
    /// The surface an event id belongs to: 0 is the desktop layer, anything
    /// else a real space.
    fn of(id: SpaceId) -> Self {
        if id == DESKTOP_LAYER_ID {
            Self::Desktop
        } else {
            Self::Space(id)
        }
    }
}

/// Which per-space color an inline color picker edits.
#[derive(Debug, Clone, Copy)]
enum SpaceColor {
    Tint,
    Text,
}

/// A key that scrolls the current space.
#[derive(Debug, Clone, Copy)]
enum ScrollKey {
    Home,
    End,
    PageUp,
    PageDown,
}

/// The space refreshes a settings preview still owes: a restyle re-applies a
/// window style and repaints, a re-flow re-positions items. All spaces' edits owe
/// them for every space, a space's own edits only for that space.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Preview {
    restyle_all: bool,
    relayout_all: bool,
    restyle: Vec<SpaceId>,
    relayout: Vec<SpaceId>,
}

impl Preview {
    fn restyle_all() -> Self {
        Self {
            restyle_all: true,
            ..Self::default()
        }
    }

    fn relayout_all() -> Self {
        Self {
            relayout_all: true,
            ..Self::default()
        }
    }

    fn look_all() -> Self {
        Self {
            restyle_all: true,
            relayout_all: true,
            ..Self::default()
        }
    }

    fn look(id: SpaceId) -> Self {
        Self {
            restyle: vec![id],
            relayout: vec![id],
            ..Self::default()
        }
    }

    fn restyle(id: SpaceId) -> Self {
        Self {
            restyle: vec![id],
            ..Self::default()
        }
    }

    fn relayout(id: SpaceId) -> Self {
        Self {
            relayout: vec![id],
            ..Self::default()
        }
    }

    fn is_pending(&self) -> bool {
        self.restyle_all
            || self.relayout_all
            || !self.restyle.is_empty()
            || !self.relayout.is_empty()
    }

    fn merge(&mut self, other: Preview) {
        self.restyle_all |= other.restyle_all;
        self.relayout_all |= other.relayout_all;
        for id in other.restyle {
            if !self.restyle.contains(&id) {
                self.restyle.push(id);
            }
        }
        for id in other.relayout {
            if !self.relayout.contains(&id) {
                self.relayout.push(id);
            }
        }
    }
}

/// Coalesces configuration writes: every change marks it dirty, and one save
/// pays for all of them once the user pauses.
#[derive(Debug, Default)]
struct Autosave {
    dirty: bool,
    /// A failed save was already reported, so the next failure stays quiet
    /// until a save succeeds again.
    reported_failure: bool,
}

impl Autosave {
    fn mark(&mut self) {
        self.dirty = true;
    }

    /// Reports whether a save is due, clearing the flag.
    fn take(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }
}

pub struct App {
    config: Config,
    /// The user's profile folder, read once at startup; empty if it could not
    /// be resolved.
    profile: PathBuf,
    pub(crate) store: ConfigStore,
    pub(crate) storage: ItemStore,
    icons: IconCache,
    /// Item facts the icon worker read again, waiting to be applied
    /// (`app/facts.rs`). Session-only.
    held_facts: Vec<FactBatch>,
    /// What Windows reports: dark mode, the accent, Explorer's display.
    system: SystemLook,
    /// The item selection: the current surface, its items, the Shift anchor,
    /// the keyboard focus, and the cut and check-box marks.
    selection: Selection,
    /// The transient pointer state: the in-progress drag, the hover, the
    /// rubber-band rectangle, and the drag image.
    pointer: PointerState,
    /// The in-progress inline rename, of a space title or an item label.
    edit: EditState,
    /// Pending configuration write, debounced by `Timer::Autosave`.
    autosave: Autosave,
    /// Per-space view state that is not persisted: scroll and icon factor.
    view_cache: ViewCache,
    /// Lens folders the watch worker could not read, with why (their spaces
    /// draw a placeholder and a reason-specific icon). Session-only.
    unavailable_lenses: HashMap<SpaceId, UnavailableReason>,
    /// The subfolder each browsed lens shows. Session-only.
    browsed: HashMap<SpaceId, lens::Browsed>,
    /// The folder each lens's last list came from, and whether it held
    /// anything before the lens's filters. Session-only.
    listed: HashMap<SpaceId, (PathBuf, bool)>,
    /// Lenses whose folder currently lies under a OneDrive root. Session-only.
    onedrive_lenses: HashSet<SpaceId>,
    /// Newly created lenses waiting for their first listing to reveal whether
    /// they live under OneDrive so `Column::Status` can be added once.
    pending_new_lenses: HashSet<SpaceId>,
    /// The message each space shows on its notice bar until `Timer::Notice`
    /// clears it. Session-only.
    notices: HashMap<SpaceId, String>,
    visible: bool,
    /// The registered global hotkeys, indexed by `hotkey_id`'s index.
    hotkeys: Hotkeys,
    settings_ui: SettingsUi,
    open_settings_on_start: bool,
    /// Whether `--new-space` started this process rather than handing the
    /// request to a running one. `Started` consumes it.
    pub(crate) new_space_on_start: bool,
    /// The desktop layer's flags and the shell entries it draws.
    pub(crate) layer: LayerState,
    /// Whether the per-user registry entries are DeskSpace's to write. False
    /// under `--config`, so a scratch run leaves the installed build's desktop
    /// menu entries and Run value alone.
    pub(crate) shell_entries: bool,
    /// Update checking and installation state (`app/update.rs`).
    update: UpdateState,
    /// The title icons' sets and glyphs (`app/space_icons.rs`).
    space_icons: SpaceIcons,
    /// The debug window's state, only with `--debug` (`app/debug/`).
    pub(crate) debug: Option<DebugTools>,
    /// Slow motion and ignoring Windows' animation switch, set only from the
    /// debug window; the default changes nothing.
    animation_tweak: AnimationTweak,
    /// Session-only undo and redo stacks (ROADMAP D11).
    undo: UndoStack,
    /// The type scale last handed to the platform (`app/fonts.rs`).
    fonts: fonts::Fonts,
}

impl App {
    pub fn new(config: Config, store: ConfigStore, hidden: bool, open_settings: bool) -> Self {
        let profile = profile_directory().unwrap_or_else(|error| {
            tracing::warn!(%error, "could not resolve the user's profile folder");
            PathBuf::new()
        });
        Self {
            config,
            profile,
            storage: ItemStore::new(store.storage_dir()),
            store,
            icons: IconCache::new(),
            held_facts: Vec::new(),
            system: SystemLook::read(),
            // Read for real in `Started`, once OLE is initialized.
            selection: Selection::default(),
            pointer: PointerState::default(),
            edit: EditState::default(),
            autosave: Autosave::default(),
            view_cache: ViewCache::default(),
            unavailable_lenses: HashMap::new(),
            browsed: HashMap::new(),
            listed: HashMap::new(),
            onedrive_lenses: HashSet::new(),
            pending_new_lenses: HashSet::new(),
            notices: HashMap::new(),
            visible: !hidden,
            hotkeys: Hotkeys::default(),
            settings_ui: SettingsUi::default(),
            open_settings_on_start: open_settings,
            new_space_on_start: false,
            layer: LayerState::default(),
            shell_entries: false,
            update: UpdateState::default(),
            space_icons: SpaceIcons::default(),
            debug: None,
            animation_tweak: AnimationTweak::default(),
            undo: UndoStack::default(),
            fonts: fonts::Fonts::default(),
        }
    }

    /// Handles Alt+Enter: shows the focused (last-selected) item's shell
    /// Properties dialog, or DeskSpace Settings when no item is selected.
    fn show_properties(&mut self, ui: &mut Ui) {
        if let Some(entry) = self
            .selection
            .items
            .last()
            .and_then(|item| self.config.desktop.item(*item))
        {
            ui.show_properties(&entry.path);
            return;
        }
        self.open_settings(ui);
    }

    /// Handles a watched selection key (see `SelectionKey`).
    fn on_selection_key(&mut self, ui: &mut Ui, key: SelectionKey) {
        match key {
            SelectionKey::Open => self.open_selected_item(ui),
            SelectionKey::Clear => {
                if !self.cancel_column_gesture(ui) {
                    self.clear_selection(ui);
                }
            }
            SelectionKey::PermanentDelete => self.delete_selected_items(ui, true),
            SelectionKey::Refresh => self.refresh_spaces(ui),
            SelectionKey::Menu => self.open_context_menu(ui),
            SelectionKey::Home => self.scroll_current_space(ui, ScrollKey::Home),
            SelectionKey::End => self.scroll_current_space(ui, ScrollKey::End),
            SelectionKey::PageUp => self.scroll_current_space(ui, ScrollKey::PageUp),
            SelectionKey::PageDown => self.scroll_current_space(ui, ScrollKey::PageDown),
            SelectionKey::ZoomIn => self.zoom_key(ui, ZoomAction::In),
            SelectionKey::ZoomOut => self.zoom_key(ui, ZoomAction::Out),
            SelectionKey::ZoomReset => self.zoom_key(ui, ZoomAction::Reset),
            SelectionKey::Undo => self.undo(ui),
            SelectionKey::Redo => self.redo(ui),
            SelectionKey::View(digit) => self.set_view_by_digit(ui, digit),
            // The current space is looked up now: it may have changed since
            // the hook took the key.
            SelectionKey::Back => {
                if let Some(Surface::Space(id)) = self.selection.surface {
                    self.browse_up(ui, id);
                }
            }
        }
    }

    /// Opens the focused (last-selected) item, as Enter does in Explorer.
    fn open_selected_item(&mut self, ui: &mut Ui) {
        if let Some(item) = self.selection.items.last().copied() {
            self.open_item(ui, item);
        }
    }

    /// Opens `item` as Explorer would: a folder in a lens shows in place
    /// (D18), and anything else opens with its default verb.
    fn open_item(&mut self, ui: &mut Ui, item: ItemId) {
        if self.browse_into_item(ui, item) {
            return;
        }
        if let Some(path) = self.config.desktop.item(item).map(|item| item.path.clone()) {
            ui.open_path(&path);
        }
    }

    fn toggle_fold(&mut self, ui: &mut Ui, id: SpaceId) {
        let effects = self.toggle_space_fold(id);
        self.run(ui, effects);
    }

    fn toggle_space_fold(&mut self, id: SpaceId) -> Vec<Effect> {
        let label = match self.config.desktop.space(id) {
            Some(space) if space.folded() => "Unfold space",
            _ => "Fold space",
        };
        let near = self.space_center(id);
        // A folded space hides its items, so it cannot keep one selected.
        if self.selection.surface == Some(Surface::Space(id)) {
            self.selection.clear();
        }
        self.record_effects(
            label,
            Command::ToggleFold { id },
            near,
            vec![Effect::FoldSpace(id)],
        )
    }

    // ---- timers --------------------------------------------------------

    fn set_timer(ui: &mut Ui, timer: Timer, millis: u32) {
        ui.set_timer(timer as usize, millis);
    }

    fn clear_timer(ui: &mut Ui, timer: Timer) {
        ui.clear_timer(timer as usize);
    }

    /// Decides what to do about one icon set and does it: read the cache, ask
    /// the user once, download it, or leave it. The one place a download is
    /// decided (D16).
    pub(super) fn need_icon_set(&mut self, ui: &mut Ui, spec: &'static IconSetSpec) {
        match self.icon_step(spec) {
            IconStep::Nothing | IconStep::Unavailable => {}
            IconStep::Load => self.space_icons.load(&self.store, ui, spec),
            IconStep::Fetch => self.space_icons.fetch(&self.store, ui, spec),
            IconStep::Ask => {
                self.space_icons.set_pending(spec);
                Self::set_timer(ui, Timer::IconConsent, ICON_CONSENT_DELAY_MS);
            }
        }
    }

    /// The next step for one icon set, from its state and the user's answer.
    pub(in crate::app) fn icon_step(&self, spec: &'static IconSetSpec) -> IconStep {
        space_icons::next_step(
            self.space_icons.state(spec.prefix),
            self.config.window.icon_downloads,
            self.space_icons.asked(),
            deskspace_update::is_configured(),
        )
    }

    /// Asks whether DeskSpace may download the icon set once, and remembers
    /// the answer. Esc counts as "No thanks".
    fn ask_icon_consent(&mut self, ui: &mut Ui) {
        let Some(spec) = self.space_icons.take_pending() else {
            return;
        };
        let text = format!(
            "Space icons come from {} by {}, {}. DeskSpace downloads that set once, from \
             DeskSpace's releases on GitHub, and asks nothing else of you: nothing about you \
             or your files is sent.\n\nYou can change this later in Settings > General.",
            spec.label, spec.author, spec.license
        );
        let allowed = ui.choose(
            "Show icons on spaces?",
            &text,
            &["Download icons", "No thanks"],
            0,
        ) == Some(0);
        self.config.window.icon_downloads = if allowed {
            IconDownloads::Allowed
        } else {
            IconDownloads::Declined
        };
        self.schedule_save(ui);
        if allowed {
            for spec in SpaceIcons::sets_in_use(self.config.desktop.spaces()) {
                self.need_icon_set(ui, spec);
            }
            // "Suggest icons" needs the default set even when no space asks
            // for it yet.
            if self.space_icons.pending_suggest() {
                self.need_icon_set(ui, default_set());
            }
        } else {
            self.space_icons.set_pending_suggest(false);
        }
    }

    /// Runs the work of a timer that fired.
    fn on_timer(&mut self, ui: &mut Ui, timer: Timer) {
        match timer {
            Timer::Autosave => self.flush_save(ui),
            Timer::Caret => self.blink_caret(ui),
            Timer::InfoTip => self.show_info_tip(ui),
            Timer::Update => self.on_update_timer(ui),
            Timer::Highlight => self.clear_highlight(ui),
            Timer::Preview => self.flush_preview(ui),
            // The type-to-select prefix expired; the next key starts fresh.
            Timer::Type => self.selection.clear_typed(),
            Timer::Health => self.health_tick(ui),
            Timer::UpdateIdle => self.on_update_idle_timer(ui),
            Timer::ZoomBar => self.on_zoom_bar_timer(ui),
            Timer::DebugLog => self.feed_debug_log(ui),
            Timer::DebugRefresh => self.refresh_debug(ui),
            Timer::ExplorerRename => self.poll_explorer_rename(ui),
            Timer::IconConsent => self.ask_icon_consent(ui),
            Timer::Notice => self.clear_notices(ui),
            Timer::LensWindow => self.sync_watches(ui),
        }
    }

    // ---- hotkey --------------------------------------------------------

    /// Runs the action of the binding whose hotkey `id` was pressed.
    fn on_hotkey(&mut self, ui: &mut Ui, id: i32) {
        let Some(binding) = Hotkeys::slot_for(id).map(|slot| &settings::HOTKEY_BINDINGS[slot])
        else {
            return;
        };
        match binding.action {
            HotkeyAction::ToggleSpaces => self.set_visible(ui, !self.visible),
            HotkeyAction::NewSpace => {
                self.create_space(ui, cursor_pos());
            }
            HotkeyAction::OpenSettings => self.open_settings(ui),
        }
    }

    /// The startup work behind `Event::Started`: settle the UI mode, restore
    /// the desktop state, and create the spaces' windows.
    fn on_started(&mut self, ui: &mut Ui) {
        // DeskSpace's own menus and settings window follow the
        // `ui_mode` setting; the spaces follow their own Color mode.
        ui.set_ui_dark(self.ui_dark());
        ui.set_recent_colors(self.config.recent_colors.clone());
        self.sync_typography(ui);
        self.hotkeys.register_all(ui, &self.config.window);
        // The spaces appear as their windows are created, below; this
        // only settles whether they start hidden.
        ui.set_spaces_visible(self.visible, Play::instant(Way::In));
        self.sync_desktop_verbs();
        // Keep the stored Run path current after an install moves.
        if self.config.window.start_with_windows {
            self.sync_start_with_windows(true);
        }
        // OLE is up by now, so the desktop view can be queried.
        let display = desktop_display_since(self.system.shell().check_boxes);
        self.system.set_shell(display);
        self.refresh_desktop_entries();
        tracing::debug!(
            elapsed_ms = deskspace_platform::startup_millis(),
            items = self.layer.entry_count(),
            "startup: desktop items listed"
        );
        self.apply_takeover(ui);
        // Building the debug window blocks this thread for a few
        // hundred milliseconds, so it opens before the spaces start
        // their startup plays; opened after, they had ended unseen.
        // Its tables fill in on the next `Timer::DebugRefresh`.
        if self.debug.is_some() {
            self.open_debug(ui);
        }
        self.sync_windows_at_startup(ui);
        // Positions are derived from the grid; recompute them so a
        // stored layout from another icon size or DPI is refreshed.
        self.relayout_all(ui);
        tracing::info!(
            spaces = self.config.desktop.spaces().len(),
            dark = self.system.dark(),
            "spaces created"
        );
        // The spaces' scenes have asked for their icons by now. Once those
        // are loaded the worker reads the items' files, which refreshes
        // their facts and drops the items whose files went while DeskSpace
        // was closed; reading them here would stall on a slow drive.
        self.request_item_facts();
        if std::mem::take(&mut self.new_space_on_start) {
            self.create_space(ui, cursor_pos());
        }
        if std::mem::take(&mut self.open_settings_on_start) {
            self.open_settings(ui);
        }
        self.sync_update_schedule(ui);
        // Read the title icons' sets off this thread; a missing set
        // asks or downloads, and the wake repaints the spaces.
        for spec in SpaceIcons::sets_in_use(self.config.desktop.spaces()) {
            self.need_icon_set(ui, spec);
        }
        // Warm the installed-apps list, so "New shortcut ▸ From
        // installed apps…" opens at once.
        ui.prefetch_apps();
    }
}

impl EventHandler for App {
    fn on_event(&mut self, event: Event, ui: &mut Ui) {
        self.trace_event(&event);
        match event {
            Event::Started => self.on_started(ui),
            Event::Space { id, event } => self.on_space_event(ui, SpaceId(id), event),
            Event::EditKey(key) => self.apply_edit_key(ui, key),
            Event::DeleteSelection => self.delete_selected_items(ui, false),
            Event::Clipboard(ClipboardAction::Copy) => self.copy_selection(ui, false),
            Event::Clipboard(ClipboardAction::Cut) => self.copy_selection(ui, true),
            Event::Clipboard(ClipboardAction::Paste) => self.paste_clipboard(ui),
            Event::ClipboardChanged => self.sync_cut_with_clipboard(ui),
            Event::RenameSelection => self.begin_f2_rename(ui),
            Event::ShowProperties => self.show_properties(ui),
            Event::SelectionKey(key) => self.on_selection_key(ui, key),
            Event::SelectAll => self.select_all_in_space(ui),
            Event::Typed(ch) => self.on_typed(ui, ch),
            Event::Navigate(key) => self.on_navigate(ui, key),
            Event::PointerDownOutside { on_desktop } => {
                self.dismiss_info_tip(ui);
                if self.edit.is_active() {
                    self.finish_rename(ui, true);
                } else if on_desktop {
                    self.clear_selection(ui);
                }
            }
            Event::ShowSpaces => self.set_visible(ui, true),
            Event::NewSpace => {
                self.create_space(ui, cursor_pos());
            }
            Event::OpenSettings => self.open_settings(ui),
            // A watched folder changed: re-read the shell's loose items
            // and reconcile the layer. A no-op when the layer is not drawn.
            Event::FolderChanged {
                key: WatchKey::Desktop,
                folder,
                ..
            } => self.on_desktop_listing(ui, &folder),
            Event::FolderChanged {
                key: WatchKey::Space(id),
                folder,
                listing,
            } => self.on_lens_listing(ui, id, &folder, listing),
            Event::Hotkey { id } => self.on_hotkey(ui, id),
            Event::Tray(TrayEvent::Activated) => self.open_settings(ui),
            Event::Tray(TrayEvent::MenuRequested { x, y }) => {
                self.show_tray_menu(ui, Point::new(x, y));
            }
            Event::Settings(event) => self.on_settings_event(ui, event),
            Event::Debug(event) => self.on_debug(ui, event),
            Event::Timer { id } => {
                if let Some(timer) = Timer::from_id(id) {
                    self.on_timer(ui, timer);
                }
            }
            // Worker threads hand their result back through the waker.
            Event::Wake { id } if id == UPDATE_WAKE => self.on_update_checked(ui),
            Event::Wake { id } if id == UPDATE_DOWNLOADED_WAKE => self.on_update_downloaded(ui),
            Event::Wake { id } if id == ICONS_WAKE => {
                let (changed, missing) = self.space_icons.take_results();
                for spec in missing {
                    self.need_icon_set(ui, spec);
                }
                if changed {
                    self.repaint_spaces(ui);
                    // The settings window shows the icons too.
                    self.refresh_settings(ui);
                }
                // "Suggest icons" waits for the default set too.
                self.resume_pending_suggestion(ui);
                // A picker that waited for a set to load opens now, unless
                // the rename or settings page it belonged to has gone.
                if let Some(space) = self.space_icons.pending_picker() {
                    self.space_icons.set_pending_picker(None);
                    if self.is_renaming_title(space) || self.settings_shows(space) {
                        self.pick_space_icon(ui, space);
                    }
                }
            }
            Event::Wake { .. } => {}
            Event::IconsLoaded => {
                for user in self.icons.take_loaded() {
                    match user {
                        IconUser::Space(id) => self.refresh_space(ui, SpaceId(id)),
                        IconUser::DesktopLayer => self.refresh_desktop_layer(ui),
                        IconUser::SettingsPreview(id) => {
                            self.refresh_preview(ui, SpaceId(id));
                        }
                    }
                }
            }
            Event::ItemFactsRead => self.collect_item_facts(),
            Event::Zoom(action) => self.zoom(ui, action),
            Event::RecentColors(colors) => {
                self.config.recent_colors = colors;
                self.schedule_save(ui);
            }
            Event::SystemThemeChanged => self.on_system_theme_changed(ui),
            Event::SystemColorChanged => {
                if self.system.refresh() {
                    ui.set_ui_dark(self.ui_dark());
                    self.restyle_all(ui);
                    self.refresh_settings(ui);
                }
            }
            Event::SystemAnimationsChanged => {
                self.system.refresh_animations();
                self.refresh_settings(ui);
            }
            Event::CloseRequested => self.on_close_requested(ui),
        }
        // Item facts the worker read are applied here, after whichever event
        // brought them or closed the undo entry they waited for.
        let effects = self.apply_item_facts();
        self.run(ui, effects);
        // The keyboard hook is on only while it is needed: editing captures
        // keys, a selection or current space watches the item keys, and a
        // current lens shown below its own folder watches the keys that go
        // back.
        ui.capture_text_input(self.edit.is_active());
        let browsed = matches!(
            self.selection.surface,
            Some(Surface::Space(id)) if self.is_browsed(id)
        );
        ui.watch_selection_keys(
            !self.edit.is_active() && !self.selection.items.is_empty(),
            !self.edit.is_active() && self.selection.surface.is_some(),
            !self.edit.is_active() && browsed,
        );
        self.sync_outside_watch(ui);
    }
}

/// Deleting an empty space loses nothing, so it happens without asking. A lens
/// always asks, because it points at a folder the user may not expect to
/// stay.
fn delete_needs_confirmation(space: &Space) -> bool {
    space.is_lens() || !space.items().is_empty()
}

/// What deleting `space`, with `stored` of its items in the space storage,
/// does to the files. With stored files, the prompt's buttons choose where
/// they go (`STORED_FILES_CHOICES` in `app/files/delete.rs`), so this names both.
fn delete_consequence(space: &Space, stored: usize) -> String {
    if let Some(view) = space.folder_view() {
        return format!(
            "It shows the folder \u{201C}{}\u{201D}. The folder and its files stay where they are.",
            view.path.display()
        );
    }
    let count = space.items().len();
    let plural = |n: usize| if n == 1 { "item" } else { "items" };
    match (count, stored) {
        (0, _) => "It is empty.".to_string(),
        (_, 0) => format!(
            "Its {count} {} will be removed from DeskSpace. The files themselves are not deleted.",
            plural(count)
        ),
        _ => {
            let in_place = if count > stored {
                " Items shown in place keep their files where they are."
            } else {
                ""
            };
            format!(
                "Its {count} {} will be removed from DeskSpace. The {stored} {} stored in the \
                 space can move back to the desktop, or be deleted to the Recycle Bin.{in_place}",
                plural(count),
                if stored == 1 { "file" } else { "files" }
            )
        }
    }
}

pub(crate) fn tray_tooltip(desktop: &Desktop) -> String {
    let spaces = desktop.spaces().len();
    let items = desktop.space_item_count();
    let space_word = if spaces == 1 { "space" } else { "spaces" };
    let item_word = if items == 1 { "item" } else { "items" };
    format!("DeskSpace \u{2014} {spaces} {space_word}, {items} {item_word}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use deskspace_core::ItemFacts;
    use deskspace_core::{ItemId, Rect};
    use std::path::PathBuf;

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
    fn item_cells_place_each_dragged_item_in_desktop_coordinates() {
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        let mut app = App::new(Config::new(), store, false, false);
        let desktop = &mut app.config.desktop;
        let id = fixtures::create_space(desktop, "S", Rect::new(100, 100, 240, 200));
        let first = fixtures::add_item(desktop, id, "C:/missing/1.txt");
        let second = fixtures::add_item(desktop, id, "C:/missing/2.txt");
        let space = app.config.desktop.space(id).unwrap();
        let content = space.content_rect();
        let at = |item| {
            let position = space.item(item).unwrap().position;
            Point::new(content.x + position.x, content.y + position.y)
        };

        // Drag order is kept, and an id not in the space is skipped.
        let cells = app.item_cells(Surface::Space(id), &[second, ItemId(9), first]);
        assert_eq!(
            cells,
            [
                (PathBuf::from("C:/missing/2.txt"), at(second)),
                (PathBuf::from("C:/missing/1.txt"), at(first)),
            ]
        );
    }

    #[test]
    fn autosave_coalesces_changes_into_one_write() {
        let mut save = Autosave::default();
        assert!(!save.take());
        save.mark();
        save.mark();
        assert!(save.take());
        assert!(!save.take());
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
    }

    #[test]
    fn the_layer_id_is_the_desktop_surface() {
        assert_eq!(Surface::of(SpaceId(0)), Surface::Desktop);
        assert_eq!(Surface::of(SpaceId(7)), Surface::Space(SpaceId(7)));
    }

    #[test]
    fn takeover_activates_the_layer_and_icon_hiding() {
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        let mut app = App::new(Config::new(), store, false, false);
        assert!(!app.layer_active());
        assert!(!app.desktop_takeover());

        // The additive dev flag draws the layer but does not hide icons.
        app.layer = LayerState::new(true, false);
        assert!(app.layer_active());
        assert!(!app.desktop_takeover());

        // The full takeover flag hides icons and implies the layer.
        app.layer = LayerState::new(false, true);
        assert!(app.layer_active());
        assert!(app.desktop_takeover());

        // The saved setting alone does the same.
        app.layer = LayerState::default();
        app.config.window.take_over_desktop = true;
        assert!(app.layer_active());
        assert!(app.desktop_takeover());
    }

    #[test]
    fn a_loose_item_is_hit_on_the_desktop_surface() {
        use deskspace_core::Item;
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        let mut app = App::new(Config::new(), store, false, false);
        let mut item = Item::new(ItemId(9), "C:/missing/loose.txt", ItemFacts::default());
        item.position = Point::new(40, 60);
        fixtures::apply(
            &mut app.config.desktop,
            Command::SyncDesktop { items: vec![item] },
        );
        let loose = app.config.desktop.layer().items()[0].id;

        assert_eq!(
            app.surface_item_at(Surface::Desktop, Point::new(50, 70)),
            Some(loose)
        );
        assert_eq!(
            app.surface_item_at(Surface::Desktop, Point::new(500, 500)),
            None
        );
        let cell = app.surface_layout(Surface::Desktop).cell();
        let entry = app.config.desktop.layer().item(loose).unwrap();
        assert_eq!(
            app.surface_cell(Surface::Desktop, entry),
            Rect::new(40, 60, cell.width, cell.height)
        );
    }

    #[test]
    fn only_spaces_with_items_ask_before_deleting() {
        let mut space = Space::new(SpaceId(1), "S", Rect::new(0, 0, 200, 200));
        assert!(!delete_needs_confirmation(&space));
        space.push_item(deskspace_core::Item::new(
            ItemId(1),
            "C:/a.txt",
            ItemFacts::default(),
        ));
        assert!(delete_needs_confirmation(&space));
    }

    #[test]
    fn a_lens_asks_even_when_empty_and_says_its_folder_stays() {
        let mut desktop = Desktop::new();
        let id = fixtures::create_lens(
            &mut desktop,
            "Lens",
            Rect::new(0, 0, 200, 200),
            "C:/Users/me/Downloads",
        );
        let lens = desktop.space(id).unwrap();
        assert!(delete_needs_confirmation(lens));
        let message = delete_consequence(lens, 0);
        assert!(message.contains("C:/Users/me/Downloads"));
        assert!(message.contains("stay where they are"));
    }

    #[test]
    fn delete_message_names_both_choices_for_stored_files() {
        let space_with = |count: u64| {
            let mut space = Space::new(SpaceId(1), "S", Rect::new(0, 0, 200, 200));
            for n in 0..count {
                space.push_item(deskspace_core::Item::new(
                    ItemId(n),
                    format!("C:/{n}.txt"),
                    ItemFacts::default(),
                ));
            }
            space
        };
        assert_eq!(delete_consequence(&space_with(0), 0), "It is empty.");
        assert!(delete_consequence(&space_with(1), 0).contains("1 item will be removed"));
        let mixed = delete_consequence(&space_with(3), 2);
        assert!(mixed.contains("3 items"));
        assert!(mixed.contains("2 files stored in the space can move back to the desktop"));
        assert!(mixed.contains("Recycle Bin"));
        assert!(mixed.contains("shown in place keep their files"));
        let all_stored = delete_consequence(&space_with(1), 1);
        assert!(all_stored.contains("1 file stored"));
        assert!(!all_stored.contains("shown in place"));
    }

    #[test]
    fn tooltip_pluralizes() {
        let mut desktop = Desktop::new();
        assert_eq!(
            tray_tooltip(&desktop),
            "DeskSpace \u{2014} 0 spaces, 0 items"
        );
        fixtures::create_space(&mut desktop, "A", Rect::new(0, 0, 10, 10));
        assert_eq!(
            tray_tooltip(&desktop),
            "DeskSpace \u{2014} 1 space, 0 items"
        );
    }
}
