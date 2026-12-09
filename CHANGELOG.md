# Changelog

Notable changes to DeskSpace, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/) as described in
[`RELEASING.md`](RELEASING.md).

## [Unreleased]

### Added

- **Space alignment, auto-gap snapping, and live measuring guides**: dragging or resizing spaces now snaps magnetically to sibling edges, centers, workspace margins, and the median gutter inferred from existing spaces on the same monitor (falling back to the DPI-scaled desktop grid), draws live click-through alignment lines and `N px` / `= N px` gap badges, and lets holding `Alt` bypass snapping freely. Both behaviors can be toggled under **Settings > DeskSpace > Desktop**.
- **Tab groups**: drop a space's title onto another space's title bar, or right-click a space and choose **Add to group**, to join them; the group shares one frame, and each member's icon and title become a tab in its title bar. Click a tab or scroll the wheel over the bar to switch at once; the shown tab is a lighter pill in its own color. Drag the shown tab along the bar to reorder it or off the bar to detach it (or choose **Detach tab**), and drag the free bar beside the tabs to move the group. Each member keeps its own items, folder, view, and look. Merging, reordering, and detaching are undoable, and Esc cancels a drag; switching is not undoable.
- **Filter tabs**: right-click a lens and choose **New filter tab** to add a tab on the same folder that shows only Pictures, Documents, Videos, Music, Archives, or Installers, or choose **Custom…** to type your own **Show only** patterns on its Folder page. A filtered lens shows a magnifier in its title bar.
- **Per-space tabs (Phase 1)**: spaces and lenses can now enable a per-space tab strip (off by default) along the **Top**, **Bottom**, **Left**, or **Right** edge (`20–120 px`) via **Settings > This space > Tabs** or the space menu's **Tabs** submenu, splitting items cleanly across pages (**Fit to space** or one tab per group under **By group**) with palette-matched tab labels, click and wheel page switching, saved active pages, and `Ctrl+F` filter compatibility without moving files.
- **Per-space zoom and Explorer-style view crossing**: `Ctrl`+wheel, `Ctrl++`, `Ctrl+-`, and `Ctrl+0` now zoom the focused space (falling back to hovered space or empty desktop) independently across `16–256 px` without detaching its shared look, optionally cross smoothly past `16 px` into Small icons, List, Details, Tiles, and Content views (toggleable in **Settings > DeskSpace > Desktop > Zoom**), and display a space-anchored zoom pop-up above the zoomed space showing its elided title alongside the zoom percentage or view name.
- **File and folder thumbnails**: Explorer-style inline thumbnails across lenses, normal spaces, and the taken-over desktop in Extra large, Large, Medium, custom (>= 32 px), and Tiles views via the shell thumbnail cache and factory, with aspect-fit bottom-aligned layout, subtle framing on opaque images, live file invalidation, OneDrive online-only placeholder protection, per-space **View ▸ File thumbnails**, and **Settings > This space > View > Thumbnails** (**Automatic** follows Windows Explorer's *"Always show icons, never thumbnails"* option).
- **Show sync status per lens**: OneDrive lenses now have a **Show sync status** toggle on Settings > Folder (on by default) to hide or show inline cloud availability glyphs outside Details while leaving Details' **Status** column unchanged.
- **Go to lens folder**: when a lens is browsed into a subfolder, right-clicking it offers **Go to lens folder** above **Open folder** to return directly to the lens's own folder in one step.
- **Inline search/filter bar**: press `Ctrl+F` on a current space (or choose **Filter items…** from its space menu) to open a session-only search bar below the title bar; filters displayed item labels live (including across 50,000-file lenses) without moving hand-arranged items or editing disk files, updates the status bar to `"M of N items"`, shows `"No items match \"...\""` when empty, hands focus between typing and item arrow/Enter navigation, and restores items and scroll when cleared (`Esc` or `×`).
- **Peek overlay**: bind a hotkey in Settings > Hotkeys or click **Peek spaces** in the tray menu to temporarily raise spaces above maximized apps (below taskbars), launch items or drag files out, and dismiss with the hotkey, `Esc`, an outside click, opening an item, or completing a drag out (temporarily showing hidden spaces and restoring them on dismiss).

- OneDrive availability status icons across views in OneDrive lenses: in addition to Details' **Status** column, Extra large / Large / Medium / Small icons, List, Tiles, and Content views now draw the item's cloud availability glyph inline before its label.
- OneDrive **Status** column in lenses: lenses whose folder lies under a OneDrive root (Personal or Business, including synced SharePoint libraries under `Tenants`) read steady-state file attributes without opening placeholders, offer **Status** in the Details header menu, **Sort by**, **Group by**, and Settings > View, draw cloud availability icons with Explorer-matching tooltips, and automatically show **Status** right after **Name** on new OneDrive lenses.
- Smart lenses: a lens's Folder settings can show only items modified in the last day, week, 30 days, or year, and at most 10 to 500 items in the lens's order, so sorting by Date modified makes a "newest 20 in Downloads" lens. Items age out within the hour even when the folder does not change.
- Unavailable lenses now distinguish missing folders and disconnected network locations from other failures with stock Explorer icons (`SIID_FOLDER` + `SIID_WARNING`, `SIID_DRIVENETDISABLED`) in the title bar, Settings scopes pane, and page header, and with `"Folder not found"` / `"Network location not available"` messages in the lens body, tooltip, and Folder settings page.
- Added the **Magic lamp** animation effect to Startup/Exit, Delete, and Fold: the space body pours cleanly into a smoothstep spout at its title bar, settling into the title on Fold or shrinking and arcing into DeskSpace's tray icon (with primary-taskbar and bottom-edge fallbacks) on Delete and Startup/Exit.
- Added the **Black hole** animation effect to Startup/Exit and Delete: opens a dark event-horizon disk with a swirling accretion rim over the space center while rotating and shrinking the composition visual (falling back to Fade on Windows 10 and the accent path).

### Changed

- A lens with **Show only** patterns and no icon of its own now shows a magnifier in its title bar instead of its folder's icon, so a filtered lens is easy to tell apart. A missing or offline folder still shows the picture that says so.

### Fixed

- Desktop window snap steps now scale consistently by monitor DPI alone so spaces with different icon sizes or views align on the same grid.
- Deleting a tab in a tab group now refreshes surviving group members immediately without playing a delete animation over the promoted tab, active tab icons and labels clip cleanly inside scrolling tab bars, active tab pills keep a contrasting fill and subtle border in light mode, and hidden tabs no longer affect new-space placement or retain stale hover state.
- Clicking a scope in Settings (such as switching between DeskSpace, All spaces, spaces, or lenses) now repaints the categories pane, header title, and banner immediately without requiring a click inside the second pane.
- OneDrive folders set to **Free up space** (or containing online-only files without `FILE_ATTRIBUTE_RECALL_ON_OPEN`) now report online-only (blue cloud) instead of available on this device in lenses, reading `FILE_ATTRIBUTE_UNPINNED` and `System.StorageProviderState` off the UI thread without hydrating placeholders.
- Drop-downs in the Debug and Settings windows no longer close unexpectedly during periodic refreshes, mouse-wheel jitter outside the list, or focus-reveal scrolling, and long Settings and icon-picker drop-down lists now show a vertical scrollbar.
- Eliminated the brief flicker on top-level spaces when pressing `Win+D` by pre-empting Show Desktop with a brief bottom-of-topmost shield until the desktop finishes rising, watching Explorer's desktop thread for reorder events, and disabling OS DWM transitions on spaces and shadows.
- Re-anchor spaces, shadows, and the takeover layer and re-hide Explorer's desktop icons immediately on resume from sleep (`WM_POWERBROADCAST`), with a Simulate button in the debug window.
- Show the "no" drop cursor when Shift-dragging files over a folder lens (`DropDescription` now switches to `DROPIMAGE_INVALID` whenever the resolved effect is `DROPEFFECT_NONE`, and toggles back when Shift is released).
- Task dialogs (including `"DeskSpace is up to date"`) no longer treat a minimized Settings window or the hidden `0x0` controller window as `hwndParent`, and re-center after cross-DPI monitor moves so they always open centered.

## [0.3.2] - 2026-12-01

### Known issues

- The builds are not code-signed yet, so Windows SmartScreen warns before
  the first run.

### Fixed

- Spaces, their shadows, animation overlays, and the Takeover desktop layer now stay anchored above the desktop across `Win+D` (Show Desktop), taskbar Show Desktop clicks, and Aero Peek (`Win+,` / corner hover), instead of falling behind the raised desktop window or turning into glass outlines.
- Update and prompt dialogs now open centered on screen when Settings is closed, instead of at the top-left corner.

## [0.3.1] - 2026-12-01

### Known issues

- The builds are not code-signed yet, so Windows SmartScreen warns before
  the first run.

### Added

- A new Scroll animation effect curls a space's body into a shaded roll along
  an edge on Startup, Delete, and Fold.
- Hovering a long space or lens name in Settings' scopes pane shows its full
  name in a tooltip when the row ends in an ellipsis.
- Right-clicking a Details header now offers "Size all columns to fit", sizing
  each shown column to fit its header and values in one undoable step.
- Settings > General's "Suggest icons" gives every space without an icon the
  best match for its name, after asking once. Automatic icons also find more
  names now: "Email & Communication" gets a mail icon, "Artcraft" a paint
  brush, and "Web Browsing" a globe, while a title that already had an icon
  keeps it.
- Deleting a space that holds shortcuts or files you dropped in asks where
  they go: "Move to the desktop", as before and still the default, or
  "Delete them", which sends them to the Recycle Bin. Files shown in place
  stay where they are either way, and Ctrl+Z brings the space back with its
  items.

### Changed

- Burn scales with the display, so on a 150 % or 200 % monitor its edge is as
  ragged as at 100 % and its flames as tall, rather than a finer edge with
  smaller flames.
- Burn plays like real paper catching fire: the burn spreads upward along an
  uneven front with spot holes that open ahead and join in; the glowing rim,
  winking embers, and warm firelight on the paper ahead shimmer with the
  clock; the char edge lifts slightly; turbulent additive flames carry a soft
  halo and throw cooling, flaring spark streaks; tumbling ash flakes lift off
  the edge; and wispy smoke plumes rise behind the fire and fade out above
  the flames.
- CRT plays like a monitor switching on: the line's light fades as the
  raster opens, and the whole space flashes white as it finishes filling
  before the picture settles. Hiding plays it backwards, so a space flashes
  white as it starts to collapse.
- Burn plays more smoothly when several spaces burn at once: each frame now
  writes and uploads only the cells its edge reached, and draws only the band
  of char and scorch it made, instead of the whole space twice. A space
  1200 × 900 burned in a quarter of the time it took, and its flames shade
  with less work per pixel. A burn looks exactly as it did.
- An item's rename box in the icon views is the width of the item's label,
  as Explorer's is, with the name centered in it, instead of hugging the
  name. A long name still wraps inside it and grows the box downward.
- The title bar's rename field keeps a small margin around the name, so the
  box no longer starts flush against the first letter.
- An item's highlight in the icon views is the size of Explorer's: it hugs
  the icon and the label, so it is shorter around a one-line name than
  around one that wraps, and no longer fills the whole cell. Rows sit
  closer together to match. On upgrade, a space that sizes itself gets
  shorter, and a space you sized keeps its size and fits more rows.
- Settings is grouped by what a setting changes. Global is now two scopes:
  DeskSpace, for the program itself, and All spaces, for the look and defaults
  that spaces share. Everything about a border, a background, or the icons is
  on one page: Theme & colors, Background, Border & shadow, and Icons & labels
  replace Appearance, Labels, Layout, Colors, and Advanced. The three animation
  pages are one, and Fit to contents is on a space's View page. Greyed
  settings say why, and actions that Cancel does not undo say so.
- Settings' header names the page as well as the scope, and a line under it
  says what the page applies to. On a space's look pages that line says
  whether the space follows All spaces, with a Customize or Follow All spaces
  button in place of the "Customize this space" check box. A customized space
  has a dot in the list, and one that is not is no longer dimmed. "Delete
  space" is plainer and shows only on the space's own pages.
- The "Settings icon size" view is now "Custom icon size", and a space's "Use
  global appearance" is "Follow All spaces".
- Settings no longer offers fonts for DeskSpace's own windows and dialogs, and
  any chosen in 0.3.0 go back to the defaults. The spaces' fonts stay.
- A lens keeps its size when files are added to or removed from its folder,
  and scrolls instead. It used to resize itself in the icon views until you
  had sized it. "Resize to fit when contents change", off by default, brings
  that back: per lens on its Folder page, and for new lenses on the New lenses
  page. A new lens opens at the New spaces page's default size.
- A lens's "Folder moved:" notice is drawn as plain text along the bottom of
  the lens, like its other messages, instead of on an opaque bar.

### Fixed

- A click on the taskbar or another program's window is no longer taken by a
  space or the taken-over desktop when an earlier click's release was missed.
- Several spaces burning at once burn all the way. The spaces used to freeze
  partway while their flames kept rising, and other effects could stall the
  same way when many spaces played them together.
- A space's items show and sort by their files' current size and dates
  after a restart. DeskSpace kept what a file had when it was added, so a
  file edited since sorted, grouped, and showed in Details by its old size
  and date, and an item added before 0.3.0 had no Date created at all. A
  lens was not affected.
- An item whose drive is unplugged, or whose network share is down, stays
  in its space. Starting DeskSpace without the drive used to remove the item
  for good; now only a file that is really gone takes its item with it.
- DeskSpace no longer checks every item's file before it shows the spaces,
  so a slow or sleeping drive does not hold up the start. Items whose files
  were deleted while DeskSpace was closed disappear a moment after the
  spaces appear.
- A new shortcut never replaces a file. If another program put a file of
  the same name in a lens's folder at the moment the shortcut was written,
  the shortcut replaced it; it now takes the next free name, "name (2)".
- In dark mode the rename box's border is Explorer's thin white line,
  instead of a grey one.
- Keys on spaces (F2, Delete, the arrows, Ctrl+C, typing to select) keep
  working after DeskSpace stalls for a second or more. They used to stop
  until every space was left; this was a known issue of 0.3.0. The pointer
  and the keyboard also no longer wait for DeskSpace while it is busy.
- In Settings, Tab and Shift+Tab on a page taller than the window scroll the
  focused control into view.
- Text in spaces and lenses, and on the taken-over desktop, is as large as
  Explorer's on a display scaled above 100 %. It was drawn at its 100 % size
  on every display, so at 125 % a label was 12 px beside Explorer's 15 px.
- An item's check box is the size of Explorer's. In the Custom icon size view
  and on the taken-over desktop it grew and shrank with the icons, and at
  125 % with Explorer's 48 px icons it was 13 px beside Explorer's 16 px. An
  unchecked box drew a pixel larger than a checked one, with a blurred border.
- An item's check box is where Explorer's is: in a space, in the highlight's
  top-left corner in the icon views and at its left edge in the others, as in
  an Explorer window; on the taken-over desktop, on the icon's corner.
  On such a display rows are a little taller to match: a space that sizes
  itself grows, and one you sized keeps its size and fits fewer rows.
- In Settings, "Restore default look" (it was "Restore default appearance")
  also restores icon spacing and edge padding, and leaves the color mode of
  Settings and menus alone. It used to do the opposite.
- A new lens takes "Show hidden files" and "Title shows" from the New lenses
  page. It ignored both, and a custom title now starts as the folder's name.
- Settings tidying: cards have room above their first row, a greyed check box
  or button looks greyed in dark mode, the corner slider's first mark is no
  longer cut off, every typed value's unit is shown, and a space's name lines
  up with its icon and scrolls when it is too long.
- Choosing a font for Item labels in Settings now applies to the icon views
  too, and rows grow with larger font sizes instead of clipping labels.
- A lens's folder path on its Settings page is shown in a read-only box
  instead of a one-line note, so long paths are not cut off, with "Folder not
  available" on its own line below it.
- Pressing Esc or closing a prompt dialog cancels it instead of choosing its
  third button.
- Running DeskSpace with `--config` alongside `--settings`, `--show`, or
  `--new-space` signals or starts only the instance for that settings file,
  instead of waking another running copy.
- Scrolling Details sideways moves each row's check box, icon, and name with
  the Name header, clips rows and header labels at the side padding, keeps
  check-box clicks aligned with where they are drawn, and scrolls back to
  Name when renaming an item.
- When a missing or deleted item returns (for example on Undo), its icon
  reloads instead of staying blank.

## [0.3.0] - 2026-11-13

"Lenses": a space can show a folder's live contents, and every space gets
Explorer's eight views. It follows `0.3.0-alpha.1` (2026-11-05); the first
seven entries under "Fixed" are new since that pre-release.

### Upgrading from 0.2.x

- v0.2.4 has no update feed, so install v0.3.0 by hand, from the installer
  or the zip. Your spaces and settings carry over. From v0.3.0 on, the
  in-app updater can find and install new releases.

### Known issues

- After a stall of a second or more, keys on spaces can stop working until
  every space is left.
- The builds are not code-signed yet, so Windows SmartScreen warns before
  the first run.

### Added

- A redesigned settings window: each page lays its fields out on cards under
  headings; the categories pane groups its pages under titles that fold, and
  each scope shows its kind's symbol (or the space's own icon); a space lists
  its own pages before its look; a page taller than the window scrolls; and
  the highlight fades in and out. A space's page shows its icon and name in
  the header, where a double-click changes the icon or renames the space, and
  a long name scrolls to show the rest.
- Fonts: Settings chooses a font for each kind of text (titles, labels, and
  the rest), and the choice is saved.
- An icon picker: while a space's title is renamed, its icon becomes a button
  that opens a searchable grid of the icon set.
- Details scrolls sideways when its columns are wider than the space:
  Shift+wheel or a tilt wheel scroll it, the header follows, and a bar shows
  where you are.
- A redesigned color picker: a color square with hue and opacity sliders,
  hex, RGB, or HSL text, copy and paste, an eyedropper that samples any pixel
  on screen, and recent colors that survive a restart and a settings Cancel.
  On Windows 11 22H2 and later it is acrylic, as Explorer's own picker is.
- Space icons: a space can show a Fluent UI glyph left of its title, matched
  from its title or named in the config (`icon = "fluent:games"`). New spaces
  can start with one (Settings > New spaces), and the icon set is downloaded
  once from DeskSpace's releases after asking (Settings > General); nothing
  about you or your files is sent. The icon takes the title's color, so it
  follows a dark and light switch, and a space without one keeps its old
  title bar. Settings > About credits the icon sets.
- Theme files: Settings > Colors saves a space's whole look to a
  `.deskspace-theme.toml` file and loads one from any file or from the Themes
  list, which reads the `themes` folder beside the settings file. A load is a
  preview, so Cancel puts the old look back.
- DeskSpace entries on the desktop's right-click menu: New space, DeskSpace
  Settings, and Show spaces while the spaces are hidden. Each opens the
  running app's window or adds the space there, without starting a second
  copy.
- Lenses: a space that shows a folder's live contents. "New lens…" in a
  space's menu, the tray, and the desktop menu asks for a folder and shows it;
  files dropped, pasted, or added as shortcuts go into that folder, and
  deleting a lens never touches it. A lens keeps its sort rule as files come
  and go, has Open folder and Change folder… entries, and shows its folder's
  icon and name in its title bar.
- A lens whose folder is gone says "Folder not available" instead of looking
  empty; a very large folder stops at the screen edge and scrolls; Change
  folder… to the folder a lens already shows keeps its items; and clearing a
  typed title makes the title follow the folder again. A lens cannot point
  into DeskSpace's storage.
- Dragging an item from a lens onto a normal space moves the file there, as
  from Explorer. Shift (keep in place) is refused over a lens, where it cannot
  work.
- Explorer's eight views for every space: Extra large, Large, Medium, and
  Small icons, List, Details, Tiles, and Content, from the View menu,
  Ctrl+Shift+1..8, or the status bar's buttons. Details has Explorer's
  columns and sortable headers, Tiles its type and size, and Content its
  separators.
- A status bar for a space, on for new lenses: Explorer's item counts, the
  selected files' size, and its two view buttons. Settings > View toggles it.
- Settings > Lens for a lens (folder, title, and hidden files), Settings >
  View for every space (view, status bar, and sort rule), and Settings >
  Lenses for the defaults a new lens starts with.
- Sort by now has Explorer's shape: Name, Date modified, Type, and Size;
  Ascending or Descending; Folders first; and Keep sorted, which holds a
  space's order as items change.
- Browsing inside a lens: double-click a folder to show it in place, and go
  back with the title bar's Back button, Backspace, Alt+Left, Alt+Up, or the
  mouse's back button. A lens never goes above its own folder.
- Group by for every space, with Explorer's keys and group names, and groups
  that fold.
- Lens filters: "Show only" and "Hide" lists of `*` and `?` wildcards on
  Settings > Lens.
- A lens follows its folder when it is renamed or moved on the same volume,
  says where it went, and Ctrl+Z points it back.
- Details columns: choose them from the header's menu, drag a divider to
  resize, and drag a header to reorder. Date created joins as a column and a
  sort key.
- A compact view per space, file name extensions per space (Automatic, Show,
  or Hide), and a default view for new spaces on Settings > New spaces.
- Ctrl+wheel and Ctrl+Plus/Minus step through the views on a space set to one
  of them, and Ctrl+0 goes back to "Settings icon size".
- Hovering a lens's title shows its folder's path.
- "Fit to contents" on an item's menu in a space.
- A Bounce animation: a space drops in from beyond an edge of its monitor's
  work area and settles in shrinking bounces, and hides the same way
  backwards. It plays at twice the chosen duration, so each bounce can be
  seen. Settings > Animations offers it for Startup and Delete, with its own
  edge.

- Undo and redo for layout changes, file moves, item renames, item removal,
  space creation and deletion, copies, pastes, new shortcuts, a space's view,
  and a lens's sort, hidden files, folder, and creation. Undoing a delete
  brings the file back from the Recycle Bin. Ctrl+Z and Ctrl+Y act while a
  space is current, and the space menu and the tray name the action ("Undo
  Move 3 items"). Undo and redo last for the session. Shift+Delete and edits
  in the settings window are not undone.
- Drawn shadows on Windows 11: DeskSpace draws each space's shadow, so it
  follows the space's corners and fades with an animation where Windows casts
  none. Settings > Appearance adds "Show shadow" (on by default), "Shadow
  size", and "Shadow opacity".
- A border thickness, a border color (the Windows accent or a custom color),
  and its own opacity in Settings > Appearance and Settings > Colors.
- With the desktop takeover on, a loose desktop icon renames in place, as an
  item in a space does.

### Changed

- The window border is white in dark mode and black in light mode, as
  Explorer's borders are. "Use Windows accent color" now colors the selection
  only, unless "Border color" is set to the Windows accent.
- "Snap resized spaces to whole columns and rows" fits the current view's
  cells: Details and Content snap to rows only.
- Fit to contents never makes a space larger than its monitor's work area; a
  space that is capped scrolls.
- Bounce plays slower, with fewer and softer rebounds.
- Settings pages switch in one paint, without a flicker.
- Names sort the way Windows does, so `file2` comes before `file10`.
- Changing a space's view keeps its sort rule, direction, Keep sorted, and
  status bar.
- An older DeskSpace reads a settings or theme file written by a newer one,
  keeping the defaults for anything it does not know, instead of refusing it.

### Fixed

- Medium, Large, and Extra large icons now lay items out in columns as wide
  as Explorer's, so three Extra large columns fit where Explorer's do. Before,
  each cell grew with the icon, and three Extra large columns needed about
  1,500 pixels. As in Explorer, an Extra large icon stays 256 pixels on a
  high-DPI display.
- Windows' "Replace or Skip Files", progress, and error windows for a drop,
  paste, delete, or rename that DeskSpace started now open in front of other
  apps. Before, one could open behind the app in use, and DeskSpace looked
  frozen until it was found and answered.
- On Windows 11 with transparency effects on, clicking an item no longer
  leaves a space showing an old picture of itself, another space's items, or
  nothing. Selected items now show as selected again.
- Ctrl+clicking or Shift+clicking an item in a second space starts a new
  selection there, as clicking in another Explorer window does. Before, the
  first space's items stayed selected out of sight, and Delete, Copy, or Cut
  acted on them too. Check-box ticks also stay with their space.
- Starting DeskSpace while it is already running, for example from the Start
  menu, shows the running copy's spaces instead of starting a second copy over
  it. Each settings file is one instance, so a scratch `--config` still runs
  beside the real one.
- If the settings file exists but cannot be read when DeskSpace starts
  (another program holds it open, or a roaming profile has not synced yet),
  DeskSpace waits a moment, then shows a message naming the file and does
  not start, rather than start with a new layout that could later be saved
  over yours. The file is left unchanged.
- Moving a file into DeskSpace's storage, back out to the desktop, or back
  again with Undo never replaces a file that appears at the same name at the
  same moment. A drop picks the next free name instead, and Undo says it
  cannot undo.
- A lens on a very large folder no longer stalls every space when it refreshes
  or when its sort or filters change: its list is built in the background.
- A locked lens places its items instead of stacking them.
- A slow or network folder no longer stalls every space while its icons load.
  An item shows a generic icon at once, and its own fills in, as in Explorer.
- Renaming an item in a big lens, grouping one by Type for the first time, and
  opening the Shortcuts page on it no longer stall the spaces.
- An undo that cannot finish puts back every file it already moved and says
  so, instead of leaving a half-done change. Undoing an item rename in a lens
  keeps it selected, and a file added to or removed from a lens's folder no
  longer makes its undo entries stale.
- Changing Sort by on a space that keeps sorted re-sorts it at once.
- A Details or Content space stops at one whole row when resized; rows in the
  order-placed views grow with a large label size instead of clipping; and
  Fit to contents counts group headers and leaves out folded items.
- After browsing into a lens's subfolder, the keys keep reaching the lens,
  Change folder… returns to the lens's own folder, and a long title with
  accents or emoji is cut cleanly.
- A lens on an unreachable share no longer freezes every space while
  DeskSpace checks the storage folder.
- With the desktop takeover on: a taskbar that ended up under the desktop
  layer takes clicks again; Delete removes loose desktop icons; New › Folder
  opens a visible rename box; an icon updates when its file changes in place,
  without a restart; moving the Desktop folder (for example with OneDrive
  backup or the Location tab) re-points the layer; and Ctrl+click and
  Shift+click extend a selection on it.
- A right drag shows DeskSpace's drag image rather than the shell's, and each
  entry in the right-drop menu is greyed when the source cannot do it.
- The settings window's selection follows a change to the Windows accent
  color.
- DeskSpace no longer deletes a file named `deskspace.ico` beside its
  settings file.
- The settings file is written durably, so a crash or power cut right after a
  save cannot leave it empty.
- Animations step once per display refresh, so they no longer stutter; Burn's
  flames stay behind the windows in front of the space and follow a space that
  moves while it burns; Pixelate's last row and column are no longer pale; and
  an animation leaves no ghost of the window's shadow behind.
- Every scroll bar is dark in dark mode, and the settings highlight follows
  the window's rounded corners.
- The settings window no longer crashes on an empty text field.
- The settings and debug windows show DeskSpace's icon on the taskbar.
- Spaces follow an accent color change at once.
- Commands from an item's shell menu run where it was clicked.
- Ctrl+C, Ctrl+Break, and Exit no longer hang when a folder is watched.
- The Back button no longer folds or resizes a lens, and the mouse's back
  button finishes a rename before going back; Alt with Home, End, PageUp, or
  PageDown scrolls again.
- Fly and Bounce leave no empty outlined shadow box as they cross the screen's
  edge, and no bright line is left where a space was.
- Icons load for paths written with forward slashes, and the icon picker
  leaves out icons marked hidden or deprecated.
- The hover tip goes when a rename starts.
- `--new-space` starts DeskSpace when it is not running, and `--config`
  leaves the per-user registry entries alone.

## [0.2.4] - 2026-10-18

### Added

- Hiding and showing the spaces, folding one, a new space appearing (at
  startup too, one after another), deleting one, and exiting DeskSpace are
  animated, a roll by default. Settings > Animations has a page each for
  Startup, Delete, and Fold. Among the effects, Burn burns the space up like
  a sheet of paper, with flames licking up around its frame. Settings >
  Animations picks the effect (roll, fade, pixelate, gradient, dissolve, fly,
  CRT, or burn) and its speed, and DeskSpace follows Windows' "Animation
  effects" switch.
- "Install updates automatically" in Settings > General: the installed version
  downloads a new release in the background and installs it after you have
  been away for 10 minutes, or when you choose "Restart to update" in the tray
  menu. Off by default. If an update cannot be installed, DeskSpace starts
  again on the current version and tells you why.
- "Create shortcuts here" in the menu a right drag shows on a space, as in
  Explorer: the files stay where they are and the space gets a shortcut to
  each.
- A zoom pop-up at the top of the screen shows the icon size as a percentage,
  with zoom out, zoom in, and Reset. Ctrl+Plus, Ctrl+Minus, and Ctrl+0 zoom
  as well as Ctrl+wheel.
- With the desktop takeover on, dropping something on the desktop (a file, a
  Start or taskbar app, or an item from a space) opens a new space holding it.
- With the desktop takeover on, right-clicking an empty spot of the desktop
  shows New space, DeskSpace settings, and Hide/Show spaces above Explorer's
  own desktop menu. The Menu key and Shift+F10 open it too.
- DeskSpace tells you once when it cannot save its settings, for example when
  the config file is read-only, instead of losing changes silently.

### Changed

- "Roll up" is now called "Fold" (and "Roll down" "Unfold") in the space
  menu, so it no longer sounds like hiding. Nothing else changes.
- A new space opens beside the row of spaces at the top of the monitor,
  with the same gap as the others, instead of on top of whatever is under the
  pointer.
- Under "Match Explorer's display", Ctrl+wheel changes the desktop's own icon
  size, as it does on the desktop, and spaces follow it.
- Changing the icon size keeps every space's size and its title bar; use
  "Fit to contents" to fit a space to its items.

### Fixed

- Turning on "Check for updates automatically" now takes effect at once
  instead of after a restart.
- Installing an update shuts DeskSpace down cleanly first, so the desktop
  icons are restored and the settings saved before the installer runs.
- With the desktop takeover on, a space could slip under the desktop layer
  after Show desktop or a task switch and stop taking clicks and drops.
- The takeover desktop's icons follow an icon-size change.
- Sorting or arranging a space that another space overlaps lays its icons on
  its own grid.
- Ctrl+wheel, Ctrl+click, and Shift+click in a space see the Ctrl and Shift
  keys, so they no longer act as a plain scroll or click.
- The update controls are greyed out in builds that cannot check for updates.
- The release now publishes its update feed as `latest.json`, the name the
  updater reads.
- The settings window fails to build loudly instead of silently skipping a
  page that cannot be created.

## [0.2.3] - 2026-10-14

### Added

- A right-button drag of an item starts a shell drag, and a right drag onto a
  space opens a menu to move, copy, or just show the files.
- "Add files…" in the space menu moves files you pick into the space.
- "Paste shortcut" in the New shortcut submenu adds a shortcut to what you
  copied in Explorer.

### Fixed

- The desktop takeover hides every desktop icon list view, not only a direct
  child of the desktop window.

## [0.2.2] - 2026-10-14

### Added

- A per-space Shortcuts page in Settings, with a preview of the space.
- A New shortcut submenu with an installed-apps picker (Store apps included)
  and custom shortcuts to any file, folder, program, or web address.
- Apps dragged from the Start menu or the taskbar, and other drags that carry
  no file, become shortcuts.

### Changed

- The item menu no longer has "Remove from space": Delete sends the item to
  the Recycle Bin, and dragging it onto the desktop takes it out of the space.

### Fixed

- Every drag a space sees is logged, to diagnose drag sources.

## [0.2.1] - 2026-10-13

### Added

- In-app update checking and installation, on demand or about once a day when
  turned on in Settings.

### Fixed

- The release binaries run without a console window.

## [0.2.0] - 2026-10-13

The first public release (preceded by `0.2.0-alpha.1` the same day).

### Added

- Spaces: movable, resizable, lockable boxes for desktop icons, with title
  bars, roll-up, translucent blurred backgrounds, and rounded corners.
- Real files: dropping into a space moves the file into a private store, and
  items move between spaces without being duplicated.
- Explorer-like item controls: selection, drag and drop, cut, copy, paste,
  delete to the Recycle Bin, rename in place, and hover details.
- The optional desktop takeover, with `deskspace-watchdog` restoring the
  desktop icons if DeskSpace crashes.
- Shared themes with per-space overrides.
- A tray icon, context menus, keyboard shortcuts, global hotkeys, and a
  settings window with live preview.
- A portable zip and an NSIS installer.

[Unreleased]: https://github.com/generalchad/DeskSpace/compare/v0.3.2...HEAD
[0.3.2]: https://github.com/generalchad/DeskSpace/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/generalchad/DeskSpace/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/generalchad/DeskSpace/compare/v0.2.4...v0.3.0
[0.2.4]: https://github.com/generalchad/DeskSpace/compare/v0.2.3...v0.2.4
[0.2.3]: https://github.com/generalchad/DeskSpace/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/generalchad/DeskSpace/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/generalchad/DeskSpace/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/generalchad/DeskSpace/releases/tag/v0.2.0
