# Changelog

Notable changes to Plinth, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/) as described in
[`RELEASING.md`](RELEASING.md).

## [Unreleased]

### Added

- Choose whether to keep your desktop layout or start with an Apps space and a live Downloads lens. The welcome window offers startup and update checks as separate opt-ins.

- Search Settings with **Ctrl+F**. Type a setting or choice, then click a result or use the arrow keys and Enter to jump to it.

### Changed

- Fresh profiles start with larger spaces, compact folded bars, scroll bars that hide when idle, and a fade when spaces appear or disappear. Folding still rolls. Existing profiles keep their settings.
- Plinth leaves desktop files in place on first launch. Removing your last space now leaves the layout empty after a restart.

- Moved shared space and lens controls into **All spaces**. Choose **Folding** for compact bars and hover opening, or **Animations** for effects. Each space can customize either independently of its appearance. Saved folding choices carry over.

- Standardized pack save/load dialogs: **Save theme…** and **Load theme…** now open in Plinth's `themes` folder (`%APPDATA%\Plinth\Plinth\config\themes`, or `themes` beside `--config`), **Export settings…** and **Import settings…** open in its `backups` folder, file-open dialogs for themes and backups use single-select, saving a theme immediately refreshes the **Theme** drop-down in Settings, and `--verb apply-theme` accepts saved user theme names and file stems in addition to built-in names and file paths.

### Fixed

- Automatic space icons wait for you to use Plinth before asking to download a set. Pressing Enter defaults to **No thanks**.

- Give visible icons and folder listings up to 150 ms to load before startup animations begin, reducing flashes of generic file icons.

- Keep spaces in place while using Win+D or the taskbar’s Show Desktop button, let Explorer restore your windows on the second press, and open single-item Properties above its space.

- Stop spaces flickering when another app, such as a fullscreen game, keeps moving windows over the desktop. Plinth stops moving its spaces back for 30 seconds and tells you once per session in a notification that never takes focus.

- Restore transparent edges on desktop menu icons that Explorer supplies with an opaque black background.

- With desktop takeover on, Plinth's desktop menu no longer repeats its commands in the Explorer section.
- `--verb apply-theme` now preserves bare built-in and user theme names instead of resolving them against the caller's working directory.

## [0.4.2] - 2026-12-16

### Known issues

- The builds are not code-signed yet, so Windows SmartScreen warns before the
  first run.

### Added

- **Standardized theming engine and Windows OS-era themes (D55)**:
  - Exposed orthogonal look primitives across title bars, outer frames, top-only vs all-corner rounding, surface sheen, control styles, selection highlight rounding, and tracked/classic scroll bars (`Theme` and `.plinth-theme.toml`, with Settings controls under Theme & colors, Background, and Border & shadow).
  - Added built-in Windows OS-era themes (**Windows 11**, **Windows 10**, **Windows 10 (non-accent)**, **Windows 8**, **Windows 8 (non-accent)**, **Windows Vista** with non-accent 2007 Aero Glass styling, **Windows XP**, **Windows XP (Frutiger Aero)**, and **Windows 95–98**) plus six modern Win11/Linux-inspired themes (**Obsidian Glass**, **Nord Frost**, **Catppuccin Mocha**, **Adwaita Dark**, **Paper Light**, and **Matcha Mist**) listed first in Settings > Look > Theme and accepted by `--verb apply-theme`.
  - Added classic and tracked scroll bar styles with clickable end arrow buttons and a **Classic** width preset.
  - Added `title_height` and optional per-space `Typography` to `SpaceLook` so spaces with different era themes render simultaneously with their own title bar heights and fonts, and extended `.plinth-theme.toml` with optional `animations` and workspace `defaults`.
- Drag a space's vertical or horizontal scroll bar, or click along its
  track to move one page without selecting the item underneath.
- **Auto-hide scroll bar**: a new toggle under Settings > Look > Background >
  Scroll bar hides a space's scroll bar until the pointer is over the space,
  or a click gives the space focus. It is off by default, a space can
  override it, and themes save it.
- **Scroll bar style**: the same Scroll bar card sets the bar's width (Thin,
  Medium, or Wide), its ends (Rounded or Square), its color (the text color,
  the Windows accent color, or a custom color), and its opacity. The defaults
  keep today's thin, rounded bar in the text color.
- **Seasonal holiday icon switching**: added a calendar-driven icon schedule (`SEASONAL_ICONS`) that automatically swaps the tray, Settings, and Debug window icons to a diagonal ROYGBIV rainbow column plinth during Pride Month (June 1–30), updating live at midnight and on system clock changes.
- **Type to filter items**: added an optional **Type to filter items** toggle under Settings > Plinth > Desktop (off by default to preserve Windows type-to-select). When enabled, typing in a space or lens opens and types directly into the inline filter bar.

### Changed

- Renamed the project, executables (`plinth.exe`, `plinth-watchdog.exe`), config paths, and pack extensions (`.plinth-theme.toml`, `.plinth-settings.toml`) from DeskSpace to Plinth. Existing DeskSpace configurations, stored shortcuts, cached icons, and packs are copied non-destructively on first launch, and legacy `.deskspace-theme.toml` / `.deskspace-settings.toml` files remain readable. Installing Plinth, including through DeskSpace's in-app update, uninstalls DeskSpace and keeps its settings and stored files.
- Plinth now draws desktop icons by default. An existing choice to leave
  icons with Explorer is preserved. Turn off **Take over the desktop** in
  Settings > Plinth > Desktop to use Explorer's icons.
- Replaced the application icon (`assets/plinth.ico`) and README logo (`docs/media/logo.png`) with a larger, bolder freestanding flat Roman Pompeian blue Doric column plinth.
- Moved the inline search/filter bar into the space's title bar (beside the title or tabs on wide spaces, spanning the title slot on narrow spaces) so filtering no longer shifts items down.
- **Unified modal dialog and tooltip theme**: updated Plinth's modal dialogs (`Add apps`, `Choose an icon`, `Custom shortcut`), Debug window chrome, `InfoTip` hover tooltips, and confirmation/choice/alert prompts (`confirm`, `alert`, `choose`) to share Mica captions, a Fluent bottom command bar with primary actions left of `Cancel`, subtle rounded edit borders, dark disabled push buttons, and themed Fluent checkboxes (with full-row click toggling in `Add apps`).
- In Settings and Debug, rolling the wheel over a closed drop-down now
  selects the previous or next item one notch at a time.
- Detaching a tab from a tab group (by dragging it off the bar or via **Detach tab**) now fits the standalone space to its contents up to 30 % of the monitor's usable work area.
- **Fit to contents** fits a Details lens and its columns horizontally,
  keeping the height fixed. Other lens views leave Fit unavailable. Both
  spaces and lenses ask before a large resize and stay clear of the taskbar.
- The list views (List, Details, Tiles, and Content) now run to a space's
  edges, as Explorer's do: in Details the first row sits right under the
  column header, and the files start at the left edge. The icon views keep
  the **Edge padding** setting.
- A space's scroll bar keeps the same gap at both ends. In Details it starts
  below the column header instead of running across it, and sits as far
  below the header's line as above the bottom or the status bar's line.

### Fixed

- Switching multiple spaces to a Mica theme such as Adwaita Dark or Paper
  Light could skip a repaint and log `space paint failed` (`0x80131509`).
- **Fit to contents** no longer reserves empty icon columns; auto-sized icon
  spaces grow and shrink as items are added or removed.
- Right-clicking the title or status bar of a scrolled lens or space opens
  its space menu. Hidden rows no longer intercept clicks on either bar.
- **Space and lens title renaming**: switched inline title renaming to a Fluent rounded field with equal spacing around the title icon and click-to-caret positioning (`IBeam`), fixed tab-group box overlap when renaming an iconless active tab, and added horizontal scroll for long titles.
- **Icon download consent timing**: ask for icon download consent before opening the icon picker rather than after an empty picker closes.
- **Acrylic frosted texture**: replaced the coarse 1-bit grain on Windows 11 Composition with a fine, high-pass continuous micro-texture at low opacity, eliminating the grainy appearance while keeping **Acrylic (frosted)** distinct from smooth **Blur**.
- Two hotkeys can now swap keys in one Apply. If one hotkey cannot be registered, Apply leaves every hotkey as it was, instead of keeping the ones changed before it. Keys given to two actions are reported under the field you changed.
- If saving settings fails on Apply or OK, Plinth keeps Settings open with your edits intact, restores the previous hotkeys, skips external changes until the save succeeds, and lets you retry or cancel.
- Ordinary saves while Settings is open (such as dropping a file or moving a space) no longer write unapplied global previews or staged imports/resets to disk or into the pre-Apply backup, and pending system preferences wait for Apply before taking effect.

## [0.4.1] - 2026-12-13

### Known issues

- The builds are not code-signed yet, so Windows SmartScreen warns before the
  first run.

### Added

- **Pre-release updates**: "Get pre-release updates" on Settings > Updates & About offers pre-releases as well as stable releases, for every check, automatic or not. Off by default.
- **Quick-hide**: the tray's **Quick-hide** entry and a configurable hotkey under **Settings > Hotkeys** hide spaces and loose desktop icons together (with your Startup animations), leaving **Hide spaces** spaces-only. Choose **Settings > DeskSpace > Desktop > Keep loose icons visible** to keep desktop icons visible, or **Never hide** in a space's menu or **View** page to keep chosen spaces on screen; **Peek spaces** temporarily reveals hidden spaces without disturbing Quick-hidden desktop icons, and exiting or crashing restores Explorer's icons cleanly.
- **Fold open modes, compact bar, and title fold button**: folded spaces can now stay closed (**Manual**), unfold temporarily on **Hover** (with configurable delay) or **Single click**, unfold briefly when dragging files over them (~400 ms), and optionally auto-fold after idle inactivity; an open context menu, inline rename, open filter bar, or active drag pauses auto-refold, while right-clicking offers **Unfold (keep open)**. **Compact when folded** shrinks the folded bar into a pill anchored **Left**, **Center**, or **Right**, expands during inline rename, and drags smoothly; title bars show a fold chevron button (`On hover`, `Always`, or `Hidden` under Look > Window > Fold button).
- **Mica backdrop**: added **Mica** (`"wallpaper"`) in Background material settings, sampling and blurring the monitor's desktop wallpaper with light/dark luminosity stabilization and the space's Tint color and opacity on both Windows 11 and Windows 10 (falling back to solid theme tint when Transparency effects are off), updating live on move, resize, display change, or wallpaper change.
- **Distinct Acrylic and Blur backdrops**: on Windows 11 Composition, **Acrylic (frosted)** now adds a subtle frosted noise grain and luminosity veil over the live blur, keeping **Blur** clean and grain-free.
- **Privacy mode and Hide from screen capture**: a space's right-click menu has a **Privacy** submenu, and its View page in Settings a Privacy card. **Privacy mode** blurs the space's icons and shows its names, Details columns, and group headers as plain bars until the pointer is over it; moving into a menu, renaming, or working with the keyboard keeps it revealed, and it hides again shortly after the pointer leaves. No item tooltips show while it is hidden. **Privacy mode for all spaces** (tray menu, Settings > General, or a hotkey) does the same for every space and lens until DeskSpace exits; the desktop's own icons are never hidden. Settings > General also chooses what Privacy mode hides: **Blur icons**, **Hide item names and details**, **Hide titles and tabs** (off by default), and whether pointing at a space shows it. **Hide from screen capture** keeps a space, its shadow, and its animations out of screenshots and screen sharing while it stays on your screen (Windows 10 version 2004 or later; not for desktop-hosted spaces, `--placement desktop-background` or `desktop-foreground`).
- **Scripting verbs**: `deskspace --verb show`, `--verb hide`, `--verb new-space`, and `--verb settings` ask the running DeskSpace to show or hide its spaces, open a new space, or open Settings, so scripts and hotkey tools can drive it; with none running, DeskSpace starts and does it, starting hidden for `hide`. An unknown verb, or a running DeskSpace that refuses or does not answer, ends the command with an error instead of starting a second copy. `--show`, `--new-space`, and `--settings` work as before. `--verb apply-theme <file>` gives All spaces the look in a theme file and keeps it; a space with its own look keeps that. `--verb export-settings <file>` writes DeskSpace's settings to a file, replacing it, and `--verb import-settings <file>` applies a settings file at once, keeping a `.bak` of the previous configuration and leaving Start with Windows and Take over the desktop as they are; a file that does not load ends the command with an error before anything changes.
- **Settings backup and reset**: Settings > DeskSpace > General has a **Backup and reset** card. **Export settings…** saves DeskSpace's settings (theme, grid, fonts, recent colors, hotkeys, animations, and preferences, never your spaces) to a `.deskspace-settings.toml` file; **Import settings…** and **Reset to defaults** preview at once and Cancel undoes them. Apply keeps a timestamped `.bak` of the previous configuration and asks before an import or reset turns Start with Windows or Take over the desktop on or off.

### Changed

- **Spaces hold shortcuts**: a file or folder dropped on a space, or on the taken-over desktop, now gets a shortcut there and stays where it was; a dropped shortcut file still moves in. `Shift` or `Alt` keeps every original, and a right drop on a space offers **Move here** and **Create shortcuts here**. Paste and **Add files…** on a space keep every original too, cut files included. Lenses still take the files themselves. Files already in a space keep working.
- **Edit several items at once**: right-clicking an item that is part of a selection now shows Explorer's menu for every selected item, as Explorer does, so Open, Cut, Copy, Delete, Send to, and Properties act on all of them. Properties opens one merged dialog where shared settings such as Read-only and Hidden change every item at once. `Alt+Enter` opens the same dialog for the selection.
- **Magic lamp** animation effect for Startup/Exit, Delete, and Fold: upgraded with per-scanline cosine Genie S-curve funnels, 3-tap horizontal supersampling, un-squished compact title shrinking with smooth bottom-corner rounding, smooth tail taper without bottom flattening, and tight overlay bounds—compact fold smoothly shrinks the title bar into its anchored pill while the body pours into it, full-width fold pinches the body through a centered genie waist (~24%) into the title bar, and Hide/Show/Delete streams continuously along a curved funnel straight into DeskSpace's tray icon (with primary-taskbar and bottom-edge fallbacks).

### Fixed

- The Debug window's table column headers now follow dark mode.
- Hiding a space releases its filter’s keyboard focus and keeps the query. A space left visible by Quick-hide keeps its focus.
- If the update installer cannot start, DeskSpace restarts with the same configuration and launch options without repeating startup commands.
- Filters stay current when a lens replaces items without changing the count. Enter opens only a visible match.
- If deleting a space stops partway through, DeskSpace keeps the space, tries to return each moved or recycled file, and reports any it cannot put back.
- If DeskSpace cannot back up a newer configuration, it explains the backup failure and stops before it can overwrite settings it does not recognize.

## [0.4.0] - 2026-12-09

### Known issues

- The builds are not code-signed yet, so Windows SmartScreen warns before the
  first run.

### Added

- **Tab groups**: Merge multiple spaces into a single shared frame by dragging
  a title bar onto another space's title bar, or by choosing **Add to group**
  from the space menu. Click tabs or scroll the mouse wheel over the tab bar to
  switch views, drag a tab along the bar to reorder it or pull it off to detach
  it (or choose **Detach tab**), and undo merges, reorders, or detaches with
  `Ctrl+Z`.
- **Filter tabs**: Right-click a folder lens and choose **New filter tab** to
  add a preset tab for Pictures, Documents, Videos, Music, Archives, or
  Installers, or choose **Custom…** to enter your own **Show only** filename
  patterns.
- **Per-space pagination tabs**: Enable an optional tab strip along the
  **Top**, **Bottom**, **Left**, or **Right** edge of any space or lens
  (**Settings > This space > Tabs** or **Tabs** in the space menu) to split
  items across pages automatically or one tab per group without moving files.
- **Smart alignment, auto-gap spacing, and live measuring guides**: Dragging or
  resizing spaces now snaps edges and centers to neighboring spaces, workspace
  margins, and the spacing rhythm already established on your monitor, with live
  alignment lines and pixel gap badges (highlighting matched gaps). Hold `Alt`
  while dragging or resizing to place freely, and toggle snapping or guides in
  **Settings > DeskSpace > Desktop**.
- **Per-space zoom and Explorer view switching**: `Ctrl`+wheel, `Ctrl++`,
  `Ctrl+-`, and `Ctrl+0` zoom the focused space independently from 16 px to
  256 px, can cross smoothly past 16 px through Small icons, List, Details,
  Tiles, and Content views (toggleable under **Settings > DeskSpace > Desktop >
  Zoom**), and display a compact zoom bar anchored above the space.
- **File and folder thumbnails**: Inline Explorer-style previews for images,
  videos, documents, and folders across lenses, normal spaces, and desktop
  takeover in icon views and Tiles. By default this follows Windows Explorer's
  *"Always show icons, never thumbnails"* setting and can also be switched on or
  off per space under **View ▸ File thumbnails** or **Settings > This space >
  View > Thumbnails**.
- **Peek overlay**: Bind a hotkey under **Settings > Hotkeys** (or click
  **Peek spaces** in the tray menu) to bring all spaces above open windows so
  you can launch items or drag files out, then press the hotkey, `Esc`, or click
  outside to return them behind normal windows.
- **Inline search and filter (`Ctrl+F`)**: Press `Ctrl+F` (or choose **Filter
  items…** from the space menu) to filter a space or lens live from a compact
  search bar below the title bar without moving files or altering saved
  arrangements, with arrow-key navigation and `Esc` to restore everything.
- **OneDrive sync status across all views**: Lenses inside a OneDrive folder now
  offer a **Status** column in Details (shown automatically on new OneDrive
  lenses) as well as inline cloud availability icons next to item labels in all
  other views, without downloading online-only files. Inline icons can be
  toggled per lens under **Settings > Folder > Show sync status**.
- **Smart lenses**: Filter a lens to show only items modified within the last
  day, week, 30 days, or year and optionally limit it to the top 10–500 items,
  making it easy to keep a "newest downloads" lens that updates automatically.
- **Go to lens folder**: When browsed into a subfolder inside a lens,
  right-click the space and choose **Go to lens folder** to jump straight back to
  the lens's root folder.
- **Clearer missing and offline folder states**: Lenses pointing at deleted
  folders or disconnected network shares now display distinct Explorer warning
  icons and clearer `"Folder not found"` / `"Network location not available"`
  messages.
- **Magic lamp and Black hole animations**: Added two new effects for
  Startup/Exit, Delete, and (for Magic lamp) Fold.

### Changed

- Lenses with **Show only** filter patterns and no custom icon now display a
  magnifier icon in the title bar so filtered views are easy to tell apart from
  regular folder lenses (missing or offline folders still show their warning
  icon).

### Fixed

- Window grid snapping now scales consistently by monitor DPI rather than
  per-space icon size, so spaces with different views or zoom levels align cleanly
  on the same desktop grid.
- Deleting a tab inside a tab group now updates the surviving tabs immediately
  without playing a delete animation over the group, active tab icons and labels
  stay clipped cleanly inside scrolling tab bars, active tabs have sharper
  contrast and borders in light mode, and hidden tabs no longer affect new-space
  placement or keep stale hover highlights.
- Clicking a scope in Settings now refreshes the categories rail, page header,
  and banners immediately without requiring an extra click.
- OneDrive folders set to **Free up space** now reliably report as online-only
  rather than available on this device, without triggering file downloads.
- Drop-down lists in Settings and the Debug window stay open reliably during
  refreshes and wheel scrolling, and long drop-down lists now include a vertical
  scrollbar.
- Eliminated brief flickering on spaces during `Win+D` (Show Desktop) and
  ensured spaces, shadows, and desktop takeover re-anchor cleanly when waking
  from sleep.
- Holding `Shift` while dragging files over a folder lens now accurately switches
  to the "not allowed" drop cursor.
- Update prompts and confirmation dialogs now stay centered on the active monitor
  even when Settings is closed or minimized, or after moving across displays.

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

[Unreleased]: https://github.com/generalchad/Plinth/compare/v0.4.2...HEAD
[0.4.2]: https://github.com/generalchad/Plinth/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/generalchad/DeskSpace/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/generalchad/DeskSpace/compare/v0.3.2...v0.4.0
[0.3.2]: https://github.com/generalchad/DeskSpace/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/generalchad/DeskSpace/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/generalchad/DeskSpace/compare/v0.2.4...v0.3.0
[0.2.4]: https://github.com/generalchad/DeskSpace/compare/v0.2.3...v0.2.4
[0.2.3]: https://github.com/generalchad/DeskSpace/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/generalchad/DeskSpace/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/generalchad/DeskSpace/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/generalchad/DeskSpace/releases/tag/v0.2.0
