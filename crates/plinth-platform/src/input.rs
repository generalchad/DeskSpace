use std::path::{Path, PathBuf};

use plinth_core::{LensList, SpaceId, UnavailableReason};

use crate::ui::{FieldValue, LogLevel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

/// A direction for keyboard item navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavDir {
    Left,
    Right,
    Up,
    Down,
}

/// A keyboard navigation key pressed while a space is current (see
/// `Ui::watch_selection_keys`). `extend` is Shift (extend the selection from
/// the anchor); `focus` is Ctrl without Shift (move the focus only, leaving
/// the selection).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavKey {
    pub dir: NavDir,
    pub extend: bool,
    pub focus: bool,
}

/// A shell item dropped to become a shortcut: a Start-menu or taskbar app
/// (which often has no filesystem path at all), or any item dragged with Alt
/// held. A space creates a shortcut to it, as Explorer does when one is
/// dropped on a folder (ROADMAP F-50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellItem {
    /// Explorer's display name, used for the shortcut's file name.
    pub name: String,
    /// The item's filesystem path, or `None` for a virtual item such as an
    /// app in the Applications folder. A dropped `.lnk` or `.url` is copied
    /// rather than linked to, as Explorer does.
    pub path: Option<std::path::PathBuf>,
    /// The item's absolute shell ID list, as the raw bytes of an
    /// `ITEMIDLIST` (the `ILGetSize` bytes of the `ILCombine`'d IDs). Rebuilt
    /// into a PIDL by `create_shortcut`.
    pub id_list: Vec<u8>,
}

/// What a drop does with the dragged files. A left drop picks this from the
/// modifier keys; a right drop lets the user choose it from a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropAction {
    /// The default. A lens's folder receives the files; a normal space,
    /// which holds shortcuts (ROADMAP D3), moves shortcut files into its
    /// store and makes a shortcut to anything else, which stays where it is.
    Move,
    /// Leave every original where it is: a normal space makes a shortcut to
    /// each. What Shift does on a left drop.
    KeepInPlace,
    /// Put a copy in a lens's folder and leave the original, copied through
    /// the shell's file operation. A copy pasted on a normal space makes a
    /// shortcut to every file, even one an item in a space already lists.
    Copy,
}

/// Which folder a watch belongs to. The worker reports the folder's slot;
/// the runtime maps it back to this key before the app sees the event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WatchKey {
    /// The user's Desktop folder, watched for the desktop layer.
    Desktop,
    /// A lens's bound folder.
    Space(SpaceId),
}

/// What a watched folder held when its last change settled. The worker lists
/// the folder and builds a lens's item list itself, so the app never does IO or
/// sorts for a watch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderListing {
    /// The folder's contents, as a lens's finished list. A watch that builds
    /// no list (the Desktop's) posts an empty one.
    Listed(LensList),
    /// The folder is missing or cannot be read; the worker keeps retrying.
    Unavailable(UnavailableReason),
    /// The folder was renamed or moved to `to` on the same volume, outside
    /// the Recycle Bin and the store. The worker keeps watching the old path
    /// until the app points the watch at `to`.
    Moved { to: PathBuf },
    /// The folder resolves to Plinth's storage folder or inside it, for
    /// example through a junction, so it is not watched. The worker retries
    /// it like a missing folder.
    Refused,
}

/// Input on a space window. Coordinates are desktop coordinates (the
/// coordinate system of `Space::rect`), not client coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceEvent {
    MouseMove {
        x: i32,
        y: i32,
    },
    MouseDown {
        x: i32,
        y: i32,
        button: MouseButton,
        /// Ctrl was held: add to or remove from the selection, as Explorer.
        ctrl: bool,
        /// Shift was held: extend the selection from the anchor.
        shift: bool,
    },
    MouseUp {
        x: i32,
        y: i32,
        button: MouseButton,
    },
    DoubleClick {
        x: i32,
        y: i32,
    },
    MouseLeave,
    /// An accepted OLE drag entered the space window.
    DragEntered,
    /// An accepted OLE drag left the space window or completed a drop.
    DragLeft,
    /// Mouse wheel over the space. `delta` is in `WHEEL_DELTA` (120) units
    /// per notch; positive means the wheel was rotated away from the user, and
    /// for a tilt wheel positive is to the right. `ctrl` is true while Ctrl is
    /// held (Ctrl+wheel changes the icon size), `shift` while Shift is held
    /// (Shift+wheel scrolls Details sideways), and `tilt` for the horizontal
    /// wheel.
    Wheel {
        x: i32,
        y: i32,
        delta: i32,
        ctrl: bool,
        shift: bool,
        tilt: bool,
    },
    /// Files or folders dragged from Explorer or the desktop were dropped on
    /// the space.
    FilesDropped {
        x: i32,
        y: i32,
        paths: Vec<std::path::PathBuf>,
        /// What to do with the files (`DropAction` says what each does on a
        /// normal space and in a lens's folder).
        action: DropAction,
    },
    /// Virtual shell items (a Start-menu tile, a taskbar app) were dropped on
    /// the space. There is no file to move; the app writes a shortcut for each.
    ShellItemsDropped {
        x: i32,
        y: i32,
        items: Vec<ShellItem>,
    },
    /// Another window took the mouse capture mid-gesture (for example on
    /// Alt+Tab), so no matching `MouseUp` will arrive. Cancel any drag.
    CaptureLost,
    /// The space was moved to a monitor with a different DPI, so its grid and
    /// icon sizes must be reflowed. `dpi` is the new value (96 is 100 %).
    DpiChanged {
        dpi: u32,
    },
    /// The mouse's back button (`XBUTTON1`) was released over the space.
    BackButton,
}

/// A clipboard shortcut pressed while an item is selected or a space is
/// current (see `Ui::watch_selection_keys`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardAction {
    Copy,
    Cut,
    Paste,
}

/// A key that acts on the selection or the current space, watched by the
/// low-level keyboard hook (see `Ui::watch_selection_keys`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionKey {
    /// Enter: open the focused item.
    Open,
    /// Escape: clear the selection.
    Clear,
    /// Shift+Delete: delete the focused items without the Recycle Bin.
    PermanentDelete,
    /// F5: re-read Explorer's display options and repaint the spaces.
    Refresh,
    /// Menu key or Shift+F10: open the focused item's context menu, or the
    /// space's when no item is selected.
    Menu,
    /// Home: scroll the current space to the top.
    Home,
    /// End: scroll the current space to the bottom.
    End,
    /// PageUp: scroll the current space up by one page.
    PageUp,
    /// PageDown: scroll the current space down by one page.
    PageDown,
    /// Ctrl+Plus (either Plus key): larger icons, as Ctrl+wheel up.
    ZoomIn,
    /// Ctrl+Minus (either Minus key): smaller icons, as Ctrl+wheel down.
    ZoomOut,
    /// Ctrl+0 (either 0 key): icons back to 100 %.
    ZoomReset,
    /// Ctrl+Z: undo the last action.
    Undo,
    /// Ctrl+Y: redo the last undone action.
    Redo,
    /// Ctrl+Shift+1 through 8: switch the current space to Explorer's view
    /// with that digit (`VIEW_MODES` in the settings tables). A digit with no
    /// view yet does nothing.
    View(u8),
    /// Backspace, Alt+Left, or Alt+Up: show the parent of the subfolder a
    /// lens is browsed into (D18). Sent only while there is one.
    Back,
    /// Ctrl+F: open or focus the current space's inline filter bar (D33).
    Find,
}

/// A button on the zoom pop-up (ROADMAP F-57), which changes the icon size
/// as Ctrl+wheel does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomAction {
    /// Smaller icons, one Ctrl+wheel notch.
    Out,
    /// Larger icons, one Ctrl+wheel notch.
    In,
    /// Back to 100 %.
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    /// Left click or keyboard selection of the tray icon.
    Activated,
    /// Right click; the coordinates are where the menu should appear.
    MenuRequested { x: i32, y: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsEvent {
    Changed {
        field: u32,
        value: FieldValue,
    },
    Button {
        field: u32,
    },
    /// The navigation rail moved to `entry`, an index into the flattened
    /// `SettingsNav` entries (`SettingsNav::page_of` gives its page).
    NavChanged {
        entry: usize,
    },
    /// The scopes pane moved to `scope`, an index into `SettingsNav::scopes`.
    ScopeChanged {
        scope: usize,
        /// A search result also selects a page and reveals a field.
        target: Option<(usize, u32)>,
    },
    /// The banner's button (`SettingsBanner::button`) was pressed.
    BannerButton,
    /// The header button (`SettingsHeader::button`) was pressed.
    HeaderButton,
    /// The title's in-place edit ended with `title` (Enter, or the focus
    /// leaving it); Esc ends it without this.
    HeaderRenamed {
        title: String,
    },
    /// The header's icon slot was double-clicked.
    HeaderIconPressed,
    /// The X on item `index` of the space preview `field` was clicked.
    PreviewRemove {
        field: u32,
        index: usize,
    },
    /// The + tile of the space preview `field` was clicked. `x`, `y` is the
    /// screen point at the tile's bottom-left corner, where a menu can open.
    PreviewAdd {
        field: u32,
        x: i32,
        y: i32,
    },
    Ok,
    /// Cancel button, Escape, or the window's close button.
    Cancel,
    Apply,
}

/// Input from the debug window (ROADMAP D14). Each `id` is a
/// `DebugControl::id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DebugEvent {
    /// A `Button` was pressed.
    Pressed { id: u32 },
    /// A `Toggle` was turned on or off.
    Toggled { id: u32, on: bool },
    /// A `Choice` moved to option `index`.
    Chose { id: u32, index: usize },
    /// The console's Level box moved to `level`.
    ConsoleLevel { level: LogLevel },
    /// The window was closed; Plinth keeps running.
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The runtime is ready; create space windows now.
    Started,
    Space {
        id: u64,
        event: SpaceEvent,
    },
    Hotkey {
        id: i32,
    },
    Tray(TrayEvent),
    Settings(SettingsEvent),
    /// Input from the debug window (`Ui::open_debug`).
    Debug(DebugEvent),
    /// A key decoded while the app is capturing text for an inline rename (see
    /// `Ui::capture_text_input`).
    EditKey(crate::edit::EditKey),
    /// Delete was pressed while an item was selected (see
    /// `Ui::watch_selection_keys`).
    DeleteSelection,
    /// Ctrl+C, Ctrl+X, or Ctrl+V was pressed while an item was selected or a
    /// space was current.
    Clipboard(ClipboardAction),
    /// The clipboard changed, so any cut ghosting may no longer apply.
    ClipboardChanged,
    /// F2 was pressed while an item is selected or a space is current: rename
    /// the focused item, or the space's title when no item is selected.
    RenameSelection,
    /// A `SelectionKey` was pressed (Enter to open the focused item, and so on).
    SelectionKey(SelectionKey),
    /// Alt+Enter was pressed while an item is selected or a space is current:
    /// show the focused item's Properties, or Plinth Settings when no item
    /// is selected.
    ShowProperties,
    /// Ctrl+A was pressed while a space is current: select all its items.
    SelectAll,
    /// A printable character was typed while a space is current (type-to-select,
    /// see `Ui::watch_selection_keys`). The key is consumed by the hook.
    Typed(char),
    /// An arrow key was pressed while a space is current: move the selection,
    /// extend it (Shift), or move the focus only (Ctrl).
    Navigate(NavKey),
    /// A timer armed with `Ui::set_timer` elapsed. `id` is the caller's own
    /// timer id, so the app can tell timers apart.
    Timer {
        id: usize,
    },
    /// A worker thread asked the UI thread to wake up, tagging the reason with
    /// its own `id` (see `Ui::waker`). Used to hand an async result back.
    Wake {
        id: usize,
    },
    /// The icon worker has loaded icons. `IconCache::take_loaded` collects
    /// them and names the windows to draw again.
    IconsLoaded,
    /// The icon worker has read a space's items again, as asked with
    /// `IconCache::read_item_facts`. `IconCache::take_item_facts` collects
    /// what it found.
    ItemFactsRead,
    /// A mouse button went down outside every space (on the desktop, another
    /// app, or the taskbar). Only reported while `Ui::watch_outside_clicks`
    /// is on.
    PointerDownOutside {
        /// Whether the press landed on the desktop background, which clears the
        /// item selection. A press on another app keeps it, as Explorer does.
        on_desktop: bool,
    },
    /// A script or another launch sent a verb (`signal_verb`). An older
    /// launch's `SHOW_SPACES`, `NEW_SPACE`, and `OPEN_SETTINGS` messages
    /// arrive as one too.
    Verb(Verb),
    /// A folder watched with `Ui::watch_folder` changed. The app re-reads the
    /// folder and reconciles what it draws. M2 watches the Desktop folder for
    /// the desktop layer; M4 reuses it for a lens's bound folder.
    FolderChanged {
        key: WatchKey,
        /// The folder the worker listed. A listing can wait in the queue
        /// while the key's watch moves to another folder (Change folder…),
        /// so the app checks it against the folder it shows now.
        folder: std::path::PathBuf,
        listing: FolderListing,
    },
    /// The user switched Windows between light and dark mode.
    SystemThemeChanged,
    /// DWM's color changed, which can mean a new accent color. It can come
    /// in bursts and without any visible change.
    SystemColorChanged,
    /// Windows' "Animation effects" switch changed (`system_animations`).
    SystemAnimationsChanged,
    /// Desktop wallpaper or display configuration changed; Mica spaces repaint.
    WallpaperChanged,
    /// Windows reported a system clock change (`WM_TIMECHANGE`).
    TimeChanged,
    /// Plinth stopped keeping spaces above the desktop for `paused_for`,
    /// because something kept re-ordering windows and each re-stack made the
    /// spaces flicker. `foreground_app` names the app in front when it
    /// tripped, if it could be read.
    RestackPaused {
        foreground_app: Option<String>,
        paused_for: std::time::Duration,
    },
    /// A zoom pop-up button was clicked (see `Ui::show_zoom_bar`).
    Zoom(ZoomAction),
    /// The color picker's recent colors changed after a pick, most recent
    /// first (see `Ui::set_recent_colors`). Save them.
    RecentColors(Vec<plinth_core::theme::Color>),
    /// Delivered once, before the runtime tears windows down: on quit, console
    /// Ctrl+C or close, and at logoff/shutdown. Save here.
    CloseRequested,
}

/// A request a script, a shortcut, or a second launch hands to the running
/// instance: `plinth --verb <name> [arguments]` (ROADMAP D46). Each verb
/// is a row in `VERBS`, and the app answers it with the method its menu
/// entry calls, so a verb is never a second way to change the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verb {
    /// Show the spaces (`--show`, the desktop's "Show Plinth spaces").
    Show,
    /// Hide the spaces, as the tray's Hide spaces does.
    Hide,
    /// Open a new space on the pointer's monitor (`--new-space`, the
    /// desktop's "New space").
    NewSpace,
    /// Open the settings window, or bring it forward (`--settings`, the
    /// desktop's "Plinth Settings").
    Settings,
    /// Give All spaces the look in a theme file, as Load theme… on All
    /// spaces does, and keep it (ROADMAP F-58).
    ApplyTheme(PathBuf),
    /// Write Plinth's settings to a settings file, replacing it, as the
    /// Backup & reset page's Export settings… does (ROADMAP D50).
    ExportSettings(PathBuf),
    /// Apply the settings in a settings file at once, as an import Apply
    /// would, but keeping Start with Windows and Take over the desktop
    /// (ROADMAP D50).
    ImportSettings(PathBuf),
}

/// One row of `VERBS`: what a script types, and how it becomes a `Verb`.
#[derive(Debug)]
pub struct VerbSpec {
    /// The verb's name, in lowercase words joined by hyphens.
    pub name: &'static str,
    /// What each argument is, in order, for the usage line.
    pub args: &'static [&'static str],
    /// What the verb does, in one short sentence.
    pub help: &'static str,
    /// Builds the verb from exactly `args.len()` arguments.
    build: fn(&[String]) -> Verb,
}

impl VerbSpec {
    /// How to call the verb, such as `show` or `export-settings <path>`.
    pub fn usage(&self) -> String {
        std::iter::once(self.name.to_owned())
            .chain(self.args.iter().map(|arg| format!("<{arg}>")))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

const SHOW: VerbSpec = VerbSpec {
    name: "show",
    args: &[],
    help: "Show the spaces.",
    build: |_| Verb::Show,
};

const HIDE: VerbSpec = VerbSpec {
    name: "hide",
    args: &[],
    help: "Hide the spaces.",
    build: |_| Verb::Hide,
};

const NEW_SPACE: VerbSpec = VerbSpec {
    name: "new-space",
    args: &[],
    help: "Open a new space on the pointer's monitor.",
    build: |_| Verb::NewSpace,
};

const SETTINGS: VerbSpec = VerbSpec {
    name: "settings",
    args: &[],
    help: "Open the settings window.",
    build: |_| Verb::Settings,
};

const APPLY_THEME: VerbSpec = VerbSpec {
    name: "apply-theme",
    args: &["file"],
    help: "Give All spaces the look in a theme name or file; a space with its own look keeps it.",
    build: |args| Verb::ApplyTheme(theme_arg(&args[0])),
};

const EXPORT_SETTINGS: VerbSpec = VerbSpec {
    name: "export-settings",
    args: &["file"],
    help: "Write Plinth's settings to a file, replacing it.",
    build: |args| Verb::ExportSettings(absolute(&args[0])),
};

const IMPORT_SETTINGS: VerbSpec = VerbSpec {
    name: "import-settings",
    args: &["file"],
    help: "Apply the settings in a file, keeping a copy of the old ones; \
           Start with Windows and Take over the desktop stay as they are.",
    build: |args| Verb::ImportSettings(absolute(&args[0])),
};

/// Every verb, in the order the help lists them. `Verb::parse` reads this
/// table, and its errors name the verbs from it.
pub const VERBS: &[VerbSpec] = &[
    SHOW,
    HIDE,
    NEW_SPACE,
    SETTINGS,
    APPLY_THEME,
    EXPORT_SETTINGS,
    IMPORT_SETTINGS,
];

/// A file argument as an absolute path, against the current folder of the
/// process that reads it. A script's relative path is resolved by the launch
/// it runs, not by the running instance, whose folder is its own; the
/// instance reads the path back absolute, unchanged.
fn absolute(arg: &str) -> PathBuf {
    std::path::absolute(arg).unwrap_or_else(|_| PathBuf::from(arg))
}

/// Keeps bare theme names (such as `"Windows 95-98"` or `"Sunset"`) bare so
/// the running instance resolves them against built-ins and its themes folder,
/// while resolving explicit paths and existing files in the caller's cwd.
fn theme_arg(arg: &str) -> PathBuf {
    let path = Path::new(arg);
    if path.is_absolute() || path.is_file() || arg.contains('\\') || arg.contains('/') {
        absolute(arg)
    } else {
        PathBuf::from(arg)
    }
}

/// Why a command line is not a verb.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VerbError {
    #[error("no verb given; the verbs are {names}", names = verb_names())]
    Missing,
    #[error("unknown verb `{0}`; the verbs are {names}", names = verb_names())]
    Unknown(String),
    #[error("wrong number of arguments; usage: {0}")]
    Arguments(String),
}

/// The names in `VERBS`, for an error message.
fn verb_names() -> String {
    VERBS
        .iter()
        .map(|spec| spec.name)
        .collect::<Vec<_>>()
        .join(", ")
}

impl Verb {
    /// Reads a verb from its name and arguments, as a script types them
    /// after `--verb`. The name must match a `VERBS` row exactly, and the
    /// row says how many arguments follow.
    pub fn parse(args: &[String]) -> Result<Self, VerbError> {
        let [name, rest @ ..] = args else {
            return Err(VerbError::Missing);
        };
        let spec = VERBS
            .iter()
            .find(|spec| spec.name == name)
            .ok_or_else(|| VerbError::Unknown(name.clone()))?;
        if rest.len() != spec.args.len() {
            return Err(VerbError::Arguments(spec.usage()));
        }
        Ok((spec.build)(rest))
    }

    /// The verb's name and arguments, which `parse` reads back as this verb.
    pub fn to_args(&self) -> Vec<String> {
        let (spec, args) = self.parts();
        std::iter::once(spec.name.to_owned()).chain(args).collect()
    }

    /// The verb's row in `VERBS`, and its arguments in that row's order.
    fn parts(&self) -> (&'static VerbSpec, Vec<String>) {
        match self {
            Self::Show => (&SHOW, Vec::new()),
            Self::Hide => (&HIDE, Vec::new()),
            Self::NewSpace => (&NEW_SPACE, Vec::new()),
            Self::Settings => (&SETTINGS, Vec::new()),
            Self::ApplyTheme(path) => (&APPLY_THEME, vec![path_arg(path)]),
            Self::ExportSettings(path) => (&EXPORT_SETTINGS, vec![path_arg(path)]),
            Self::ImportSettings(path) => (&IMPORT_SETTINGS, vec![path_arg(path)]),
        }
    }
}

/// A path as a verb's argument. A path that is not valid Unicode cannot
/// travel as one, so its unpaired halves become U+FFFD.
fn path_arg(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|&arg| arg.to_owned()).collect()
    }

    /// One verb per row of `VERBS`, built from placeholder arguments.
    fn every_verb() -> Vec<Verb> {
        VERBS
            .iter()
            .map(|spec| {
                let args: Vec<String> = (0..spec.args.len())
                    .map(|index| format!("argument {index}"))
                    .collect();
                (spec.build)(&args)
            })
            .collect()
    }

    #[test]
    fn every_verb_round_trips_through_its_arguments() {
        for verb in every_verb() {
            assert_eq!(Verb::parse(&verb.to_args()), Ok(verb.clone()), "{verb:?}");
        }
    }

    #[test]
    fn every_row_builds_the_verb_that_names_it() {
        for (spec, verb) in VERBS.iter().zip(every_verb()) {
            assert_eq!(verb.parts().0.name, spec.name);
        }
    }

    #[test]
    fn verb_names_are_unique_lowercase_words() {
        let mut names: Vec<&str> = VERBS.iter().map(|spec| spec.name).collect();
        for name in &names {
            assert!(
                !name.is_empty()
                    && !name.starts_with('-')
                    && !name.ends_with('-')
                    && name.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                "{name}"
            );
        }
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count, "two verbs share a name");
    }

    #[test]
    fn the_verbs_without_arguments_are_their_names() {
        assert_eq!(Verb::parse(&strings(&["show"])), Ok(Verb::Show));
        assert_eq!(Verb::parse(&strings(&["hide"])), Ok(Verb::Hide));
        assert_eq!(Verb::parse(&strings(&["new-space"])), Ok(Verb::NewSpace));
        assert_eq!(Verb::parse(&strings(&["settings"])), Ok(Verb::Settings));
        assert_eq!(Verb::Show.to_args(), ["show"]);
        assert_eq!(Verb::Hide.to_args(), ["hide"]);
        assert_eq!(Verb::NewSpace.to_args(), ["new-space"]);
        assert_eq!(Verb::Settings.to_args(), ["settings"]);
    }

    #[test]
    fn nothing_is_not_a_verb() {
        assert_eq!(Verb::parse(&[]), Err(VerbError::Missing));
    }

    #[test]
    fn an_unknown_verb_lists_the_known_ones() {
        let error = Verb::parse(&strings(&["shw"])).unwrap_err();
        assert_eq!(error, VerbError::Unknown("shw".to_owned()));
        let message = error.to_string();
        for spec in VERBS {
            assert!(message.contains(spec.name), "{message}");
        }
    }

    #[test]
    fn names_match_exactly() {
        for name in ["Show", "SHOW", " show", "show "] {
            assert!(
                matches!(Verb::parse(&strings(&[name])), Err(VerbError::Unknown(_))),
                "{name:?}"
            );
        }
    }

    #[test]
    fn extra_arguments_are_refused_with_the_usage() {
        assert_eq!(
            Verb::parse(&strings(&["show", "now"])),
            Err(VerbError::Arguments("show".to_owned()))
        );
    }

    #[test]
    fn missing_arguments_are_refused_with_the_usage() {
        for args in [
            &["export-settings"][..],
            &["import-settings", "a", "b"],
            &["apply-theme"],
        ] {
            assert!(
                matches!(Verb::parse(&strings(args)), Err(VerbError::Arguments(usage)) if usage.ends_with(" <file>")),
                "{args:?}"
            );
        }
    }

    #[test]
    fn the_usage_names_each_argument() {
        assert_eq!(EXPORT_SETTINGS.usage(), "export-settings <file>");
        assert_eq!(SHOW.usage(), "show");
    }

    #[test]
    fn a_file_argument_is_made_absolute_against_this_process() {
        let Ok(Verb::ExportSettings(path)) = Verb::parse(&strings(&[
            "export-settings",
            "backup.plinth-settings.toml",
        ])) else {
            panic!("not an export");
        };
        assert!(path.is_absolute(), "{}", path.display());
        assert_eq!(
            path,
            std::env::current_dir()
                .unwrap()
                .join("backup.plinth-settings.toml")
        );
    }

    #[test]
    fn an_absolute_file_with_spaces_round_trips_unchanged() {
        let file = PathBuf::from(r"C:\Users\me\My Settings\work.plinth-settings.toml");
        for verb in [
            Verb::ExportSettings(file.clone()),
            Verb::ImportSettings(file.clone()),
        ] {
            assert_eq!(verb.to_args()[1], file.to_string_lossy());
            assert_eq!(Verb::parse(&verb.to_args()), Ok(verb));
        }
    }

    #[test]
    fn apply_theme_keeps_bare_names_and_resolves_explicit_paths() {
        let Ok(Verb::ApplyTheme(name)) = Verb::parse(&strings(&["apply-theme", "Windows 95-98"]))
        else {
            panic!("not apply-theme");
        };
        assert_eq!(name, PathBuf::from("Windows 95-98"));
        assert_eq!(
            Verb::parse(&Verb::ApplyTheme(name.clone()).to_args()),
            Ok(Verb::ApplyTheme(name))
        );

        let Ok(Verb::ApplyTheme(path)) =
            Verb::parse(&strings(&["apply-theme", r".\sunset.plinth-theme.toml"]))
        else {
            panic!("not apply-theme");
        };
        assert!(path.is_absolute(), "{}", path.display());
        assert_eq!(
            path,
            std::env::current_dir()
                .unwrap()
                .join("sunset.plinth-theme.toml")
        );
    }
}
