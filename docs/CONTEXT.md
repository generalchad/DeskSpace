# CONTEXT

Plinth's architecture and current behavior; read it before making changes.
`ENGINEERING.md` has the workflow and engineering rules, `ROADMAP.md` the
plan, the `D`-numbered decisions, and feature status.

## 1. What Plinth is

A free and open-source desktop space organizer for Windows. It groups desktop
items into movable containers ("spaces") and mirrors folders as live "lenses"
(comparable tools call these Folder Portals), with folding,
auto-hide, and per-space appearance control. The long-term goal is
feature-for-feature parity with comparable tools while staying native,
lightweight, and offline. The tree is an early but usable framework, not a
finished product. The direction is decided in `ROADMAP.md` section 2.

- **Goals:** native Win32 rendering and window behavior (no webview, no
  runtime); spaces live on the desktop, not above other apps; fast startup,
  low idle CPU, no telemetry; data-driven rendering and UI so app and platform
  stay decoupled; simple, forward-compatible configuration.
- **Non-goals (for now):** cross-platform support (the workspace is
  Windows-only), cloud sync or accounts, replacing Explorer.

## 2. Current status

- Build health is what CI reports; releases, progress, and feature status
  are `ROADMAP.md` sections 4 and 7.
- Verification: many behaviors are unit-tested but not confirmed on screen;
  `TASKS.md` section V lists them. They collect there without blocking
  development, while a release waits for the rows it covers. What was already
  confirmed, and when, is in `archive/ROADMAP-progress-log.md`.
- History: commits `07dba93`..`18ffac2` replace the old overlay together and
  only build as a series; bisect across them as one step.
- Code health: a non-test file past the ~800-line guideline gets a K task in
  `TASKS.md` section K; `crates/plinth-app/tests/guards/file_size.rs` enforces the
  limit and lists the exceptions. Section 3 lists the `app/` modules.

## 3. Architecture

```
                 +------------------+
                 |  plinth-app   |  binary: CLI, event handler, scene and
                 +---------+--------+  settings-form builders
                           |  depends on
             +-------------+-------------+---------------------+
             v                           v                     v
   +------------------+        +----------------------+  +------------------+
   | plinth-config |        | plinth-platform   |  | plinth-update |
   +---------+--------+        |  Win32, DWM, D2D,    |  |  update check    |
             |                 |  shell, native UI    |  |  and install     |
             |                 +----------+-----------+  +------------------+
             +------------+---------------+
                          v
                 +------------------+
                 |  plinth-core  |
                 +------------------+
```

The rules that keep this shape (dependency direction, `unsafe` only in the
platform, data-driven UI) are `ENGINEERING.md` section 3.

### Crate responsibilities

`core`, `config`, `update`, and `app` are `#![forbid(unsafe_code)]`.

- `plinth-core`: the pure domain: geometry, ids, items, spaces, desktop,
  layout engine, command layer, theme and palette. No OS dependencies, no IO.
- `plinth-config`: the persisted schema (`Config`, `WindowSettings`),
  versioning and migration, an atomic `ConfigStore` over TOML, and
  non-destructive first-run migration from an existing DeskSpace installation
  (`ConfigStore::migrate_from_legacy`).
- `plinth-update`: update checking and installation (ROADMAP F-45) on
  `cargo-packager-updater`; it depends on no workspace crate.
- `plinth-platform`: the UI runtime and message loop, space windows, DWM
  styling, the Direct2D painter, tray, popup menus, the data-driven settings
  window, desktop-shell discovery, shell items and the icon cache, DPI, and
  global hotkeys.
- `plinth-app`: two binaries. `plinth` (`main.rs`) holds the `clap` CLI
  (`cli.rs`), startup and welcome (`bootstrap.rs`), the `EventHandler`
  (`App`, `app.rs`), model-to-scene conversion (`scene/`), the settings
  form and its mapping onto `Config` (`settings/`, pure), and the managed
  store that holds a normal space's shortcuts (`storage.rs`).
  `plinth-watchdog` (`watchdog_main.rs`) is the takeover crash helper.
  `app.rs` keeps the `App` struct and `on_event`;
  the rest of `App` is split across `app/`, one `impl App` block each:

  | Module | Owns |
  |--------|------|
  | `ids` | `Timer`, `MenuId`, `NewShortcut`, and the menu preset tables |
  | `persist` | `dispatch`, `commit`, `save` / `schedule_save` / `flush_save` |
  | `effect` | `Effect` and `App::run`: a decision changes `App` and returns effects as data, and `run` carries them out against `Ui`, so tests assert what an event means (R17) |
  | `view` | resolving a space's look (`theme_for`, `grid_for`, `palette_for`, `layout_for`), `refresh_space`, `reflow_space`, what Windows reports (`SystemLook`), per-space scroll and icon factor (`ViewCache`), the desktop layer and takeover (`LayerState`) |
  | `hit` | surface lookups (`surface_item_at`, `surface_palette`, `item_index`) |
  | `selection` | `Selection`, keyboard selection (`on_navigate`, `on_typed`), `active_items` |
  | `pointer` | `PointerState`, mouse events, resize, hover, marquee |
  | `wheel` | `on_wheel`, `scroll_by`, `scroll_by_x`, and the plain-data `wheel_action` that picks zoom, sideways, vertical, or nothing |
  | `zoom` | icon-size zoom (`ZoomLevel`), Ctrl+wheel, Reset, and the zoom pop-up |
  | `drag` | `Drag`, drag-to-rearrange, the drag image, and drag out |
  | `columns` | a Details header: a click sorts on release, a drag reorders, a divider drag resizes |
  | `filter` | `FilterBarState`, per-space session-only inline search/filter bar, live matching, and viewport inset (D33) |
  | `fold` | `FoldRuntime`, hover/click/drag-over temporary unfolding, 400 ms leave grace, idle auto-fold, and compact pill sizing (D36) |
  | `privacy` | `PrivacyRuntime`: the session-only Privacy mode for every space, the spaces the pointer reveals and their 400 ms re-mask grace, the space the keyboard keeps revealed, `is_masked`, `masking` (what a space hides now), and `hold_for_menu`, which holds fold's re-fold and the re-mask while a menu is open (D34) |
  | `rename` | `EditState`, inline rename of titles and items |
  | `files` | drops, delete, prune, `resync_desktop_layer` |
  | `facts` | reading a normal space's item facts again at startup, and applying what the icon worker hands back |
  | `clipboard` | cut / copy / paste |
  | `menus` | space, item, and tray menus, `create_space` |
  | `space_icons` | `SpaceIcons`: the title icons' sets, loaded off the main thread, the automatic match memo, the glyph cache, and the download consent (D16) |
  | `title_icon` | the title icon as a button while a space's title is renamed (D16) |
  | `lens` | keeping folder watches in line with the model, swapping in a lens's list, browsing into subfolders |
  | `undo` | `UndoStack`, recording an action, and undoing or redoing it (ROADMAP D11) |
  | `animation` | turning the settings and Windows' switch into each window's `Play` (ROADMAP D12) |
  | `settings_session` | the settings window's open, preview, Apply, and Cancel |
  | `visibility` | show/hide, Quick-hide (`HideMode`, `VisibilityPlan`, `toggle_quick_hide`), Peek, the desktop "Show spaces" verb, start with Windows |
  | `hotkeys` | `Hotkeys`: registering the global hotkeys at start, changing them as one set on Apply, and releasing them; `Registrar` is the seam tests replace |
  | `info_tip` | the hover info tip |
  | `debug` | the debug window's panel and actions, and the log console's feed (ROADMAP D14) |
  | `update` | `UpdateState`, update checks, downloads, the quiet-moment install, `InstallOnExit` |
  | `verbs` | `on_verb`: answering a `Verb` from a script or another launch, and `apply_without_window` for a verb that changes settings while the window is closed (ROADMAP D46) |

## 4. Domain model (`plinth-core`)

### Geometry and ids

- `Point { x, y }`, `Size { width, height }`, and `Rect { x, y, width, height }`
  (with `contains`, `intersects`, `union`, `offset`, `inset`,
  `with_position`, `center`) are `Copy`, `serde`, `Default`.
- `SpaceId(u64)` and `ItemId(u64)` are transparent serde newtypes.
  `Desktop::next_space_id` / `next_item_id` give the next id above both the
  ids present and every id handed out this session, so an id freed by a
  delete is never reused while undo may restore it (ROADMAP D11). The
  session's highest ids are not saved; after a load the ids present stand in
  for them.

### Item

`Item` and `ItemKind` (`item.rs`; the fields are documented there) are a
path, a label, a kind, a grid position, and facts read from the file
system. A normal space's items are shortcuts in the store, apart from files
stored or listed in place before spaces held shortcuts; a lens's items are
its folder's files (ROADMAP D3).

`core` does no IO, so whoever creates an `Item` passes in the `ItemFacts` it
read with `plinth_platform::item_facts` (to `Item::new` or
`Command::AddItem`): `kind`, `size`, `modified`, `compressed`, `encrypted`, and
`cloud_status`; tests pass `ItemFacts::default()`. A lens's listing brings
them again each time. A normal space's files are read again at each startup
(`app/facts.rs`): the icon worker reads them once no icon is waiting, a
file at a time, and hands back one batch per space: the facts of each file
it read, and the items whose files are gone. The app applies each batch
outside every undo entry, waiting for an open one to finish first: it
drops the gone items, then writes the facts as one `RefreshItemFacts`.

An item is dropped for its file only when the file is gone for certain
(`file_is_gone`): the read says "not found" and the path's drive or share
still answers. An unplugged drive, a share that is down, and a refused
read all leave the item listed with the facts it has (ROADMAP D3).
`App::remove_gone` is the one place that decides, for the startup batch
and for the prune after an item action alike, and it reads the path the
item has now. `ItemKind::classify(path, is_folder)` is pure: a
folder, else by extension; a path with no extension is `Other`, and only
`with_kind` yields `Drive`. `label` defaults to the file stem. `position` is
the top-left of the item's grid cell **relative to the space's content
area**, so moving a space never touches its items.

### Space

`Space` and `SpaceLook` are in `space.rs`, where every field is documented;
`space_chrome.rs` holds the geometry of its title bar, tab strip, and status bar.
A space stores a reference to its icon (`SpaceIcon`, `icon.rs`), not the
picture; it is resolved when the space is drawn (S7).

A space follows the global `Theme`, grid spacing, and typography until it is
customized. `SpaceLook` is its own copy of every look setting: the whole theme
(`ui_mode` unused, with composable chrome primitives in `theme/chrome.rs` and
compiled-in presets in `theme/presets.rs`) plus icon spacing, edge padding,
`title_height`, and optional per-space `Typography`. It is seeded from the
global settings (`SpaceLook::from_global`) the first time and kept when
customization is turned off, so turning it back on restores it. `active_look()`,
`theme(global)`, and `grid(global)` resolve what a space is drawn with.

Files from before `look` stored per-space `opacity`, `tint`, `text`, and
`icon_size`. They are still read (private, never written), and
`merge_legacy_overrides` turns them into a customized look at startup:
opacity becomes the tint opacity it produced, and a tint or text color turns
on custom colors, taking the other color from the palette shown at the time.

Helpers: `title_bar()`, `visible_rect()` (the full-width title bar when folded,
else `rect`), `folded_rect_for_width(desired_width)` (anchored pill rect when
compact-folded, D36), `content_rect()` (empty when folded),
`resize_edges_at(point, border) -> ResizeEdges` (none when locked or folded;
corners twice as wide as edges), item lookup/insert/remove, and `set_position`.
Per-space `FoldSettings` (`fold.rs`: `open_mode`, `hover_delay_ms`,
`idle_fold_secs`, `compact`, `anchor`) drives hover/click/idle/compact fold
policy alongside `Theme.fold_button` (`FoldButtonVisibility`). Item geometry (hit rects, the scroll extent, and the visible
range) comes from `ViewLayout`, not the space.

`Space::privacy` and `Space::exclude_capture` (D34) are switches saved with
the space, outside `SpaceLook`: Privacy mode masks its items until it is
revealed, and capture exclusion keeps its windows out of screen captures.
`Space::never_hide` (D35) keeps a space on screen when Quick-hide hides spaces
and desktop icons together (`SetSpaceNeverHide`).
The app decides on every scene whether a space is masked (`App::is_masked`,
`app/privacy.rs`): by its own switch or the session-only one for every space,
unless the pointer is over it or left it less than 400 ms ago (while
`PrivacyChoices::reveal_on_hover` allows), a rename is open in it, or the
keyboard last acted on its selection. What a masked space hides is one global
choice, `WindowSettings::privacy` (`PrivacyChoices`, on All spaces → Privacy): its icons,
its names (labels, Details cells, tile and Content lines, group headers), and
its titles (the title and the tab names), the last off by default. The scene
carries it as `SpaceScene::masked` (`Masking`), and `scene/privacy.rs`
replaces each hidden text by block characters of the same word lengths, so
the real names never reach the painter. No item info tip shows while names
are hidden, nor a lens's title tip while titles are, and the zoom pop-up
shows a hidden title redacted. The painter draws those
words as bars and the icons blurred (Rendering, section 6). The desktop
layer's loose icons are never masked.

`Space.source` (`source.rs`) says what fills the space. `SpaceSource::Items`
is the default and holds the space's own items, as before. `SpaceSource::Folder`
makes it a lens (ROADMAP D3, M4): the `FolderView` holds the bound path, the
hidden and filter settings, and says how the title follows the folder
(`LensTitle`); `Space.title` is the text every reader shows, computed by the
app when the folder or the title setting changes. A space also holds a `view`
(`SpaceView`, `view.rs`): its layout mode, its sort rule, and whether it keeps
that order as items come and go (D17), apart from `look`, so a normal space and
a lens share them. `Space::keeps_sorted()` is true for a lens always and for a
normal space whose view asks; such a space re-sorts after an item is added,
moved in, or renamed, and when the choice is turned on, and it refuses a
manual rearrangement. `ViewLayout` (`view_layout.rs`) derives every item's
rect, the content extent, the scroll axis, and the visible range from the
mode, the content size, the item count, and the cell metrics. The icon views
hand it the grid; Small icons (W16) and List (W17) use an inline cell (a 16 px
icon and one label line beside it). Small icons wraps the cells into rows and
scrolls down; List fills a column top to bottom and scrolls sideways. Details
(W18) gives every item a full-width row under a fixed header whose columns
sort by the space's `SortRule`; the app formats its column text when it builds
the scene, so painting never asks the shell or the clock. `SpaceView.columns`
(W30) says which columns a space shows and in what order, Name always first;
`DETAILS_COLUMNS` holds what each one is. The list is sanitized on load and
after every edit, and a hand-edited one can never fail the config load. OneDrive-only
columns (`Column::Status`, reading steady-state placeholder attributes — plus
`FILE_ATTRIBUTE_UNPINNED` and `System.StorageProviderState` for OneDrive folders
off the UI thread, capped per listing and never hydrating placeholders) are shown
and offered in menus, sorting, grouping, and Settings only when the
folder watch detects that a lens's folder lies under a OneDrive root (`App::onedrive_lenses`);
a newly created OneDrive lens inserts `Column::Status` right after Name on its first
listing and amends the creation undo step, while normal spaces and non-OneDrive lenses
keep any stored spec untouched and hidden. In non-Details views, OneDrive lenses also
draw each item's `CloudStatus` glyph inline before line 1 of its label (`12` px glyph +
`3` px gap at 96 DPI, narrowing and left-aligning Grid labels to match) unless
`FolderView::show_sync_status` (default `true`) is off, while normal
spaces and local lenses stay untouched. Dragging
a header divider sets a column's width live (`app/columns.rs`): Name is held at
its width for the drag, so the divider follows the pointer, and takes the rest
again on release. Dragging a header moves its column on release, with only an
insertion mark until then (`DetailsView.drop_mark`). None of the
order-placed views writes `Item.position`, so a hand arrangement returns when
the space goes back to an icon view. Tiles (W21) wraps 48 px icons with three
lines beside each (name, type, size), and Content (W22) puts one item on each
full-width row with its labelled date and size on the right and a separator
between rows. `SpaceView.compact` (W33) switches these views' cells to
`COMPACT_CELLS`; the icon views keep the look's spacing. The lists (List,
Details, Tiles, Content) run to the content's edges, as Explorer's do, so
Details' first row sits right under its header; only the icon views keep the
look's edge padding (`ViewMode::edge_padding`).
`SpaceView.group` groups the items in any view (D18). The stored order stays
as it is: `App::sync_grouping` derives a `Grouping` (display order and groups,
with the names from `crate::grouping`), cached behind `GroupingKey`
(`Space::items_revision`, grouping rule, local day, folded groups, and active
filter projection) so unchanged repaints are O(1), and `ViewLayout::with_grouping`
maps stored indices to display positions, so its readers need not know. When a space's
inline filter bar is open (D33), it sits inside the title bar (right-aligned
beside the title or tab strip when wide, spanning the title slot when narrow,
and suppressed during an inline title rename), `FilterQuery` matches displayed
item labels case-insensitively, and `FilterProjection` / `ViewLayout::with_filter` /
`Grouping::new_filtered` project only matching items into `Space::content_rect`
without shifting the viewport or mutating `Space.items` or `Item.position`.
`WindowSettings.type_to_filter` (off by default) lets typing a non-whitespace
character in a space open and type into the filter bar instead of type-to-select.
The projection follows the item revision, query and extension display setting. Each rebuild drops selections that vanished
or stopped matching. Folded groups are
session state in `ViewCache`; their items have no position, so nothing can hit,
select, or scroll to them, and a rebuild drops them from the selection. `SpaceView.status_bar` adds Explorer's
status bar along the bottom edge (W19): the item and selection counts and the
selected files' size on the left, and the Details and Large icons buttons on
the right. It is chrome, so `Space::content_rect` leaves its height out and
layout, scrolling, and hit tests shrink with it. It is off for new spaces and
on for new lenses. A new lens takes its view, its title mode, and its
hidden-files choice from All spaces' New lenses page (`WindowSettings.new_lens`);
a new space its view from the New spaces page
(`WindowSettings.new_space_view`, W40). `SpaceView.extensions` (W28)
decides whether a space's labels show filename extensions: `Show` and
`Hide` are its own answer, and `Automatic` follows today's rule,
Explorer's option on a space that mirrors Explorer's display
(`App::shows_extensions`, the one reader). The View ▸ menu's "File name
extensions" check shows what the space shows now and flips to the
opposite; the View page offers all three. `SpaceView.thumbnails` (D51)
similarly uses `Thumbnails` (`Automatic`, `Show`, `Hide`), resolved by
`App::shows_thumbnails` across normal spaces, lenses, and the taken-over
desktop (`Automatic` follows Windows' *"Always show icons, never
thumbnails"* option on every surface). The View ▸ menu's "File thumbnails"
check flips what the space currently shows (undoable), and the View page
offers all three. `scene/thumbnails.rs` enables extraction only in
icon views and Tiles at or above `THUMBNAIL_MIN_LOGICAL_PX` (32 px scaled
by display DPI), downgrading `OnlineOnly` cloud placeholders to
`ThumbnailMode::CacheOnly` so thumbnails never hydrate files. `SpaceView.icon_size` (D52, `Option<u16>`, clamped to `SPACE_ICON_SIZE_RANGE` `16..=256`) gives each
space its own logical icon size override when `ViewMode::Icons` is active without
detaching `SpaceLook`, while fixed icon presets and order-placed views clear it.
`Space.tabs` (`TabSettings` in `tabs.rs`, off by default) adds a per-space tab
strip along `TabOrientation` (`Top`, `Bottom`, `Left`, `Right`) sized within
`TAB_SIZE_RANGE` (`20..=120` logical px scaled with `title_height`), and saves
`Space.current_page` (`0`-based, clamped when pages shrink). `Space::tab_strip_rect`
carves the strip out of the space body and shrinks `Space::content_rect`, so
`app/tabs.rs` and `scene/tabs.rs` drive `TabStripVisual` (`PreparedScene`
pre-encoding labels with zero paint allocations) while keeping `ViewLayout`
rule-free: `Paginate::Fit` pages items by capacity without scrolling, and
`Paginate::ByGroup` gives each group its own tab (falling back to `Fit` when
ungrouped). Hit tests, the marquee, keyboard
navigation, the drag drop index, and the scroll indicator all read the same
layout. `FolderEntry` is what the platform reads from the folder.
A lens's items are a live cache, built off the UI thread, because filtering and
sorting a big folder takes far longer than a frame. The watch worker lists the
folder and gives the entries to the lens's `LensBuilder` (`lens_build.rs`, pure),
which filters hidden entries, the view's "Show only" and "Hide" patterns
(`wildcard::matches`), and its "Modified" window, sorts by the space's
`SortRule`, keeps the first "Show at most" entries (D30), and reconciles by path so
an `ItemId` survives a refresh. The window's cutoff is part of the
`LensRules`, rounded down to the hour, so the rules change once an hour while
a lens has a window; `App::sync_watches` then sends the moved cutoff, and a
timer runs it just after each hour turns. Ids come from a block the watch reserved
(`Desktop::reserve_item_ids`), and an item the model re-points tells the worker
(`App::note_renamed_lens_item`). The worker posts the finished `LensList`, and the
app swaps it in with `Command::SyncLens`, which places the items; the list
it replaces is freed off the UI thread (`Desktop::take_retired_items`, in
`App::dispatch`). A lens keeps its size whatever its folder lists, and scrolls,
unless its Folder page's "Resize to fit when contents change" is on
(`FolderView::resize_to_fit`; ROADMAP D29). One that resizes and would need more
than its monitor's work area stops at that edge, and stays that size for later
listings, so a huge folder never makes a window millions of pixels tall. A list
names the `LensRules` it was built under, and one that
no longer matches the lens, like one for a folder it no longer shows, is dropped.
A change of rules goes to the worker through `App::sync_watches`, and it builds
again from its last listing without reading the folder. A grouped lens's display
order stays on the UI thread: on 50,000 items it takes about 3.5 ms, and
7.4 ms by Type, the figure accepted when B37 landed. Explorer's first type
name for each extension is loaded by the watch worker when it lists the
folder, into a cache shared with the UI thread, so the UI thread no longer
pays that 14 ms spike. They are never written to the config,
and `Config::migrate` drops any a hand-edited file lists. `AddItem` and
`MoveItem` into a lens are `Rejected`; file changes there are shell
operations: a drop on a lens moves
(or copies) the files into its folder with `Ui::transfer_files` and
`OnCollision::Ask` (`App::drop_into_lens`). A lens on the storage
folder, or inside it, is kept but never watched, and counts as unavailable:
the folder watch refuses it by its final path, so a junction into the store
is caught too, and the UI thread resolves no lens path to decide it. A
folder the user has just picked or is writing into is also checked on the
spot (`ItemStore::allows_lens`; see its callers), against the store's final
path resolved once at startup.
An unavailable lens (`App::unavailable_lenses`) stores an
`UnavailableReason` and draws its reason message — `"Folder not found"`
(`UnavailableReason::Missing`), `"Network location not available"`
(`UnavailableReason::Network`), or `"Folder not available"`
(`UnavailableReason::Other`) — alongside its path in place of items
(`SpaceScene::placeholder`).
A lens whose folder was renamed or moved where it may follow (D19) is
re-pointed with `SetLensFolder`, one "Change folder" undo entry, and shows
"Folder moved:" and the new path along the bottom of its content area
(`SpaceScene::notice`, from `App::notices`) until `Timer::Notice` clears it
about 3 s later.
A browsed lens's watch holds its handle on the lens's own folder and lists the
subfolder it shows, so renaming that folder is not blocked by an open handle
below it; the lens follows the move and drops the browse. A subfolder that
is renamed or deleted instead leaves its path unavailable, and the lens
returns to its own folder.
Opening a folder in a lens (double-click or Enter) shows it in place
(D18): `App::browsed` keeps, per lens and for the session only, the
subfolder shown and the lens folder it was browsed under, and
`App::lens_folder` joins them. Every file operation and the watch read
`lens_folder`, and so does the title icon, so it and "Folder not
available" describe the same folder; the lens's settings and title source
keep its own folder. A shortcut opens as before, since it can point anywhere, and
`browse_into` never leaves the lens's folder. When the lens's folder
changes or the lens goes, `sync_watches` drops the browse, and Change
folder… drops it even for the same folder, so it, its undo, and a restart
all return to the lens's folder. The
title reads `Title › Sub › Sub2` (`scene::browse_title`) and, when too
long, is cut from its start so the folder shown stays in view
(`SpaceScene::title_keeps_end`). The painter measures the title's
DirectWrite clusters once per title, so a cut never splits a character,
and recuts by arithmetic as the width changes.
A lens's title bar shows its folder's own shell icon once the icon worker has
loaded it, and the generic folder icon until then; while unavailable,
`IconCache::folder_icon` provides the shell's missing-folder overlay
(`SIID_FOLDER` + `SIID_WARNING`) for `UnavailableReason::Missing`, the
disconnected network drive icon (`SIID_DRIVENETDISABLED`) for
`UnavailableReason::Network`, and the generic folder icon otherwise, so a
slow or unreachable folder never stalls a scene; a normal space's title bar
shows none. A lens with "Show only" patterns and no icon of its own shows a
magnifier instead of its folder's icon, alone or as a tab (D45): a symbol of
the glyph font (`TitlePicture::Symbol`), which `scene::title_picture`
chooses, while a missing or offline folder still shows the shell's picture.
Hovering a lens's title bar tips the folder it displays (`scene::title_tip`),
prefixed with `UnavailableReason::message` while its folder is unavailable;
a normal space's title bar tips nothing (W27).
Deleting a lens always asks and only unlists it: its folder and files stay,
it is no longer watched, and `stored_paths` and `release_item` never touch its
files.

### Desktop and desktop layer

`Desktop { spaces: Vec<Space>, layer: DesktopLayer, layout: GridSpec }` has
crate-private add/remove space and add/remove/move item, behind `Command`,
and public `space_item_count` and `space_at(point)` (topmost hit on
`visible_rect`). The `layout` field is the global grid, a setting edited in
place like the global theme (its doc says why). `move_item` validates the
target before removing the item, so a failed move never loses it, and resets
the item's position to the origin for the next re-flow to place. It only
takes items from spaces, so `Command::MoveItem` on a layer item is `Rejected`;
a loose item enters a space through the file-move path. `next_item_id` spans
the spaces and the layer, and `item` finds an item in either.

`DesktopLayer { items: Vec<Item> }` is the desktop's loose items: the
Desktop-folder files no space holds (ROADMAP D7). The shell is the source of
truth, so it is a refreshed cache (`Command::SyncDesktop` reconciles by path,
keeping `ItemId`s) with no chrome. A layer item's `position` is absolute, in
virtual-desktop coordinates. `Desktop::layer()` reads it.

### Layout engine (`layout.rs`)

`GridSpec` (fields documented there; defaults in its `Default`) is the grid
every space lays out on.

- `arrange_space` resizes the space to fit its items (unless it is locked or
  `Space::keeps_size`) and lays them on the grid in content-relative cells:
  up to `columns` wide normally, `columns_for(width)` wide for a space that keeps
  its size. `position_items` does only the second part. A view that places items by order (Small icons and
  List) does
  neither: it keeps the space's size and `Item.position` (D17). It stamps `grid.title_height` onto the space, so a
  scale change reaches the title even for user-sized spaces. It does nothing
  for a locked space; `Command::Reflow` handles those (title height and
  positions only, size kept).
- Auto-sized icon grids grow and shrink with their item count, keeping at
  least one column. Fitting a manually sized grid restores that behavior
  unless the monitor's work area caps it.
- `GridSpec` is the logical 96-DPI / 100 % base the config stores;
  `GridSpec::scaled(scale)` is the effective grid for a display. The app
  derives a per-space scale (the space's `Theme.icon_size` or Explorer's icon
  size, times the space's monitor DPI) and shares it through `layout_for(id)`
  / `metrics_for(id)`. The title bar and window snap step take the DPI alone
  (`GridSpec::scaled_with_title`), so a zoom or differing icon size never
  changes them across spaces on the same monitor.
  Commands take the effective grid of the space under the action
  (`Desktop::apply_with_layout(command, layout, bounds)`; `apply` delegates
  with the stored base). Scene geometry, hit tests, and scroll all read the
  same per-space grid, so painter and pointer always agree. A customized
  space's base grid and theme are its own (`Space::grid`, `Space::theme`).
  A space's row is as tall as its items draw
  (`ItemMetrics::grid_cell_height`), whatever the look (ROADMAP D28); under
  the `MatchExplorer` preset its column is Explorer's and its cells touch.
  Only the desktop layer keeps Explorer's whole cell (`App::layer_layout`),
  since its items sit where Explorer put them. An icon cell's highlight hugs
  the icon and the lines its own label takes; the painter counts those when
  it prepares a scene (`render/d2d/label_lines.rs`).
- `resize_rect` moves the grabbed edges to a point, snapped to the fine
  `snap` step, keeping opposite edges fixed, at least `min_space_size()` (one
  icon cell plus padding) and inside the work area. With `fit_to_grid` on
  (the default), `ViewMetrics::fit_rect` then rounds the dragged axes to whole
  cells of the space's current view, keeping the grabbed edge: icon cells for
  the icon views; Small icons, List, and Tiles' own cells; Details and Content
  rows only, with the width left at `snap` (`ViewMode::rows_fill_width`). The
  height fit counts the title bar, the status bar, and Details' header as
  chrome, so no row is cut off by them. `scroll_step()` is one icon row per
  wheel notch.
- `snap_to_grid` / `snap_rect` snap to the grid, `clamp_to_bounds` keeps
  rects in the work area, and `resolve_collisions` pushes overlapping spaces
  down.
- `snap` (`snap_move`, `snap_resize`, `auto_gap_axes`, `measure_guides`, paired
  with `app/snap.rs`) aligns dragged or resized spaces to sibling edges/centers,
  workspace margins/centers, and the median gutter inferred from neighbors on
  the active monitor, falling back per axis to `GridSpec::snap`. Holding `Alt`
  bypasses snapping; live alignment lines and gap badges draw through
  `Ui::set_snap_guides` into `win32/guide_overlay.rs`.
- `placement::new_space_origin` picks where a new space goes (ROADMAP D10).
  The app calls it in `App::create_space` and passes the result to
  `Command::CreateSpace`, which still only clamps, so the starter layout and tests can
  name an exact spot.

### Command layer (`command/`)

All mutations flow through `Desktop::apply_with_layout(command, layout,
bounds) -> CommandOutcome` (`Applied | NotFound | Rejected`;
`is_applied()` is the usual check), where `layout` is the effective grid and
`bounds` the work area of the monitor nearest the action (`work_area_at`).
`command/mod.rs` holds the types and a dispatch `match` whose every arm calls
a private `Desktop::apply_<variant>`; `space_ops.rs`, `item_ops.rs`,
`lens_ops.rs`, `layer_ops.rs`, and `tab_ops.rs` hold those by what they
change, and `mod.rs`
the shared helpers `with_space` (run a
change on a space or report `NotFound`), `rearrange`, and `close_gap`. The
variants and their fields are documented on `Command`; the rules below are the
ones a variant's doc cannot show.

- `CreateSpace { title, at, size, locked, view }` clamps to the work area
  (no snap). `MoveSpace`, `SetSpaceRect`, `ResizeSpace`, and `FitToContents`
  reject locked spaces and snap to the grid; `PlaceSpace` places a magnet- or
  `Alt`-placed rect inside bounds without re-snapping to the uniform grid;
  `SnapAll` skips locked spaces.
- `ResizeSpace` also rejects folded spaces and an empty edge set, marks
  the space user-sized, and (with `fit_to_grid`) fits to whole cells of the
  `ViewMetrics` it carries. A normal space uses `fit_size` for both the
  confirmation and the resize. It wraps within the current monitor's work
  area, counting group headers and skipping folded items. A capped icon
  grid keeps its fitted size on reflow (D23).
- A Details lens fits horizontally (D29). `app/columns/fit.rs` measures
  batches of the current listing with the same formatting as the scene.
  A change of listing, view, size or font invalidates unfinished work.
  `FitLensColumns` applies the widths and rect in one undo step. The fitted
  Name width survives restart, even when the columns scroll sideways.
  Dragging a divider releases it. The Settings snapshot keeps the widths
  without committing other previews.
- `KeepSize` pins the size without moving the rect. The app sends
  `KeepSize` before re-flowing a self-sizing space whose icon factor changed
  (`App::keep_size_on_zoom`: a zoom, the icon-size setting, a preset, or
  Explorer's own size, never a DPI move), so an icon-size change keeps every
  space's size and re-flows its columns, as an Explorer window does. Settings
  Cancel lets the spaces its preview pinned fit their items again
  (`Session::pinned`). `AddItem`, `MoveItem`, and `AutoArrange` stop a space
  at its work area's width and height too, pinning it and scrolling its items
  (C12, D23).
- Tab groups (D45) change together. After every applied command,
  `keep_groups_whole` (`tab_group.rs`) gives each group the frame (rect,
  fold, lock, user size, title height) of the member the command changed,
  the shown one first, and dissolves a group of one; `touched_by` names
  every member, so the repaint and the undo entry cover the group. A hidden
  tab takes no part in `SnapAll`'s collisions, and a deleted shown tab hands
  its place to the tab after it.
- `SortSpace { id, rule: SortRule }` sorts by the rule's key (name, type,
  size, or modified), direction, and folders-first, and keeps the rule as the
  space's own; a lens uses the same rule in `SyncLens`.
- `RefreshItemFacts { space, facts }` writes only an item's `size`,
  `modified`, `created`, `compressed`, and `encrypted`, skips an id the space
  no longer holds, and is `Rejected` when no fact differed. A kept-sorted
  space sorts and re-places its items; any other keeps its order and
  positions. A lens is `Rejected`, because its listing owns its facts.
- `CreateLens { title, at, size, folder, locked, view }` clamps like
  `CreateSpace` and starts the lens with `folder`, its `FolderView`, which the
  app fills from the New lenses page. `SetLensFolder { id, path, title }` rebinds it, sets
  its title text, and clears its items until the next sync when the path
  changes; pointing it at the folder it already shows keeps them.
  `SetLensTitle { id, title, text }` sets how the title follows the folder
  (D17); `SetLensView { id, view }` replaces its folder view; `SyncLens { id,
  items }` swaps in a list a `LensBuilder` finished. The builder keeps ids by
  path, drops hidden entries unless the view shows them, and sorts by the
  space's `SortRule` (natural names, so `file2` comes before `file10`; folders
  first when asked). "Show only"
  (`include`) keeps only files whose name matches, and "Hide" (`exclude`)
  drops any match, file or folder (D18). The lists are capped by
  `FolderView::clamped` when the config loads and in `SetLensView`.
- `CustomizeSpace { id, on, seed }` turns a space's own look on or off,
  seeding it from `seed` (the global settings) only when it has none.
  `SetSpaceLook { id, custom, look }` sets both exactly (clamped): settings
  edits pass `custom: true`, and Cancel uses it to restore a snapshot.
- `SetSpaceView { id, view: SpaceView }` sets a space's view (D17): its icon
  mode, sort rule, and keep-sorted choice, apart from the look. The app
  reflows that space and saves, and lists a lens's folder again when its rule
  changes. Every space has a `Space.view`, so a lens needs no separate command.
- `RestoreSpaces { spaces }` is undo's and redo's way back (ROADMAP D11): it
  puts recorded spaces back exactly, each at its recorded index, without
  applying the layout, and changes nothing if any item id would clash. Undo
  stores no lens items (`Space::undo_snapshot`), so a lens brought back keeps
  the items it holds while it shows the same folder, and its worker lists or
  rebuilds as `App::sync_watches` tells it to.

### Theme (`theme.rs`)

`Theme` holds every look setting. Each field is documented in `theme.rs`,
its default is in `Theme::default`, and its range is the `*_RANGE` constant
beside it.

- `Preset` bundles the item-display choices: `MatchExplorer` mirrors
  Explorer's icon size, spacing, check boxes, and extensions; `Custom` uses
  Plinth's own item settings (`Theme::match_explorer()` reports which). It
  is the Icons & labels page's "Item preset" dropdown, and that page's
  icon-size, icon-spacing, and edge-padding fields are greyed under
  `MatchExplorer`. More presets and import/export are planned (ROADMAP F-48).
- Ranges live beside their field (`theme.rs`); `GAP_RANGE` and `SNAP_RANGE`
  are in `layout.rs`, `NEW_SPACE_SIZE_RANGE` in `plinth-config`'s
  `schema.rs`. Use the constant, never a literal range.
- `Theme::palette(system_dark) -> Palette` resolves concrete colors from the
  Windows 11 dark (`#202020` / white) or light (`#F3F3F3` / `#1A1A1A`) base,
  or the custom colors: `dark`, tint with alpha, title fill, title and item
  text, hover/selected fills, `marquee` (the opaque selection box color),
  border, `check_fill`, and `edit: EditColors` for the rename field (which
  follows the system mode, not the space's). `ThemeMode::resolve(system_dark)`
  decides dark or light; `mode` (through `Theme::is_dark`) colors the spaces,
  and `ui_mode` drives `App::ui_dark` and `Ui::set_ui_dark` for Plinth's
  own chrome.
- `Palette::with_accent(accent)` replaces only `selected_fill` and `marquee`
  (made the opaque accent) with the accent at their current alphas.
  `Theme::palette_with_accent`, which `App::surface_palette` (`app/hit.rs`,
  via `palette_for`) calls with `plinth_platform::system_accent_color()`
  (the DWM `AccentColor` registry value, `0xAABBGGRR`), applies it when
  `use_accent` is on. The border takes the accent only with
  `BorderSource::Accent`; by default it is white in dark mode and black in
  light mode, as Explorer's are, whatever the text color. Whenever an
  accent is known it also sets `check_fill` to it, opaque, whatever
  `use_accent` says, because Explorer's check boxes always use the accent.
- `Backdrop::Solid` forces an opaque tint; `Backdrop::Clear` has no blur and
  lets the tint reach 0 %. On Windows 11 Composition, `Backdrop::Acrylic`
  layers subtle frosted noise grain and a luminosity veil over the live host
  backdrop (`render/d2d/backdrop.rs`), while `Backdrop::Blur` remains clean,
  smooth, grain-free blur. `Backdrop::Wallpaper` (displayed as **Mica**)
  paints a 1/4-scale Gaussian-blurred slice of the monitor wallpaper
  (`win32/wallpaper.rs`, `render/wallpaper.rs`) with luminosity stabilization
  and the space's tint, falling back to solid tint when Windows' Transparency
  effects are off. The painter prepares Mica before opening the composition
  surface. A wallpaper query can dispatch another space's paint, and the
  shared composition device allows only one active draw at a time.
- Enums serialize snake_case. Old spellings still load: `Backdrop::Blur`
  accepts `"mica"`, `corner_radius` reads `corners = "round" | "small" |
  "square"` ("round" and unknown strings load as 8 px, `corner::WINDOWS`), and
  `preset` reads `match_explorer = true|false`.

### Animations (`animation.rs`)

What each kind of moment plays (ROADMAP D12), as data. `EFFECTS` and `KINDS`
are the two tables: an effect's row names the options it uses, where
"Automatic" sends it, and its pace (`Pace`: duration stretch and progress
`Curve`), and a kind's row the effects (`Offers`) and options
it offers, the kind it may follow ("Same as startup"), and whether it has
the startup controls. The platform turns an edge into a `Side`, with
Automatic decided, through `Play::side`. `Animations` holds one
`AnimationSettings` per kind in `WindowSettings`; `resolve(kind)` follows
"same as" to an effect, and `clamped` replaces an effect a kind does not
offer, or one from a newer version, with the kind's default.

### Typography and language (`typography.rs`, `text.rs`)

`Typography` is the type scale: one `Font` (family, size at 96 DPI, weight)
per `Role` (Body, Heading 1-3, Caption, and the spaces' own roles), with
defaults in `Font::default_for` and clamping in `Font::clamped`. A family of
`""` means Windows' message font. The platform turns a role into an `HFONT`
for GDI and an `IDWriteTextFormat` for Direct2D, so one table drives the
settings window, the debug window, dialogs, and space text. The current table
lives in `win32/typography.rs`; `Ui::set_typography` replaces it, rebuilds
the cached DirectWrite formats while keeping the Direct2D factory
(`d2d::rebuild_text_formats` says why), repaints the spaces, and restyles an
open debug window in place. A settings window open at the time keeps the fonts it was
built with until it is reopened.

The saved scale is `Config::typography`, which holds only the spaces' roles
(`Role::SPACES`): Plinth's own windows and dialogs keep their defaults, so
nothing loads or saves theirs (D26). The Debug window's typography box
can override it for the session (`DebugTools::typography`): its picks are a
draft until "Apply fonts", so browsing a list of families rebuilds nothing,
and "Reset to saved fonts" drops the override. `font_choices.rs` holds the
option lists a family, size, and weight choice shows, for the Debug box and
the settings window's Fonts page alike; a size or family that no preset
lists is offered in its place, so the settings window refreshes a
drop-down's list when it changes, not only its selection. `App::typography`
(`app/fonts.rs`) says which scale is in force.
`App::sync_typography` hands it to the platform at startup and after every
change, and skips an unchanged scale, because each hand-off rebuilds every
DirectWrite format.

A space's text is as large on its monitor as Explorer's. `ItemMetrics::text_dpi`
(the space's monitor, or the desktop layer's) reaches the painter with the
scene, and `Graphics::text_at` keeps one `TextFormats` set per DPI, so spaces
on monitors of different scale each keep their own. A label line's height
follows it (`ItemMetrics::label_line_height`), so the layout, the hit tests,
and the painter agree; the icon size leaves it alone, as it does Explorer's.
An item's check box follows the monitor alone the same way
(`ItemMetrics::on_display`), and `CheckBoxAnchor` says where an icon cell puts
it (ROADMAP D28).

`text::Key` is a user-visible message and `text::lookup(language, key)` its
only reader; `Language` is English or a pseudo-localization that accents and
frames each string, which the Debug window can switch to. This is the seam
ROADMAP D20's Fluent catalogs fill; call sites name a key, never a sentence.

## 5. Configuration (`plinth-config`)

`Config { version, desktop, theme, window }` and `WindowSettings`, the
non-look settings, are in `schema.rs`, with each field documented and its
default in `Default`.

- A missing `version` key reads as 0. `Config::migrate`
  upgrades version 0/1 files: it resets the theme (v1 colors were opaque and
  tuned for the old color-keyed overlay), clears each space's v1 overrides
  (`clear_legacy_overrides`: opacity, which was a fill alpha, tint, text, and
  icon size), and re-runs `position_items`, because v1 stored absolute item
  positions. Every load also clamps the global theme (`Theme::clamped`), the
  grid (`GridSpec::clamped`, every length and count), the new-space size
  (`WindowSettings::clamped`), and every space's look (`SpaceLook::clamped`),
  so a hand-edited out-of-range value loads within bounds.
- `WindowSettings`, `GridSpec`, `Theme`, `SpaceLook`, and `DesktopLayer` use
  struct-level `#[serde(default)]`, and `Item.kind`, `position`, `size`,
  `modified`, `compressed`, and `encrypted` default, so a partial table fills
  in defaults instead of failing the file. Unknown keys (for example the
  removed `background_alpha`) are ignored.
- A space saves its `source`; a lens's items are omitted because they are a
  live view of its folder (`Space`'s `Serialize`). On load `Config::migrate`
  drops any items a hand-edited file listed under a lens, and the next
  `SyncLens` fills them again.
- `ConfigStore` resolves its paths through `directories::ProjectDirs`
  (`%APPDATA%\Plinth\Plinth\config\plinth.toml`) or takes an explicit
  path. `storage_dir()`, where a normal space's shortcuts live, is
  `%LOCALAPPDATA%\Plinth\Plinth\data\storage`, or a `storage` folder
  beside an explicit config file, so scratch configs never touch real
  storage. A scratch config writes no per-user registry entries either: the
  desktop verbs and the Run value are left as the installed build set them.
  `save` writes a sibling `*.toml.tmp`, flushes it to disk, and
  renames it, so a crash or a power cut never truncates the config.
- `icons_dir()`, the cache of downloaded icon sets (`icons.rs`,
  `IconStore`, D16), is `%LOCALAPPDATA%\Plinth\Plinth\data\icons`, or
  an `icons` folder beside an explicit config. One file per set and
  revision. The cache is trusted once written: only the download is
  verified, and a cached file that does not parse is deleted so the next
  need fetches it again.
- Packs (`pack.rs`, D46) are the files a user shares. Every kind starts
  with a `PackHeader` (`format`, `name`, optional `author`), flattened into
  its file type, and is one `PackKind` row: its folder, extension, and size
  limit. A file over its limit is refused before it is parsed, a long `name`
  or `author` is cut to 100 characters, a newer `format` loads with a
  warning, and saves share the config's atomic temp-write-and-rename.
  `pack::list` reads only headers, sorted by name, and skips a file that does
  not read. `pack_dir(kind)` is a folder beside the config
  (`%APPDATA%\Plinth\Plinth\config\themes` and `backups`, or beside `--config`),
  and `ConfigStore::ensure_pack_dir` creates it on demand when pack dialogs
  open.
- `ThemeFile` (`theme_file.rs`, F-58, D55) is the shared-look pack: the header,
  a `[look]` table holding a `SpaceLook` (including `title_height` and optional
  per-space `typography`), and optional `animations` and `ThemeDefaults`
  applied on All spaces. Missing fields default, out-of-range values clamp on
  load, and unknown keys are ignored. Settings prepends `ThemeFile::builtins()`
  ahead of user theme files, uses single-select file dialogs starting in
  `pack_dir(PackKind::Theme)` to save and load packs (refreshing the open
  Theme list after saving), and `--verb apply-theme` accepts built-in names,
  user theme names or file stems in `pack_dir(PackKind::Theme)`, or file paths
  through `ThemeFile::resolve_in` (alongside `ThemeFile::resolve`). A word this
  build does not know in an enum field, in a theme file or the config, loads
  as that field's default through `plinth_core::lenient::known_or_default`, so a
  file from a newer build still opens; a value of the wrong type still fails
  the file.
- `SettingsBackup` (`settings_backup.rs`, F-99, D50) is the settings pack:
  the header and the config's settings tables, with the grid
  (`desktop.layout`) as `[layout]`, and never a space. It leaves out the
  state a machine keeps for itself (`last_update_check`,
  `skipped_version`): `new` clears them, `load` drops any a file holds, and
  `apply_to` keeps the config's own. `load` clamps by passing the backup
  through `Config::migrate`, so a backup loads within the same bounds the
  config does. Backup & reset exports what the
  window shows (`settings::backup_to_export`, hotkeys as typed). Import and
  Reset to defaults stage a backup as edits (`settings::stage_backup`): the
  spaces preview it, a hotkey waits in its typed text for Apply to
  register it, and Cancel puts back the settings and the recent colors the
  window opened with. Apply then asks before a staged restore turns Start
  with Windows or Take over the desktop on or off (No keeps them and
  applies the rest), and copies the saved config to
  `plinth.toml.<import|reset>-<millis>.bak` (`ConfigStore::backup`); if
  that copy fails, or if saving the updated configuration fails, it rolls
  hotkeys back and applies nothing. Ordinary saves and shutdown flushes swap
  in the session's committed global settings (`Session::swap_global`) so
  staged previews never reach disk or taint the `.bak` copy while file drops
  and committed machine state still persist, and explicit export still writes
  the displayed draft. The `import-settings` verb runs the
  same staging and Apply on a session no window shows
  (`App::apply_without_window`), keeping Start with Windows and Take over
  the desktop, so nothing asks, and reverting and alerting if backup,
  registration, or saving fails; with the window open it is staged there
  instead. `export-settings` replaces its file without asking.
- `typography` is the type scale (section 4), outside `theme` because a
  space's look copies the whole `Theme` and fonts are global. It saves only
  the roles that differ from their defaults, as `[typography.<role>]`
  tables keyed by `Role::key`; a missing part keeps the role's default, and
  an unknown role or unreadable font is skipped, so a role left alone
  follows a later build's default.
- `window.icon_downloads` (D16) is `Ask` by default: the app reads a set
  from the cache first, and only `Allowed` downloads a missing one (the
  signed file). `Ask` queues one question for the next space menu, tray
  interaction or explicit icon action. Only choosing Download opts in.
  Applying a new preference drops an outstanding question.
  `Declined` never downloads. `window.new_space_icon` is `Automatic` (match
  the title) or `None`, and is what the New space path passes to
  `CreateSpace`. Starter spaces have no title icons, so welcome never asks
  for downloads. Space icons’ "Suggest icons" gives every space with no icon the
  default set's match for its title, as a saved name, in one undo entry; it
  asks once, and a set that is still missing goes through the same consent
  and download before the suggestion runs.
- `ConfigStore::load_profile` returns `None` only for a missing file.
  `Config::fresh_install` supplies the new look only then. Keeping it separate
  from `Default` protects old profiles and packs with omitted fields.
  A file that exists
  but cannot be read (another program holds it open, or a roaming profile has
  not synced it) is tried for about a second, then is an error, and the file
  is never touched. An unparsable file is copied to
  `plinth.toml.unreadable-<millis>.bak` before falling back to defaults,
  because saving defaults would replace the layout. A file from a newer
  version needs a `*.newer-<millis>.bak` copy before loading because saving
  would drop unknown fields. `--reset` copies the file to `*.reset-<millis>.bak`.
  If any of these backups fails, startup stops.
- `window.start_with_windows` is applied through
  `plinth_platform::set_start_with_windows` (`win32/autostart.rs`), which
  writes or deletes the value `Plinth` under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (the quoted
  `current_exe()` path). The app writes it on Apply when the value changed and
  once at startup when enabled, so the path follows a moved install; a failure
  is logged at `warn` and never blocks Apply. The uninstaller removes it
  (`packaging/nsis/installer.nsi`).
- `window.take_over_desktop` (M2, ROADMAP D7-D9) hides Explorer's
  desktop icons and draws the loose items on Plinth's own layer. New
  configs and files without the key enable it. A saved `false` keeps it off
  unless the hidden `--takeover` flag forces it on. A clean exit
  and every startup restore the icons, and `TaskbarCreated`, sleep resume
  (`WM_POWERBROADCAST`), and a 5-second health timer re-hide them after
  Explorer restarts or wakes. The `plinth-watchdog` helper restores them
  after a crash (section 6). Apply turns it on or off at once.

## 6. Platform layer (`plinth-platform`)

### Module map

Crate root (`src/`): `lib.rs` (re-exports; every module is private, so the
app imports only from here), `input.rs` (`Event`, `SpaceEvent`,
`SettingsEvent`, `TrayEvent`, `NavKey`, `SelectionKey`, `ClipboardAction`,
`ZoomAction`, and the scripting `Verb` with its `VERBS` table), `ui.rs` (`MenuEntry`, `SettingsForm` and its parts,
`CursorShape`), `edit.rs` (`TextEdit`), and `error.rs` (`PlatformError`).
`render/`: `mod.rs` (`Icon`, `ItemMetrics`, check-box geometry), `scene.rs`
(`SpaceScene`, `SpaceStyle`, `FilterBarVisual`, `FoldButton`), `zoom_bar.rs` (`ZoomBar`, the zoom pop-up's
pure layout and hit test), `glyph.rs` (an icon-set glyph as an SVG
document), and `d2d/` (the painters, including the glyph rasterizer).
Everything with `unsafe` is under `win32/`:

| Area | Modules |
|------|---------|
| Runtime and controller | `runtime`, `controller`, `tray`, `console`, `hotkey`, `outside_click`, `desktop_watch`, `verb_signal` (a `Verb` between processes) |
| Windows | `window_class` and `window_state` (class registration and `GWLP_USERDATA` state; every window class uses both), `space_window`, `dwm`, `screen_capture`, `composition`, `drag_ghost`, `info_tip`, `menu`, `settings_window`, `icon_picker`, `debug_window`, `color_picker`, `dark_mode`, `dialog`, `dialog_controls`, `message_dialog`, `app_picker`, `app_catalog`, `shortcut_dialog`, `zoom_bar` |
| Input | `keyboard` (the low-level hook), `key_modes` (what the hook is on for), `hook_thread` (the thread both hooks run on), `drop_target`, `drop_plan` (what a drop does), `drop_formats` |
| Shell | `desktop_items`, `icons`, `glyphs`, `shell_items`, `shell_view`, `shell_selection`, `display_settings`, `clipboard`, `file_op`, `drag_image`, `folder_watch`, `shortcuts` |
| Desktop takeover | `desktop_shell`, `desktop_icons`, `watchdog`, `desktop_entry` |
| System | `system`, `dpi`, `autostart`, `file_move` (a move that never replaces a file) |

### Message, timer, and id tables

Ids that other code, docs, or another process cite are never renumbered. A
new one takes the highest value in use plus one; no doc keeps a "next free"
value, because the code shows it. Each list has a uniqueness test or an
exhaustive match:

| Ids | Where | Guard |
|-----|-------|-------|
| `WM_APP + n` messages to the controller (and `FRAME` to space windows) | `win32/messages.rs` (each says who posts it; `SHOW_SPACES`, `NEW_SPACE`, and `OPEN_SETTINGS` cross processes; `TaskbarCreated` is a registered message outside the range) | the `ALL` list in its tests |
| App timers | `enum Timer` in `plinth-app/src/app.rs`, delivered as `Event::Timer` and set through `App::set_timer` / `clear_timer`; each delay is a constant in the module that starts it | `Timer::ALL` and the exhaustive `App::on_timer` |
| Menu ids | `enum MenuId` in `plinth-app/src/app.rs`, below `0x8000` (`shell_items::SHELL_FIRST_ID`, where the shell's item-menu ids start); a chosen id becomes a `MenuId` through `MenuId::from_id` | `menu_ids_round_trip` and `menu_ids_stay_below_the_shell_range` |
| Settings field ids | `settings/ids.rs`'s `mod field` | `field_ids_are_unique` |

Page indices (`mod page`) are build positions, so a new page goes at the
end; `settings::listed_pages` says which pages a scope lists.

### Events

`Event` (`input.rs`) is everything the app hears, with `SpaceEvent` (a space
or the desktop layer) and `SettingsEvent` (the settings window) nested in
it; each variant is documented there. A new input source adds a variant and
one arm in `App::on_event`, whose match is exhaustive.

### Runtime (`win32/runtime/`)

- `run(RunOptions, Box<dyn EventHandler>)` initializes OLE (single-threaded
  apartment) and common controls, finds the desktop host for the placement,
  creates the controller window, adds the tray icon, installs the console
  handler, delivers `Event::Started`, and pumps messages until quit, routing
  `IsDialogMessageW` to the settings window for Tab/Enter/Escape. Release
  builds are GUI-subsystem (`#![windows_subsystem = "windows"]` on both
  binaries), so the installed app never shows a console; debug builds keep it
  so `-v` logging and Ctrl+C work.
- `EventHandler::on_event(Event, &mut Ui)` is the app's single entry point for
  every window. `Ui` creates and destroys space windows, pushes rects, scenes,
  and styles, shows and hides spaces, shows popup menus and confirmation
  boxes, opens, updates, and closes the settings window, registers hotkeys,
  arms and cancels timers, sets the tray tooltip, and quits.
- Re-entrancy: the handler is moved out of the thread-local runtime while it
  runs. Win32 calls it makes (SetWindowPos, DestroyWindow, TrackPopupMenu,
  the color picker, MessageBox) re-enter window procedures; events raised
  then are queued and delivered by the outermost `dispatch`. Runtime state is
  borrowed only in short sections (`with_runtime`) that never call into Win32.
- Process-wide state: every `static` or `thread_local!` that holds state is
  marked `// Process state:` with what it holds, why it cannot be passed, and
  who clears it; `rg -n "Process state:"` lists them.

### Controller (`win32/controller.rs`, `win32/tray.rs`, `win32/console.rs`)

- The controller is a hidden top-level window because a message-only window
  would miss broadcasts such as `TaskbarCreated` (its module doc). Every
  process-wide input source lands here; `outside_click.rs` explains why
  outside presses need a hook at all, and `tray.rs` owns the icon.
- Exit and the update install leave through one path (`App::exit` →
  `Ui::quit_after`), so the teardown and the takeover restore wait for the
  spaces' Startup Out. A second Exit, a console close, and `WM_ENDSESSION`
  converge on one `CloseRequested`. `console.rs` bounds its wait because
  Windows ends the process soon after a console close handler returns.
- The desktop entries and their flags are one re-launch path
  (`desktop_entry.rs`): New space, Plinth Settings, and Show spaces (only
  while hidden) each find the running instance by class and hand it the
  request, else the new process starts and does it.
- `--show`, `--new-space`, `--settings`, and `--verb` hand the running
  instance a verb (`Verb`, ROADMAP D46) as `WM_COPYDATA` (`verb_signal.rs`).
  The controller answers the sender before the app acts on the verb, so a
  sender never waits on a window or a question the verb opens. An older
  launch's `SHOW_SPACES`, `NEW_SPACE`, and `OPEN_SETTINGS` become the same
  `Event::Verb`.
- The tray, settings, and debug windows take their icons from the embedded
  resource (`app_icon`); each window owns its big and small sizes, and the
  debug window's copy carries its badge. `SEASONAL_ICONS`
  (`plinth-core/src/app_icon.rs`) selects the active `AppIcon` from the local
  calendar date at startup and swaps live via `Ui::set_app_icon` across
  midnight and on `WM_TIMECHANGE`.

### Space windows (`win32/space_window/`, `win32/dwm.rs`)

- **The desktop layer** (`Ui::create_desktop_layer`,
  `set_desktop_layer_rect` / `set_desktop_layer_scene`, `destroy_desktop_layer`) reuses this
  window with a `chrome: false` style. It spans the
  virtual desktop (`system::virtual_desktop_rect`) and is a `WS_CHILD` of the
  host when one is in use, else top-level and anchored directly above the
  desktop shell window (`desktop_shell::icon_host`), behind the spaces. Top-level
  spaces and their shadows sit directly above the layer (or directly above
  `desktop_shell::icon_host` when takeover is off).
  When both pinned to `HWND_BOTTOM`, an outside z-order change could leave a
  space under the full-screen layer, or leave both buried under the desktop
  window raised by `Win+D`. `desktop_watch` watches foreground, minimize,
  desktop-switch, and Explorer desktop-thread reorder/show events with
  `SetWinEventHook` to re-anchor the pinned stack directly above the desktop
  shell window, listens for `WM_POWERBROADCAST` resume broadcasts
  (`desktop_watch::on_power_resume`) to re-anchor spaces, shadows, and the
  layer and re-hide Explorer's icons on wake, and pre-empts `Win+D` via raw
  keyboard input. The shield keeps the pinned spaces, shadows and desktop
  layer below taskbars and above Explorer. The taskbar button can raise
  the desktop before the foreground event, so both routes allow 120 ms
  for focus to catch up. Losing the shell releases the shield.
  `restack_guard` is a circuit breaker on those reactions. Each one runs
  through `restack_guard::react`, which counts the z-order batches it applies
  (`RestackLimiter` in `plinth-core/src/restack.rs` holds the limits). A
  program that keeps reordering windows, seen with a borderless fullscreen
  game around Show Desktop, would otherwise make every reaction move the
  spaces again and they would flicker. Past the limit, reactions stop for the
  pause, the shield is released, and the app gets `Event::RestackPaused`. It
  shows one tray notification per session (`Ui::notify`, a balloon that
  never takes focus and respects quiet time). Plinth's own restacks, such as
  showing a space, are neither counted nor paused.
  `dwm::exclude_from_peek` sets
  `DWMWA_EXCLUDED_FROM_PEEK` on spaces, shadows, and animation overlays,
  `dwm::disable_transitions` sets `DWMWA_TRANSITIONS_FORCEDISABLED` on spaces
  and shadows, and `shell_selection::on_desktop_click` preserves a raised
  desktop foreground. `screen_capture::set_excluded` gives a space and its
  shadow its scene's `exclude_capture` (`WDA_EXCLUDEFROMCAPTURE`, D34) on
  every scene, even one an animation holds back, and a new shadow or
  animation overlay copies its space's setting (`screen_capture::follow`). A
  desktop-hosted space is a child window, which Windows will not exclude, and
  Windows 10 before version 2004 has no exclusion. The
  app draws the loose items on it (`scene::desktop_layer_scene`, from
  `DesktopLayer`) while `App::layer_active` holds: takeover is on
  (`take_over_desktop` or `--takeover`), or `--takeover-layer` is set. For the
  development view with Explorer's icons underneath, disable takeover and
  use `--takeover-layer`. The layer is created visible
  (`layer_visible` in `Runtime`) and, by design (ROADMAP D9), stays visible
  when `set_visible(false)` hides spaces alone. During Quick-hide (D35),
  `HideMode::QuickHide` calls `Ui::set_spaces_visible` with the `never_hide`
  space ids in `keep_visible` and, unless
  `WindowSettings::keep_loose_icons_visible` is on, hides loose desktop icons
  too (`Ui::set_desktop_layer_visible(false)` when takeover is on, or
  `hide_desktop_icons` with `arm_watchdog` armed when takeover is off). Peek
  (`App::toggle_peek`) temporarily shows hidden spaces without restoring
  Quick-hidden desktop icons.
  - Item interaction is shared, not duplicated (ROADMAP D7): hit-testing,
    selection, hover, rubber-band, drag, drop, info tips, and the scene build
    take a `Surface` (`Space(id)` or `Desktop`), and the `surface_*`
    accessors in `app/hit.rs` resolve a surface's items, rect, layout,
    palette, and cells. New item behavior takes a `Surface` and uses them. The
    layer window's event id is 0 (`DESKTOP_LAYER_ID` in `app.rs`); real
    spaces start at 1.
  - On the layer, a click selects and opens loose items, the wheel is ignored,
    and dragging a loose item repositions it
    (`Command::SetDesktopItemPosition`); dragging it over a space starts the
    normal shell drag, so dropping it there adds it as any drop does (a
    shortcut file moves in, anything else gets a shortcut and stays) and the
    layer reconciles from the shell. Space-only gestures (resize,
    move, fold, scroll, inline rename, delete, clipboard paste) stay keyed
    on a space; a loose item's menu is Explorer's alone, an empty spot gets
    the desktop menu (section 8), and Delete does
    nothing on the layer. A drop on the layer opens a new space at the drop
    point and drops into it (`App::drop_onto`; ROADMAP D7, amended
    2026-10-17); a drop that adds nothing closes that space again.
- **Tab groups** (D45) keep one window per member, and only the shown
  tab's is on screen. The runtime holds the hidden tabs (`Ui::hide_tab`,
  `Ui::show_tab`); `set_spaces_visible`, `show_space`, and Peek pass them
  over, so they stay hidden whatever shows the spaces. `App::sync_groups`
  (`app/tab_groups.rs`) brings the windows in line after each repaint of a
  command, an undo, and a window sync. A switch shows the new tab in the
  old one's z-order slot (`zorder::place_above`) before hiding the old, both
  at once; a tab that hides ends any rename, focused filter bar, or
  selection in it. `Desktop::space_at` never finds a hidden tab.
- Everything else about a space window lives where it happens: `dwm.rs` owns
  the material, corners, and border; `composition.rs` the visual tree and
  the startup choice; `win32/wallpaper.rs` the shared 1/4-scale blurred
  monitor wallpaper cache; `space_animation.rs` and `frame_clock.rs` the frames;
  `space_window/highlight.rs` the settings highlight's fade;
  `space_window/mod.rs` the backing and resizing, `space_window/paint.rs`
  the paint, and `space_window/mouse.rs` the mouse modifiers and capture
  guard; and
  `shadow_window.rs` / `render/shadow.rs` the shadow. ROADMAP D12 and D15
  give the decisions.

### Drops (`win32/drop_target.rs`, `win32/drop_plan.rs`)

- Every space and the desktop layer is an OLE `IDropTarget` (`register` /
  `revoke` around the window's life), so a drop chooses its effect and the
  shell draws the move, copy, or link cursor. `drag_kind` reads what a drag
  carries; the pure `drop_plan`, `plan_effect`, and `right_drop_*` functions
  in `drop_plan.rs` decide what a drop does and what the source is told; the
  window only raises `FilesDropped` or `ShellItemsDropped`.
- A normal space holds shortcuts (ROADMAP D3). A plain drop moves shortcut
  files (`.lnk`, `.url`) into the store and makes a shortcut to anything
  else, which stays where it was; Shift keeps every original; a right drop
  offers Move here and Create shortcuts here. A lens's folder takes the files
  themselves, refuses Shift, and keeps the whole right-drop menu. The source
  is told `MOVE` only when every file it offered is taken, because a source
  that deletes after a move would otherwise lose a file that stayed.
- A drop's destination comes from the app through the scene
  (`SpaceScene::drop_into`), so a lens receives a folder and a space its own
  list. The app owns what a drop becomes: `App::add_to_space` moves an item
  Plinth already lists whatever the keys, moves a shortcut file into the
  store (copying one in a lens's folder or one that cannot move), and hands
  everything else, like a dropped shell item, to `App::create_shortcuts`.
  Every file Plinth moves is announced with `notify_moved`
  (`win32/desktop_items.rs`), so open shell views follow.

### Drag out and the drag image

- A drag that leaves a space is the shell's (`shell_items::drag_out`), and
  the drop target performs the whole transfer; the app only prunes an item
  whose file is gone. The picture is built once by the app
  (`scene::drag_scene`, `DragImage::of_selection`) and shown two ways: the
  in-space ghost window while rearranging, and the shell's drag-image manager
  once the pointer leaves. A right drag goes straight to the shell, so the
  app builds the same image for it first (`App::drag_image_of`).

### Selection, display matching, keys, and clipboard

- **Clicking a space acts like clicking the desktop**
  (`win32/shell_selection.rs`, `Ui::on_desktop_click`): the shell's desktop
  window is focused and its icon selection cleared; a selection in an Explorer
  window is left alone. The shell view is cached and released before
  `OleUninitialize` (`win32/shell_view.rs`).
- **Explorer display settings** (`win32/display_settings.rs`) are read into
  `ShellDisplay` from the desktop's `IShellView` and `SHGetSetSettings`
  (including `icons_only` via `SSF_ICONSONLY`), then
  re-read at startup, on `Event::SystemThemeChanged`, and on every space
  click; a change repaints every space. Under `Theme::match_explorer()`, the
  app overlays them: icon size and spacing drive the grid, the jumbo icon
  fetch, and the per-monitor scale, while `CheckBoxMode` drives the check
  boxes and the shell's options drive labels, colors, overlays, and display
  names.
- **Inline rename** (`edit.rs`, `win32/keyboard.rs`): the app owns a pure
  `TextEdit` and the painter draws the field. In an icon cell the box spans
  the label, as Explorer's does, with the name centered in it; a row's box
  hugs its text, and the title bar's keeps a small even margin around it. A
  `WH_KEYBOARD_LL` hook turns
  keys into `Event::EditKey` because spaces never receive `WM_CHAR`, and reads
  modifiers live because `GetKeyboardState` is frozen. F2 renames the focused
  item, or the title with no item selected; a slow second click starts an item
  rename. An item rename goes through `IFileOperation::RenameItem` and
  `Command::RenameItem`; the desktop layer re-syncs and keeps it selected.
  Undoing a lens item's rename also tells the watch the path it now has, so
  the next listing keeps its id and selection.
- **Other keys**: `Ui::watch_selection_keys` watches outside a rename, and
  `ENGINEERING.md`'s Keys table owns which key needs which flag. The watch
  runs only while the desktop has the foreground, so another app keeps
  Ctrl+C/V. New keys join the `SELECTION_KEY` message or get their own when
  they carry data.
- **The hook thread** (`win32/hook_thread.rs`): the keyboard hook and the
  outside-press hook run on a thread that only waits for messages, so a
  stall on the UI thread cannot make Windows drop them. The UI thread says
  which hooks it wants and never waits for that thread; a hook procedure
  reads atomics and posts to the controller. The module doc has the why.
- **Clipboard** (`win32/clipboard.rs`, `win32/file_op.rs`): Ctrl+C/X write a
  `CF_HDROP` and "Preferred DropEffect" (`MOVE` for cut); cut items are drawn
  ghosted. Ctrl+V on a normal space goes through the drop path
  (`App::add_to_space`) and moves no file (ROADMAP D3): a cut moves listed
  items between spaces, every other file gets a shortcut (a shortcut file is
  copied), and a copy links to a listed item's file too; what was pasted is
  selected. On a lens the files move or copy into its folder through
  `IFileOperation`. Clipboard changes clear stale ghosting and prune files a
  paste elsewhere moved away; a failed read keeps the ghost.
- **Delete** sends the selection to the Recycle Bin through
  `IFileOperation::DeleteItem` without a prompt; Shift+Delete passes
  `permanent`. Items whose files are gone are dropped, and `restore_recycled`
  finds the newest matching Recycle Bin entry and restores it with the shell's
  `"undelete"` verb.
- **The shell's own window** (`win32/file_op.rs`): while a transfer, delete,
  rename, or restore runs, `RaiseOperationWindows` makes the shell's progress
  or conflict window topmost once it shows. Plinth never holds the
  foreground, so the shell would otherwise open it behind the foreground app,
  and a prompt nobody sees looks like a frozen Plinth. The shell runs that
  window on its own thread and keeps it hidden through a quick operation, so
  the guard looks at this process's top-level windows and leaves a hidden one
  alone.

### Rendering (`render/scene.rs`, `render/d2d/`)

- `SpaceScene` and `SpaceStyle` are the contract between app and renderer.
  `render/scene.rs` documents both field by field: a scene carries everything
  a space draws, and a style only the window-level attributes. Scenes are
  pushed only on change, and the window stores its `PreparedScene`, so a
  repaint allocates nothing.
- `Icon` is an owned bitmap shared by a never-reused id. `d2d/` holds the
  painters, their per-target caches, and the shared Direct2D and DirectWrite
  factories; canvas, text, glyph, and title-bar details belong to the module
  that owns them (`d2d/item.rs` uses `fit_icon_rect` to preserve non-square
  thumbnail aspect ratios centered horizontally and bottom-aligned in grid
  cells or centered in Tiles, drawing a subtle 1 px translucent border on
  opaque thumbnails without allocating). A lost device is replaced once and every space repaints
  (`runtime::invalidate_spaces`).
- A masked scene (D34) draws through `d2d/privacy.rs`. Before a paint's draw
  begins, each item icon without a masked picture gets one: blurred with
  Direct2D's Gaussian blur on a target compatible with the window's, or
  pixelated on the CPU (`render/privacy.rs`) where that target cannot run an
  effect. The painter keeps the pictures beside its icon cache and drops them
  with the device, so a masked paint never draws an icon itself and
  allocates nothing. Labels, Details cells, tile lines, group headers, the
  title, and tab names go through `draw_name`, which draws the words of a
  part the scene's `Masking` hides as one rounded bar each, where the text
  format would set them and sized from its font rather than measured. The
  Magic lamp's snapshot blurs the same way.
- Animations are pure frame math in `render/`; the window applies each frame,
  and an effect that draws past the window gets an overlay
  (`win32/overlay.rs`). An effect's row may stretch the chosen duration, which
  the app applies when it makes the `Play`. A frame rewrites only what its
  progress changed: Burn fills and uploads the field rows its front crossed
  and draws only the band of cells it marks. Burn's cells, its flames'
  margins, and the flames themselves scale with the window's DPI, so the
  effect looks the same on a 150 % display, only bigger. `TASKS.md` section T
  has the recipe.
- The zoom pop-up is its own topmost, never-activated window using the space
  material; `win32/zoom_bar.rs` and `render/zoom_bar.rs` own it. When a space is
  zoomed, it shows an elided title row above the readout (percentage or view
  name) and centers above the target space's rect (falling back below/inside
  and clamped to that monitor's work area); desktop zoom shows the compact
  top-center percentage bar.

### Native UI (`ui.rs`, `win32/menu.rs`, `win32/settings_window/`)

The menus, the settings form, the color picker, the dialogs, and dark mode
are described in their module docs (`win32/menu.rs`, `win32/settings_window/`,
`win32/color_picker/`, `win32/dialog.rs`, `win32/dialog_controls.rs`,
`win32/message_dialog.rs`, `win32/app_picker.rs`, `win32/app_catalog.rs`,
`win32/shortcut_dialog.rs`, `win32/info_tip.rs`, `win32/dark_mode.rs`) and
in `ui.rs`. What spans them:

- **Panes.** The platform knows nothing about spaces: the app fills the
  scopes and categories panes, maps an index back to its meaning, and answers
  each event with a new form. The page shape never changes: every page is
  always built, and the app picks which ones the categories pane lists. A
  page switch is the exception: the window shows the page itself, painting
  the swap once without intermediate redraws (`commands::show_page`), and the app only
  records it, rebuilding the form only to make up an Items preview refresh
  it skipped while that page was hidden (`refresh_owed`). Each switch logs
  its time at debug level ("settings: switched page").
- **Cards.** Each page groups its fields on cards, one per heading
  (`settings_cards::card_plan`, D26). A note right after a field is that
  field's grey description; the platform draws each card's rounded fill and
  the hairlines between its rows, so a page's grouping is read from the
  `Heading` fields it already had.
- **Scrolling.** Every page area is as tall as the tallest page unless the
  monitor's work area is shorter (`page_scroll::view_height`), so the
  command bar stays on screen; a taller page shows a scroll bar and is
  widened by it. A page scrolls with `ScrollWindowEx(SW_SCROLLCHILDREN)`, so
  its controls keep their layout coordinates, and `cards::erase_page` draws
  the cards at the page's offset (`settings_window/scroll.rs`). A page newly
  shown starts at its top. Tab and Shift+Tab bring the newly focused control
  into view (`PageScroll::reveal`), and PageUp, PageDown, Home, and End scroll
  it from the message loop, except while a drop-down, text box, or slider has
  the focus. In Settings and Debug, each wheel notch over a closed drop-down
  steps its selection by one. An open list scrolls itself. Sliders pass the
  wheel to the page (`win32/wheel_to_page.rs`).
- **Modal windows.** The color picker, the installed-apps picker, the icon
  picker, the custom shortcut dialog, and `message_dialog` (`Ui::confirm`,
  `Ui::alert`, `Ui::choose`, standalone `alert`, and the Debug window's log-save
  warning) are owned by the settings window (or caller window) when visible,
  else the controller; each disables its owner and pumps every message while
  open. Modal dialogs share `dialog_controls` Fluent chrome (Mica caption,
  bottom command bar with primary actions left of `Cancel`, subtle rounded
  `Edit` frames, ListView frames, dark-mode disabled push buttons, and D2D
  Fluent checkboxes rendered by `d2d::render_checkbox`), while `info_tip` follows
  `Ui::set_ui_dark` (`InfoTip::set_dark`). Picked apps become `ShellItem`s
  through `shortcuts::shell_item`, the function drops use; the custom dialog's
  `CustomShortcut` is written by `shortcuts::create_custom_shortcut`.
- **Recent colors.** Every pick, from the settings window or a menu, goes
  through `runtime::pick_color`, which updates the runtime's recent colors
  and queues `Event::RecentColors` (queued, so the settings window's color
  branch still dispatches last). The app keeps them in
  `Config::recent_colors`, outside `window`, because a settings Cancel
  restores `window` wholesale.
- **Highlight.** Selecting a space in the scopes pane, or opening the window
  on one, highlights it on the desktop for about 1.2 s
  (`SpaceScene::highlight`, cleared by `Timer::Highlight`). The outline fades
  in over 150 ms and out over 250 ms rather than switching, which the
  platform plays (`render/highlight.rs`, `space_window/highlight.rs`), and
  switches while Windows' "Animation effects" is off, as `play_for` decides
  for animations. Selecting another space moves it; Cancel, OK, and closing
  the window clear it.
- **The app's form** (`settings/`): the scopes (`settings::Scope`) are
  Plinth itself, then All spaces, the look and defaults every space that is
  not customized follows, then every space indented, with an accent dot once
  it is customized. Each row shows its kind's glyph in the row's text color,
  or the space's own icon in its place. The header names the scope and the
  page (`SettingsNav::heading`); a space's shows its icon left of its name, or
  an outlined + for a space without one (`settings_window/header.rs`), and the
  other scopes have none. A title too long for the line scrolls
  (`settings_window/title.rs`) and shows in full in a tooltip. The app hands
  the icons over as `Session::glyphs`, filled before every form is built, and
  the window draws them through its own `GlyphCache` in its text color. The
  line under the header, the banner, says what the page applies to
  (`SettingsBanner`, one per categories entry, since the window switches pages
  itself). On appearance, Folding and Animations it says whether the space follows All
  spaces and holds the button that changes it; the header's "Delete space"
  gives way to that button (`SettingsNav::header_button`), so the two are
  never side by side.
  The pages are `settings::Page`, and the categories pane lists each scope's
  in groups (`settings/nav_groups.rs`, the one source for the pane and
  `listed_pages`): Plinth's without titles, All spaces' shared behavior,
  appearance and creation defaults, and a space's own pages before its look, a lens's
  starting with its Folder page. A scope that does not list the current page
  opens on its first one. A look page holds every setting of the thing it
  names (D26, amended 2026-11-30), so nothing about a border, say, is on two
  pages. A click on a group's title collapses or expands it, shown by its
  caret; the platform keeps which titles are collapsed for the window's life,
  across scope changes, and a page in a collapsed group shows with no rail row
  selected. The keyboard steps over titles and opens a collapsed group it
  moves into (`settings_window/nav.rs`).
  Search uses the same navigation groups to reach each available page once.
  It prefers the current scope, then shared settings, then the first compatible
  space or lens. Typing filters the form’s labels, headings and choices.
  Choosing a result selects the scope and page and reveals the field, even
  if the field is disabled. Escape in the search box clears a nonempty query.
  Fonts (`settings/fonts.rs`) has a card per text role of the spaces, edits
  writing `Config::typography` and previewed through `App::sync_typography`.
  A space's look pages show its values (from All spaces until customized),
  greyed until the banner's Customize button is pressed. Its View
  page (the view mode, the status bar, the extension choice, the thumbnail
  choice, and the sort
  rule, which preview through `SetSpaceView`, and Fit to contents) and its
  Items page are always enabled. The Items page's preview asks the icon
  worker for its first page of icons and draws generic ones for the rest, so
  opening it on a big lens never loads every icon on the UI thread.
  A lens's Folder page has its folder (or `UnavailableReason::message`), Open
  folder and Change folder…, its Title (what it shows and a custom title,
  and unavailable lenses also carry their cached stock icon into Settings'
  scopes pane and header via `ScopeIcon::Image` and `HeaderIcon::Image`),
  which preview through `SetLensTitle`), Show hidden files, which previews
  through `SetLensView`, "Show sync status" (enabled on OneDrive lenses to
  toggle inline `CloudStatus` glyphs outside Details, previewing through
  `SetLensView`), "Resize to fit when contents change", which waits for
  the folder's next change so Cancel has no size to put back, and its Filter: "Show only" and "Hide", each a
  `;`-separated list (`settings::pages::parse_patterns`), then "Modified" and
  "Show at most", dropdowns whose saved value shows as its own choice when it
  is not a preset (`settings::tables::values_with`). A filter edit
  is a `SetLensView` whose new rules the worker applies to its last listing,
  without reading the folder (`FieldEffect::Lens`); the field shows the text as typed
  (`Session::filter_texts`), so the form never rewrites it mid-edit. A
  lens whose filters leave no entry says "No items match the filter".
  Plinth's and All spaces' edits write `Config` directly; a space's edits
  become `SetSpaceLook` commands, the banner's button `CustomizeSpace`, and the theme
  page's reset becomes "Copy from All spaces". Cancel restores each space's
  `SpaceSnapshot` (its look, its view, a lens's folder view, and its title); a space menu edit
  made while the window is open goes into that snapshot, because the menu
  commits at once. The theme page also saves the selected look to a theme file
  and loads one from a file, both dialogs opening `pack_dir(PackKind::Theme)`
  (via `Ui::pick_save_path` and single-select `Ui::pick_file`), refreshing the
  open Theme dropdown right after a save; loading is a previewed edit that
  Cancel undoes, a load on a space customizes it, and a theme never changes
  `ui_mode`. Similarly, Backup & reset’s Export/Import settings dialogs open
  `pack_dir(PackKind::Settings)`. The `apply-theme` verb loads one on All
  spaces: in the window when it is open, else applied and saved at once
  (`App::apply_without_window`).
  These also commit at once, so Cancel does not undo them, and a note beside
  each says so:
  - a space's name and icon from the top line (D16): a double-click on the
    name edits it in place (Enter or the focus leaving keeps it, Esc drops
    it; the edit takes both keys from the dialog manager), and a
    double-click on the icon or its + opens the icon picker. The rename goes
    through `App::rename_space_to`, the desktop rename's own commit, and into
    the snapshot so Cancel keeps it;
  - the Folder page's "Change folder…", which writes the new path into the
    snapshot so Cancel keeps it;
  - the Items page's X deletes an item after a confirmation
    (`App::delete_space_item`: a stored file goes to the Recycle Bin, an item
    listed in place is only unlisted; ROADMAP D3), and its + offers the New
    shortcut choices (`App::offer_new_shortcut`);
  - a space header's "Delete space" button runs the same delete as the menu
    (with its confirmation), then falls back to All spaces;
  - the View page's "Fit to contents" button (grey unless `Space::can_fit`) runs the same action as the menu.
- **Dark mode.** The app calls `Ui::set_ui_dark` with `Theme.ui_mode`
  resolved against Windows on start, on `SystemThemeChanged`, and while the
  choice is edited. The spaces follow their own `mode`. The selection bar,
  marked dots, and picker ring take Windows' accent in the shade Windows'
  own settings use (`UiColors::for_system`, WinRT `UISettings`), and the
  default accent's shades when it cannot be read; an open settings window
  follows an accent change. The settings window, the debug window, and the
  dialogs theme their controls through one table,
  `dark_mode::theme_children`: only `DarkMode_Explorer` draws a dark
  scroll bar, so every window that scrolls takes it (a page, a list, a
  multi-line text box), and each drop-down's list, a window of its own, is
  themed through its combo box. A list view's column header takes
  `DarkMode_ItemsView`, and a subclass on the list view colors its titles,
  which the header draws black whatever its style.
- **The debug window** (`--debug`, ROADMAP D14; `win32/debug_window/`,
  `app/debug/`). Modeless and data-driven like settings: the app builds a
  `DebugPanel` from `DEBUG_CONTROLS` and pushes it only when a value
  changed (every second, `Timer::DebugRefresh`, and after each control).
  Every section is built at once as a page inside a scrolled pane, so an
  update never recreates controls. The console is a virtual list view over
  the platform's `ConsoleModel`; the app feeds it from `debug_log.rs`'s
  ring on `Timer::DebugLog`, a timer so a line logged while draining cannot
  feed itself. Its actions call the paths the menus, settings, and drops
  use, save nothing but the animation and shadow settings (D14, D15;
  `app/debug/animation_settings.rs` and `shadow_settings.rs`, through
  `settings::apply_animation_edit` and `apply_shadow_edit`), and
  ask first (`debug_confirm`) when destructive. A control can sit in a
  titled box (`DebugControl::group`), which the page draws as it erases,
  and a choice can be greyed rather than removed, so the panel keeps its
  shape (a shape change rebuilds the window). The
  only state it adds outside `DebugTools` is the session-only
  `AnimationTweak` and the takeover override in `LayerState`.

### Desktop shell, shell items, DPI, hotkeys

- `folder_watch/` is the one watcher: one worker on an I/O completion
  port serves every watch, lists the folder, and builds a lens's list, so
  the UI thread does no IO. Its module doc and the `FolderListing` variants
  own the debounce, the retries, the store refusal, and the D19 follow rule.
  The app watches the Desktop only while the layer is drawn and each lens's
  own folder while the lens exists (`App::sync_watches`); a browsed lens
  lists the subfolder it shows but keeps its handle on the lens's own
  folder, so that folder can still be renamed.
- A listing names the folder it read: a posted change can wait in the event
  queue while a key's watch moves, so a lens drops a stale one. The desktop
  layer re-reads the shell instead, and treats another folder as the Desktop
  having moved (`app/lens.rs`).
- `desktop_shell.rs` finds the host, `desktop_icons.rs` hides and restores
  Explorer's listviews, and `watchdog.rs` is the crash-safe half; each
  module doc owns its rules, and the takeover as a whole is D8's.
- `desktop_items.rs`, `icons.rs`, and `info_tip.rs` read the shell without
  blocking the UI thread; their module docs own the enumeration, the icon
  cache (`IconCache`, byte-bounded by `DEFAULT_MAX_BYTES`) and its
  two-phase workers (`win32/icons/`: `"plinth-icons"` serves icons and
  cached shell thumbnails ahead of `"plinth-thumbs"` generating uncached
  `IShellItemImageFactory` thumbnails without blocking), and `fact_jobs.rs` for the item
  facts it reads behind the icons), and the tracking tooltip.
- `shell_items.rs` is Explorer behavior for items: open, Properties, the
  item menu, and drag out, the last three for one item or a selection. Its
  module doc and `drag_out` own the foreground hand-off, the data object,
  and the image. Drag and drop is why the runtime uses `OleInitialize`.
- `dpi.rs` sets per-monitor v2 awareness and `system.rs` wraps the Windows
  queries; use them rather than reading the registry or metrics again.
- `hotkey.rs` parses and registers, and `settings::HOTKEY_BINDINGS` is the
  one table tying each binding to its action, field ids, label, and setting;
  its position is the registration index.

## 7. Runtime flow

1. `main` parses the CLI and initializes `tracing` (`-v` debug, `-vv` trace;
   `RUST_LOG` overrides both), then calls `bootstrap::run`. `--debug` adds a
   console layer (`debug_log.rs`) with its own level, and every build logs
   panics at error.
2. `bootstrap::run`: enables DPI awareness and resolves the settings store.
   With `--show`, `--new-space`, `--verb`, or `--settings`, it hands off to
   the running instance for that settings file and exits before loading
   anything; an instance that refuses a verb or does not answer ends the
   launch with an error, never with a second copy. A plain launch with the
   same settings file hands off too, as `--show`: it waits up to about 5
   seconds for the running instance's controller window, then exits rather
   than start a second copy. Each settings file is one instance,
   keyed by its path, so a scratch `--config` runs beside the real one; the
   key titles the controller window, so signals reach only the instance for
   that file. Otherwise it loads or creates
   `Config` (migrating older files; `--reset` backs up the old file and refuses
   to start if the backup fails; a load refuses to start, with an alert naming
   the file, rather than replace a file it could not read or back up), merges
   legacy per-space overrides into looks (saving if anything changed),
   and calls `plinth_platform::run`. On a plain first launch the native
   welcome dialog saves the choice before startup side effects. A saved
   empty desktop stays empty. The optional starter layout uses the shell's
   Downloads folder and the usual lens storage check. The Apps space keeps
   its size during startup reflow. The instance claim is
   released as soon as that returns, before an update's installer relaunches
   Plinth. Placement is
   `--placement` when given, else top-level. A `show` or `hide` verb at the
   head of the list (`--show` too) overrides `--hidden` and start-hidden.
3. On `Started`, the app sets the menu and settings dark mode, registers every
   binding in `HOTKEY_BINDINGS`, syncs the desktop "Show spaces" verb and the
   start-with-Windows Run value, reads Explorer's display options and the
   desktop items, applies takeover and start-hidden, creates one window per
   space with its style and scene, re-flows every space, asks the icon
   worker to read the normal spaces' files again (which refreshes their
   facts and prunes the items whose files are gone, a moment after the
   spaces appear), and does the verbs that could not hand off (a leading
   `show` or `hide` by starting shown or hidden).
4. Pointer events update selection and hover (re-pushing that space's scene),
   drag spaces through `SetSpaceRect` (moving the window), resize them through
   `ResizeSpace` from the border band, scroll them on the wheel (per-space
   offsets live in the app, not the config), toggle folding on a title-bar
   double-click, and open the space menu on right-click. Item hit tests
   exclude the title and status bars and the fixed Details header before
   applying the scroll offset, even when rows extend behind them. Items open on
   double-click, show the item menu on right-click, and start a shell drag
   past the system drag threshold. Drops add items (a shortcut file moves
   into storage through `storage::ItemStore`, and anything else gets a
   shortcut written there; ROADMAP D3) or move them between spaces. Saves
   are debounced: drags, resizes, folding, lock, and space creation schedule a
   save about 700 ms after the last change, while file-moving operations
   (drops, item removal, delete) and Apply/OK save at once, and closing
   flushes any pending write.
5. Settings edits apply at once as a preview: global edits to the live
   config, a customized space's through `SetSpaceLook`. Repainting is deferred
   to `Timer::Preview`, which fires only once the message queue is idle, so a
   slider drag collapses into one restyle or re-flow per pause (all spaces for
   a global edit, one for a space edit). Pending `WindowSettings` preferences
   read `App::committed_window` so unconfirmed edits (such as takeover or
   update settings) wait for Apply, and ordinary saves and shutdown flushes
   temporarily swap in the session's committed global baseline
   (`Session::swap_global`) so previews never reach disk while committed file
   moves and update bookkeeping still save. Apply/OK change the hotkeys as
   one set (`Hotkeys::apply`: two can swap keys, and a refusal leaves every
   binding as it was), write the configuration (`write_config_to`), and only
   after the write succeeds advance the Cancel baseline and run external
   actions (`run_post_apply`: start-with-Windows, takeover, update schedule,
   and icon downloads); if the write fails, Apply rolls the hotkeys back as
   one set, alerts the user, and leaves the window open with the baseline and
   draft intact so they can retry or cancel. Cancel or closing the window
   restores the saved theme and window settings and every space's snapshot
   (`settings::needs_relayout` / `needs_restyle` decide what to redo).
6. On `CloseRequested`, the app unregisters every hotkey, cancels a rename,
   discards unapplied settings edits, flushes the save (`flush_save`), and
   removes the desktop verb. The platform teardown then restores Explorer's
   icons, signals the watchdog's clean-exit event, and releases COM.

## 8. Controls (current)

- Startup prepares scenes in hidden windows. Icon and folder events release the group when ready, with one 150 ms deadline. Uncached thumbnails can still arrive later.

- During Show Desktop, the pinned stack stays below taskbars while Explorer's raised desktop has focus. Foreground changes release the stack, including when opening Properties. A blocked shortcut times out.

- The takeover desktop menu repairs opaque black borders on shell icons in temporary copies. File menus use the original bitmaps.

`README.md` "Controls" is the user's list, and `ENGINEERING.md`'s Keys table
owns when each key is watched. This section keeps only what those leave out:
exact steps, ranges, edge cases, and the code behind them.

**Spaces**

- Moving snaps to the grid; resizing follows the view's cells (ROADMAP D22).
- `ViewCache` keeps each scene's visible scroll bars in desktop coordinates.
  A track takes clicks ahead of the rows and resize edge under it. A click
  pages by the visible area, excluding the fixed Details header. A thumb
  drag keeps the point grabbed and stops at either end. List uses the
  view's offset. Only Details has a second offset for columns.
  `ThumbMetrics::track_margin` keeps the bars clear of each other and
  the corners. Widths are fixed pixels. With auto-hide on, the tracks
  are active only while the space is hovered or focused.
- Shift+wheel, or tilting the wheel, on a Details space scrolls its columns
  sideways, within `details_max_scroll`; every other view keeps the plain wheel
  for its own axis, and a tilt outside Details does nothing. Only Details has a
  second offset (D24). A row stays as wide as the space; its check box, icon,
  and name move with Name's column (`DetailsView::row_contents`, which the
  painter and the check-box hit test share), and rows and header are clipped
  at the content's edges. Starting a rename scrolls back to the first column.
- Ctrl+wheel / `Ctrl++` / `Ctrl+-` / `Ctrl+0`: a focused (last-interacted,
  unfolded) space takes priority over a hovered space or desktop, and clicking the
  empty desktop returns focus there; empty-desktop zoom keeps D9's global
  sizing (`Desktop`, 8 px a notch between 16 and 256, or `Custom` 10 % a notch).
  When targeting a space, zooming scales its `SpaceView.icon_size` across
  16–256 px (by 8 px wheel notches without per-notch undo entries or
  detaching `SpaceLook`) and, while `WindowSettings.zoom_switches_views` is
  on (default), crosses Explorer's views past 16 px (`SmallIcons`, `List`,
  `Details`, `Tiles`, `Content`) and back cleanly; `Ctrl+0` resets the space's
  custom size (or clears `icon_size` / fixed view). Space zoom reflows only that
  space; global desktop zoom re-flows every space following it and lets "Fit to
  contents" resize spaces to their items again.
- The zoom pop-up (F-57) displays the zoomed space's title (elided on one line)
  anchored above that space alongside either the icon percentage (matching
  Windows 11's 48 px = 100 %) or the non-icon view name, or the compact
  top-center percentage bar when zooming the desktop. It greys its buttons at
  the range ends (including at 16 px / Small icons when view crossing is off)
  and Reset at default, and hides 2 s after the last zoom or when the pointer
  leaves it.
- Tabs (D45 Phase 1, off by default): enable **Tabs** from the space menu's
  **Tabs** submenu (undoable) or **Settings > This space > Tabs**, choose edge
  (`Top`, `Bottom`, `Left`, `Right`), thickness (`20–120 px`), and pagination rule
  (**Fit to space** or **By group**). Clicking a tab (or choosing a page in the
  **Tabs** submenu) switches pages without touching item storage or `ItemId`s;
  scrolling the mouse wheel over the tab strip switches tabs in any mode, while
  scrolling over the body switches pages under **Fit to space** and scrolls
  overflowing groups under **By group**.
- Tab groups (D45 Phase 2): a grouped space's title bar holds one tab per
  member (`SpaceScene::title_tabs`), laid out by `scene/title_tabs.rs`: equal
  shares of the bar between the Back button and the lock, each no wider and
  no narrower than a maximum and a minimum scaled with the bar, and past
  that a scroll that keeps the shown tab as near the middle as the ends
  allow. A grip at the bar's end is always left free: dragging it, or the
  bar beside few tabs, moves the group. The shown tab is the window's own
  space, so its icon and title are the scene's own, placed in its tab, and
  a rename edits them there. A press on another tab shows it
  (`Command::SelectTab`, no undo entry). A drag of the shown tab
  (`Drag::Tab`, `app/tab_drag.rs`) past the drag threshold takes the place
  under the pointer along the bar ("Reorder tabs"); a title bar's height
  off the bar it detaches where it is held and the drag goes on as a move
  ("Detach tab"). A title drag over another space's title bar outside its
  group washes that bar and marks where its tab would go
  (`SpaceScene::title_drop`); releasing there merges, in the move's undo
  entry ("Merge tabs"). A locked bar is no target. Esc during either drag
  puts back all it did (`App::revert_open_entry`); a lost capture ends it
  without merging. The wheel over the bar steps one tab per notch and
  stops at the ends; it never scrolls the body. A lens's folder tip arms only over its
  own tab. The space menu's "Add to group" lists every space outside the
  space's group (one `ADD_TO_GROUP_MENU` id each) and merges the whole
  group the menu belongs to after the chosen space's last tab, in that
  space's frame ("Merge tabs"); "Detach tab", on a tab only, moves it one
  title bar down and right of the group ("Detach tab"). Neither is offered
  on a locked space, nor joins a locked one.
- A lens's "New filter tab" (F-102) makes a lens on its folder with its
  view and folder settings, the preset's title, and its "Show only"
  patterns (`FILTER_PRESETS`), joined right after the lens as the shown
  tab, as one undo entry; a new tab of a group shows at once rather than
  animating in. "Custom…" makes one titled "Filter" with no patterns and
  opens its Folder page with "Show only" focused
  (`Ui::focus_settings_field`).
- Renaming a space (menu or F2) uses a Fluent rounded input box matching the
  inline filter bar, with equal spacing from the left border to the title icon
  and from the icon to the text box, click-to-caret (`IBeam`), and horizontal
  scrolling; it commits on Enter or a click away and cancels on Escape. While it
  is open, the title icon is a button: a click opens the icon picker (D16) —
  asking `App::ask_icon_consent` before opening the picker if a downloadable
  icon set still needs consent — the picked icon applies at once, and the
  rename stays open behind the picker (`dialog::is_modal_dialog`). A typed
  title on a lens is a nickname that stops the title following the folder. An
  empty one follows again, as the New lenses page's "Show as" says (Folder
  name when that is Custom), as one undo entry; on a normal space, or on a lens
  that already follows its folder, it is ignored.

**Menus**

- The space and tray menus are listed in README and built in `app/menus/`.
  Rules README leaves out: Undo and Redo are named for the top entry and
  greyed when empty; `Space::can_fit` governs Fit to contents on both menus.
  Delete space asks first unless
  the space is empty, and when it holds stored files its prompt chooses
  where they go (`STORED_FILES_CHOICES`, `app/files/delete.rs`; ROADMAP D3); a lens's Change folder… refuses a folder
  `ItemStore::allows_lens` rejects with a message, a browsed lens adds "Go to lens folder" above "Open folder" to jump straight back to its own folder, and its Sort by… and Show
  hidden files rebuild the list on the worker. The item menu and Alt+Enter
  act on the set a drag from the item would move, that item first
  (`App::operand_paths`, D53); when the shell cannot make one menu for the
  set, `shell_items::track_item_menu` shows that item's alone, while
  Properties stays merged. With `--debug`, the tray adds
  Debug… (D14). The tray's "Peek spaces" / "Dismiss peek" entry toggles Peek
  (`App::toggle_peek`), temporarily showing hidden spaces if needed and
  dismissing on the hotkey, `Esc`, a click outside spaces (including the
  takeover desktop layer), opening a non-folder item, or finishing a drag out
  (D32).
- The space menu's Privacy submenu, after Lock position, and the View
  page's Privacy card set the space's own switches (`SetSpacePrivacy`,
  `SetSpaceExcludeCapture`), each one undo step from the menu. Beside them,
  the space menu's "Never hide" check and the View page's Quick-hide card set
  `Space::never_hide` (`SetSpaceNeverHide`, D35), and Desktop's "Keep loose
  icons visible" keeps Quick-hide from hiding desktop icons. The tray's
  "Quick-hide" entry (beside "Hide spaces") and its hotkey toggle Quick-hide
  (`App::toggle_quick_hide`). The tray's
  Privacy mode, its hotkey, and the Privacy page’s "Privacy mode for all spaces" flip
  the session-only switch for every space (`App::set_global_privacy`), which
  Settings' Cancel leaves as it is (D34). Below it on Privacy, four saved
  switches choose what Privacy mode hides and whether pointing reveals a
  space; they show at once, Cancel puts them back, and Apply keeps them.
- New space opens beside the monitor's top row, one typical gutter right
  (ROADMAP D10); a space from the tray opens on the pointer's monitor, and
  creating one while hidden shows the spaces. New lens… (`App::create_lens`)
  asks for a folder (`Ui::pick_folder`), refuses the store, opens where New
  space would, and starts the watch (`sync_watches`).
- Appearance presets: tint opacity 100/80/60/40/20 % and icon size Small 75,
  Medium 100, Large 150, Extra large 200 %. "Follow All spaces" is greyed
  unless customized and keeps the look for later. View presets set 256, 96,
  or 48 px at 96 DPI (out of Ctrl+wheel and Match Explorer), in a cell as
  wide as Explorer's column (`fixed_view_cell_width`) and as tall as the item
  draws; the icon never passes the shell's 256 physical pixels, as Explorer's
  does not. Small icons and List draw 16 px inline cells. In Sort by, a key keeps the direction, a
  direction keeps the key, Folders first toggles, and Keep sorted is checked
  and greyed on a lens. The tables are `OPACITY_PRESETS`,
  `ICON_SIZE_PRESETS`, `VIEW_PRESETS`, `SORT_MENU_IDS`, and
  `NEW_SHORTCUT_ENTRIES` in `app/ids.rs`, with `VIEW_MODES` and `SORT_KEYS` in
  `settings/tables.rs`.
- New shortcut ▸ offers installed apps, a custom target, and Paste shortcut,
  enabled only when the clipboard holds shell items, which it leaves
  untouched. A typed target resolves as the Run dialog does (`%VARIABLES%`,
  a bare program on the search path); a missing one is reported in the
  dialog. A web address becomes `.url`, anything else `.lnk`. All paths end
  in `App::create_shortcuts`, which writes into the store or the lens's
  folder; the menus reach it through `App::add_shortcuts` and drops through
  `App::add_to_space`.
  A shortcut is written under a temporary name beside its place and takes
  its name with a move that never replaces (`storage::write_new`), so a
  file that appears there meanwhile keeps its contents and the shortcut
  takes the next numbered name.
- Add files… uses `Ui::pick_files` (multi-select, starting on the Desktop)
  and adds through the drop path (`App::add_dropped`): a lens's folder takes
  the files, and a normal space keeps every original and gets a shortcut to
  each. Cancel adds nothing.

**Settings**

- All spaces' edits apply to every space that is not customized. A space's
  look pages show those values, greyed, until Customize is pressed; its edits
  then apply to that space alone, and Follow All spaces goes back, keeping the
  look for later. A space's own pages also have a "Delete space" button. Selecting a space highlights it on the desktop for
  about 1.2 s.
- Edits preview live. Icon size, spacing, and edge padding re-flow every
  space; icon size scales the icon and its grid cell, defaults to 100 %
  (Windows' 48 px desktop icon), and can be typed as a percentage. The shell
  overlay size is the shortcut arrow badge as a percent of the icon (default
  80 %; 100 % matches Explorer).
- The look's pages and fields are `settings/look_pages.rs`, the pages built
  from the configuration itself `settings/config_pages.rs`, and a space's
  own `settings/pages.rs`. View and Sort reuse `settings/view_fields.rs`.
  The two Folding pages reuse `settings/fold_fields.rs`. Spaces without a
  saved fold or animation override follow the corresponding window policy
  (`new_space_fold` and `animations`). Explicit values survive migration.
  Folding previews live. Effects use the committed values until Apply.
  A field is a `Setting` row that applies its own
  edits, or has a handler in `settings/apply.rs`; the uniqueness and
  coverage tests point at a missing one. Animations are one card per kind from `ANIMATION_CARDS` (D12);
  everything greys while Windows' "Animation effects" is off, which
  `Event::SystemAnimationsChanged` follows live.

**Items**

- A right drop greys an entry the source refuses; a dropped shortcut file is
  copied rather than linked to.
- Clicking anywhere on a space focuses the desktop and clears its icon
  selection, leaving an Explorer window's selection alone. Empty-space and
  desktop clicks clear the space selection; hiding spaces and folding too.
- A right press selects; past the drag threshold it starts a shell drag, and
  a right click without moving opens the menu.
- Delete has no prompt and is undoable; Shift+Delete is permanent and records
  no undo. A stored file leaves only by dragging it to the desktop (not with
  takeover on) or deleting its space.
- The desktop layer's menu has Plinth's entries above Explorer's; a shell
  command re-syncs the layer, and `take_explorer_rename` hands New › Folder's
  rename to Plinth. If the view's menu adds nothing, the Desktop folder's
  own menu stands in, so the menu never ends after Plinth's entries.

**Keys** (`ENGINEERING.md`'s Keys table says when each is watched)

- F2 keeps a hidden extension when it renames an item and never renames a
  lens's folder. With no space current, Ctrl+Z and Ctrl+Y pass through to
  Explorer. Type-to-select clears its buffer after about a second.
- In Details, right-clicking the header opens Explorer's column menu (Name on
  and grey; one "Choose columns" undo entry); dragging a divider resizes a
  column (Esc or losing the mouse restores; one "Resize column" entry on
  release); dragging a header reorders with a drop mark (Esc cancels; one
  "Reorder columns" entry on release, Name stays first). A click that never
  becomes a drag sorts on release.
- A group header click folds or opens its group (session only). README covers
  the Back rules; `WATCH_BACK` is the hook state that enables them.
- `Ctrl+F` on a current non-folded space (or the space menu's `"Filter items…"`)
  opens the session-only inline filter bar below its title bar (D33). Typing
  uses `EDITING | FILTERING`, `Down`/`Up` focus matching items, `Enter` opens
  the selected or first match, `Esc` clears then closes, and `×` closes while
  restoring items and scroll. Hiding the space releases filter focus and
  stops the caret without clearing the query. This includes dismissing
  Peek when the space returns to hidden. A space still visible during
  Quick-hide keeps focus. Folding or deleting the space closes its bar.

**Hotkeys and the command line**

- `Space` windows, their shadows, and Peek isolation (`win32/space_window/zorder.rs`, D32): `Ui::set_peek` tracks Peeked spaces in a dedicated `PEEK` table separate from `runtime.on_top` and `SHIELD`, promoting visible non-hosted pinned spaces and shadows into the topmost band directly below foreign topmost windows (taskbars stay above them) and demoting them back above `desktop_shell::icon_host()` on dismiss. `on_window_pos_changing`, `shield_for_show_desktop`, and `reanchor_desktop_stack` skip Peeked spaces so focus/desktop transitions never sink them early.
- The Hotkeys page binds show/hide (`Ctrl+Alt+D`), a new space on the
  pointer's monitor, Settings, Peek spaces, Privacy mode for every space, and
  Quick-hide; the last five start unbound. The desktop
  background menu offers "New space", "Plinth Settings", and, while spaces
  are hidden, "Show Plinth spaces"; each runs its flag (`--new-space`,
  `--settings`, `--show`), which signals the running instance instead of
  starting a second. The takeover menu already offers these actions. When
  combining it with Explorer's menu, Plinth removes a shell command only
  when its label uniquely matches one registered by Plinth. Explorer's
  own menu and item menus stay unchanged.
- CLI flags are in README; the hidden `--debug` (D14) is not, and `cli.rs` is
  the source of truth for all of them.

## 9. Feature parity

Moved to `ROADMAP.md` section 7, the one feature index; this heading keeps the
section numbers stable.

## 10. Known limitations and technical debt

- **Desktop takeover** (ROADMAP D8, D9). Sections 5 and 6 describe the
  setting and crash recovery. The release zip ships
  `plinth-watchdog.exe` beside `plinth.exe` (I6).
- **A taskbar can fall under the desktop layer.** With takeover on, the
  primary taskbar was once seen with its topmost style cleared and below
  the layer, which spans the whole desktop, so its clicks reached the
  layer (2026-10-18). The likely cause is Explorer's full-screen detection
  taking the layer for a full-screen app; the trigger is not known.
  `App::check_taskbars`, on the 5-second health tick, sinks the layer back
  below such a taskbar and logs each occurrence with the taskbars and the
  foreground window (Debug → Windows → Taskbars shows them live). If the
  repair does not hold, the robust fix is one layer per monitor sized to
  its work area.
- **Stored files are not watched.** Deleting a space moves its stored
  files to the desktop or recycles them. If a step fails, the space stays.
  Plinth reverses completed steps newest first, even with Undo off.
  It reports files it cannot put back, unlists items whose old paths are
  missing or occupied by replacements, and keeps unreachable items (D11).
  Only the Desktop folder is watched (while the layer is drawn), so a stored
  file deleted, moved, or restored by an undo outside Plinth stays listed
  until an item action or the next startup prunes it. An item whose drive
  or share cannot be reached is never pruned, so one whose drive is gone
  for good stays until the user deletes it. A normal space's item
  facts (its size, dates, and attributes, which sorting, grouping, and
  Details use) are read when the item is added and again at each startup, so
  a file that changes while Plinth runs shows its old ones until the next
  start.
- **Blur relies on an undocumented API** (`SetWindowCompositionAttribute`).
  If a Windows build removes it, spaces fall back to a translucent tint
  without blur. Rounded corners need Windows 11.
- **Dark mode relies on undocumented uxtheme exports** for menus and on
  Explorer's dark control styles. The confirmation message box stays light;
  it has no dark mode.
- **Per-monitor DPI is scaled, with caveats.** Layout, icons, and hit tests
  scale to each monitor's DPI, and `WM_DPICHANGED` re-flows a moved space. The
  settings window is laid out for the DPI at creation, and an item moved
  between monitors of different DPI is positioned from the destination
  space's grid (correct, but not verified on screen).
- **Start-menu and taskbar drags are undocumented.** What they carry was found
  by observation (`TASKS.md` L1): Start offered `MOVE` and a `CF_HDROP`
  holding an AppUserModelID rather than a path, and the effects it offers vary
  by item. `drop_plan` and `is_file_list` handle what has been seen; a future
  build may differ, and the L1 debug log is the way to find out. If Plinth
  runs elevated, Windows blocks every drop from Explorer and Start (UIPI).
- **Placement is fixed for a run.** Only `--placement` chooses it; there is no
  live switch, because recreating every space window would drop the blur.
  Top-level, the default, is the only placement with blur.
- **The icon cache is invalidated on item changes, shell menu commands,
  renames, a desktop-layer sync, and a lens listing.** Adding or removing an
  item, creating a shortcut, deleting or restoring a space, releasing a
  stored file to the desktop, and reversing a file change on undo or redo all
  invalidate the affected paths. Its key includes the pixel and overlay size,
  so an icon-size or DPI change reloads, and `sync_desktop_layer` forgets a
  loose item whose modification time changed. A lens listing invalidates
  every entry whose `modified` changed. Nothing watches the files in spaces,
  so one whose icon changed in place outside Plinth keeps the old one.
- Wheel events need Windows' "scroll inactive windows" setting.
- **Inline rename has no IME or clipboard support.** The hook handles the
  active layout's printable characters and navigation keys only; composition
  (Japanese, Chinese, ...) is deferred. An item rename goes through the shell,
  so a name clash shows Explorer's conflict prompt.
- **Explorer display matching is broad but not total.** Explorer's view mode
  is not mapped: a space keeps its own view (D17), and the desktop offers
  only its three icon views (F-40), so there is no mode to follow. Only the
  desktop's own options are read, so a check-box setting enabled in one
  Explorer window is not reflected. Matching is part of the look, so a
  customized space can turn it off for itself.
- **Selection is within one space.** A selection cannot span spaces, and
  Ctrl/Shift-dragging between spaces is not distinguished from a plain move.
- **Item drag is close to Explorer, not identical.** Cross-space moves match
  by file identity. Drags that start in Explorer keep Explorer's own image.
  Explorer's Shift=move is deliberately inverted on a normal space, where
  Shift keeps every original and makes shortcuts; a lens's folder refuses
  Shift. Dropping a group onto the desktop can
  still shuffle its layout: Windows 11 repacks desktop icons when "Align icons
  to grid" is on, as an Explorer drag does, so this is native behavior.
- **Clipboard and delete match Explorer for files only.** Copy and cut
  advertise `CF_HDROP` and "Preferred DropEffect"; the richer shell formats for
  virtual items are not provided.
- **The desktop "Show spaces" verb is a legacy menu item.** As a per-user
  `DesktopBackground\Shell` entry it appears under "Show more options"
  (Shift+right-click) on Windows 11, not the new top-level menu, which needs
  an `IExplorerCommand` handler in a signed MSIX package with the
  `windows.fileExplorerContextMenus` extension and a stub executable
  (deferred to M8 packaging). Its icon is the executable's embedded icon
  resource (`"{exe}",0`), not a file beside the storage folder.
- **Packaging, signing, and auto-update.** Policy: ROADMAP D6; release steps
  and what `release.yml` publishes: `RELEASING.md`. In the code:
  - The installer is per user, installs to `%LocalAppData%\Plinth.App`
    (apart from the stored files under `%LocalAppData%\Plinth`), and ships
    unsigned until R10 completes. `.github/workflows/release.yml` includes
    secret-gated SignPath Foundation signing steps (for `plinth.exe`,
    `plinth-watchdog.exe`, and the NSIS installer, before minisign and zip
    packaging) that stay inactive until the SignPath secrets are configured
    after approval. It is built by the CI-only `cargo-packager` from
    `[package.metadata.packager]` in `crates/plinth-app/Cargo.toml` and the
    vendored `packaging/nsis/installer.nsi`. After installing, it silently
    uninstalls a DeskSpace install (the name through v0.4.1), which keeps
    DeskSpace's config and stored files for the first-launch copy (ROADMAP
    D6).
  - Auto-update (F-45, `plinth-update`, driven by `app/update.rs`) is
    opt-in and installs the full package from a minisign-signed
    `latest.json`. "Install updates automatically" is enabled only with the
    check on and in the installed build (`plinth_update::is_installed`).
    Without it, a found update is offered in a prompt (Update and restart /
    Later / Skip this version). With it, the app downloads and verifies in the
    background and installs silently once the user has been idle 10 minutes
    with no full-screen app or presentation (`idle_time`,
    `user_is_presenting`), never while the settings window or a rename is
    open; until then the tray offers "Restart to update to X". A skipped
    version is never installed automatically.
  - "Get pre-release updates" picks the feed every check reads
    (`plinth_update::Channel`): the stable one from GitHub's latest
    release, or the `update-prerelease` release's, which `release.yml`
    refreshes on every tag so it also carries stable releases.
  - Every install first quits through the normal teardown (save, restore
    Explorer's icons, signal the watchdog); `bootstrap::run` runs the
    installer (`InstallOnExit`) after `plinth_platform::run` returns, and
    the NSIS installer (`/P` or `/S`, plus `/R`) relaunches Plinth. If the
    installer cannot start, Plinth restarts with the persistent options
    from `Cli::relaunch_args`. This preserves the config path without
    repeating a reset or verb. It explains the failure in a box with no
    owner window (`plinth_platform::alert`).
  - A build without `UPDATE_PUBKEY` (or a release built without the
    `PLINTH_MINISIGN_KEY` secret) ships without a feed, and the app greys
    out the tray's "Check for updates…" and the Settings update controls
    (`plinth_update::is_configured`).
  - The release build is reproducible (`--remap-path-prefix` in
    `release.yml`, `/Brepro` in `build.rs`) on the toolchain pinned in
    `rust-toolchain.toml`.
- **License is Apache-2.0** (copyright Timothy W. Brown; `LICENSE`, `NOTICE`).
  Release packaging must ship both files.

## 11. Glossary

- **Space**: a movable container window that groups items on the desktop.
  A normal space holds shortcuts; a lens shows a folder's files.
- **Storage**: the folder a normal space's shortcuts live in. A dropped
  shortcut file moves there and every shortcut a space makes is written
  there; files stored before spaces held shortcuts stay and keep working
  (ROADMAP D3).
- **Lens**: a space whose contents mirror a folder live (comparable tools
  call it a Folder Portal); in code, a space with a folder source. Deleting a
  lens removes only the view, never the folder (ROADMAP D3).
- **Watch**: `ReadDirectoryChangesW` on a lens's folder. It says only that
  something changed, so the worker lists the folder again.
- **Debounce**: copying 200 files fires 200 changes, so the worker waits
  until a folder has been quiet for 150 ms and reacts once (`Coalescer` in
  `win32/folder_watch/timing.rs`, pure and tested).
- **I/O completion port**: the queue every watch reports into, each folder
  under its own completion key; the UI thread posts its own packets to add a
  folder, remove one, or stop the worker
  ([overview](https://learn.microsoft.com/en-us/windows/win32/fileio/i-o-completion-ports)).
- **Shell file operation**: `IFileOperation`, Explorer's copy, move, and
  delete engine with its progress and conflict dialogs (`win32/file_op.rs`).
- **User-sized**: a space the user resized; it keeps its size, re-flows items
  to its width, and scrolls instead of growing.
- **Fold**: collapsing a space to its title bar (called roll-up before D12;
  the config key is still `rolled_up`).
- **Auto-hide**: hiding all spaces and desktop icons until the desktop is
  interacted with.
- **Placement**: where space windows live: top-level windows or children of
  the desktop's Progman/WorkerW window.
- **Scene**: the renderer-agnostic draw list (`SpaceScene`) the app builds for
  one space.
- **Material / backdrop**: the blurred or wallpaper-sampled layer behind a space's tint.
