# DeskSpace

DeskSpace is a free and open-source desktop organizer for Windows. It groups your desktop icons into movable boxes called
*spaces* that you can arrange, resize, and style on a per-space basis. Spaces fit right in on
Windows 11, with translucent, softly blurred backgrounds and rounded corners.
DeskSpace is a native app that works offline: no browser engine, no background
service, and most importantly: no tracking or telemetry. The only network
access is the update check, which runs when you choose "Check for updates…" or,
if you turn it on in Settings, about once a day, and the space icons' one-time
icon-set download, which asks first (Settings > General, "Icon downloads"). You
can also let the installed version install updates on its own while you are
away. Both ask GitHub and send nothing about you or your files.

Spaces hold desktop items and shortcuts, and *lenses* show the live contents
of a folder. Other planned features include
auto-hiding, multiple pages, and saved layouts; see
[`ROADMAP.md`](docs/ROADMAP.md) for the full plan.

Status: early but usable. Spaces, desktop items, and the tray, menus, and
settings window are in place; some behaviors are still being checked. This is
not a finished product yet.

## Features

- **Spaces.** Movable, resizable, lockable boxes for your desktop icons, each
  with its own title bar. Fold a space up to just its title when you need room.
- **Real files.** Everything in a space is a real file. Dropping something into
  a space moves the file into a private store (nothing is copied), so items can
  move between spaces without being duplicated.
- **Familiar item controls.** Click, Ctrl+click, Shift+click, and drag a box to
  select; drag items in, out, and between spaces with a picture of what you are
  moving; cut, copy, and paste; delete to the Recycle Bin; rename in place; and
  hover for details. Icons keep their shortcut arrows and badges.
- **Optional desktop takeover** (off by default; turn on "Take over the
  desktop" in Settings > Desktop). DeskSpace can hide Explorer's own desktop icons
  and draw them itself for a consistent look. Closing DeskSpace puts them back,
  and a small helper (`deskspace-watchdog.exe`, kept beside `deskspace.exe`)
  puts them back if it crashes.
- **Themes.** All spaces share one look by default, and you can customize a
  single space without changing the rest. Settings > Fonts chooses the
  family, size, and weight of each kind of text in a space.
- **Control center.** A tray icon, right-click menus, keyboard shortcuts, and a
  settings window where every option can be changed and previewed live. Its
  scopes pane lists DeskSpace itself, All spaces (the look they share), and
  every space, showing each space's kind as a
  symbol or its own icon.

## Install

DeskSpace runs on Windows 10 or 11 (x64). Blur needs Windows 10 1803 or newer;
rounded corners need Windows 11.

Download the latest release from the
[Releases page](https://github.com/generalchad/DeskSpace/releases/latest):

- **Installer**: `deskspace_<version>_x64-setup.exe`. It adds a Start menu
  entry and an uninstaller, and the in-app updater can install new versions.
- **Portable**: `deskspace-v<version>-x86_64-pc-windows-msvc.zip`. Unzip it
  anywhere and run `deskspace.exe`; keep `deskspace-watchdog.exe` beside it.
  Compare the zip with its `.sha256` file to check the download.

DeskSpace is not yet code-signed, so Windows SmartScreen may warn about an
unrecognized app; choose "More info", then "Run anyway".

## Build from source

You need [rustup](https://rustup.rs) with the MSVC toolchain; it installs the
pinned Rust version from `rust-toolchain.toml` on the first build. There are no
other system dependencies.

```
cargo build --release
cargo run -p deskspace-app -- --no-icons
```

[`CONTRIBUTING.md`](CONTRIBUTING.md) covers the development loop, tests, and
checks.

### Command-line options

```
--config <FILE>          Path to an explicit configuration file
--placement <PLACEMENT>  top-level | desktop-background | desktop-foreground
                         (desktop-hosted spaces are opaque, with no blur;
                         defaults to top-level)
--reset                  Ignore the saved configuration and start fresh
--hidden                 Start with spaces hidden
--show                   Ask the running instance to show its spaces, or start
                         with the spaces shown when none is running
--new-space              Ask the running instance for a new space, or start
                         with one when none is running
--settings               Ask the running instance to open settings, or start
                         with them open
--no-icons               Do not populate spaces from the desktop folder
--click-through          Make spaces click-through (display only)
-v, --verbose            More logging: -v debug, -vv trace (RUST_LOG overrides)
```

The hidden development flags `--on-top`, `--takeover`, and `--takeover-layer`
help inspect the look and the desktop layer.

## Controls

- Drag a space title bar to move it; drag an edge or corner to resize it. The
  wheel scrolls a space whose items do not fit, Shift+wheel or the tilt wheel
  scrolls a Details space's columns sideways, and Ctrl+wheel changes the icon
  size: under "Match
  Explorer's display" (the default) it resizes the
  desktop's own icons and the spaces together, as Ctrl+wheel on the desktop
  does; under "Custom" it changes DeskSpace's icon size. On a space showing
  one of Explorer's views (Extra large icons through Content), Ctrl+wheel,
  Ctrl+Plus, and Ctrl+Minus step through those views instead, and Ctrl+0
  returns to "Custom icon size". A pop-up at the top
  of the screen shows the size as a percentage, with buttons to zoom out, zoom
  in, and reset to 100 %.
- A new space (from any menu or the hotkey) opens on the screen you clicked
  or pointed at, to the right of the top row of spaces there, lined up with
  them and spaced like them. When that row is full it goes to the next row,
  or a new row underneath. New spaces start with the defaults on Settings >
  All spaces > New spaces: title, size, lock, icon, and view.
- Double-click a space title bar to fold or unfold it (animated; Settings >
  Animations sets the speed). Right-click a space for
  undo, redo, fold, rename, lock, fit to contents, new shortcut, appearance,
  sort, delete, new space, new lens, settings, hide/show spaces, and exit. "New shortcut"
  lists your installed apps (Store apps included) to tick and add,
  opens "Custom shortcut…" to type or browse to any file, folder, program, or
  web address, pastes a shortcut to what you copied in Explorer ("Paste
  shortcut"), or moves files you pick ("Add files…"). In Settings, a space's
  "Items" page shows a preview of the space: click an item's ✕ to delete
  it, or the + tile to add a shortcut.
- "New lens…" (in a space's menu, the tray menu, and the desktop menu) asks
  for a folder and opens a lens on it: a space that shows what is in the
  folder and follows changes made in Explorer. Dropping, pasting, or adding
  files or shortcuts on a lens puts them in its folder (Explorer asks before
  replacing a file, and "Copy here" copies); deleting an item from a lens
  sends its file to the Recycle Bin. Deleting a lens leaves the folder and
  its files where they are. A lens whose folder is gone says so, and a very
  large folder stops at the screen edge and scrolls. Change folder… to the
  folder a lens already shows keeps its items, and a lens cannot point into
  DeskSpace's storage. Double-click a folder in a lens to show it in
  place; the title names the folders below the lens's own, and a restart
  or "Change folder…" returns to the lens's folder. Right-click a lens to
  open the folder it shows, change its folder, or choose its order and
  show hidden files. New lenses start with the defaults on Settings >
  All spaces > New lenses. Hover a lens's title to see the folder it shows. Its
  Folder page in Settings also filters it: "Show
  only" (`*.pdf; *.docx`) lists only matching files, and "Hide" leaves out
  matching files and folders. A lens keeps its size as its folder changes
  and scrolls; the page's "Resize to fit when contents change" lets it
  resize in the icon views instead.
- "Sort by" (in a space's menu) is Explorer's menu: Name, Date modified,
  Type, Size, and Date created, then Ascending or Descending, then Folders
  first and Keep sorted. Names sort the way Windows does, so `file2` comes
  before `file10`. A normal space sorts once, or holds the order as
  items come and go once Keep sorted is on; a lens always holds it.
  "Folders first" stands in both directions.
- "Group by" (in a space's menu) groups its items under headers, as Explorer's
  does: by Name, Date modified, Type, Size, or Date created. Click a header to
  fold or open its group.
- View ▸ "Compact view" tightens the rows of Small icons, List, Details, Tiles,
  and Content, as Explorer's does.
- View ▸ "File name extensions" shows or hides extensions for that space;
  Settings > View also offers Automatic, Show, or Hide.
- A space can show Explorer's status bar: the item and selection counts, the
  selected files' size, and two view buttons. Settings > View toggles it, and
  it is on for new lenses. Changing a space's view keeps its sort rule,
  direction, Keep sorted, and status bar.
- In Details, right-click the header to choose which columns show or choose
  "Size all columns to fit", drag a divider to resize a column, and drag a
  header to reorder it (Esc cancels either; Name stays first). Click a header
  to sort by it.
- Click an item to select it (Ctrl+click toggles, Shift+click selects a range,
  drag empty space for a box selection, Ctrl+A selects all). Drag a selection to
  rearrange it in a space (not one that keeps sorted), or out to another space,
  a folder, an app, or the desktop.
- When Explorer's desktop shows item check boxes, each item gets one: with
  auto-check-select, hover shows the box and the tick mirrors the selection,
  and clicking an item ticks it and unticks the others; with independent
  boxes, clicking a box toggles a tick that stays through an empty-space or
  desktop click, and Delete, Cut, Copy, and drag act on the ticked items.
  Ctrl+click ticks several.
- Double-click an item to open it; right-click for Explorer's context menu,
  with DeskSpace's Rename and "Fit to contents" on top (Fit is greyed when the
  space cannot fit). Right-clicking an item in a multi-selection keeps the
  selection, and Explorer's Delete there sends the item to the Recycle Bin.
  Dragging an item onto the desktop takes it out of the space (with the
  desktop takeover on, it opens a new space instead). Click a selected item
  again (slowly) to rename it; loose icons on the taken-over desktop rename
  the same ways.
- With the desktop takeover on, right-click an empty spot of the desktop for
  the classic desktop menu (View, Sort by, New, Personalize, ...; on
  Windows 11 the one "Show more options" opens) with New space, New lens,
  DeskSpace settings, and hide/show spaces on top.
- `Ctrl+X` / `Ctrl+C` / `Ctrl+V` cut, copy, and paste items, and `Ctrl+Z` /
  `Ctrl+Y` undo and redo while a space is current. Undo covers layout and
  view changes, file moves and renames, deletes (restored from the Recycle
  Bin), copies, pastes, new shortcuts, and a lens's sort, hidden files,
  folder, and creation. `Delete` sends the selection to the Recycle Bin
  (Shift+Delete removes it for good).
- `F2` renames the selected item, or the current space's title when no item is
  selected. On a lens, the title is a nickname; clear it and press `Enter` to
  show the folder's name again. While a space's title is being renamed, click
  its icon to choose another one: a space with no icon shows a placeholder to
  click. A space with an automatic icon follows its name ("Email" gets a mail
  icon, "Artcraft" a paint brush), and Settings > General's "Suggest icons"
  fills in the spaces that have none, after asking once. `Alt+Enter` opens the
  selected item's Properties, or DeskSpace Settings when no item is selected.
  `Enter` opens the selected item, `Escape` clears the selection, `F5`
  refreshes the spaces, and the Menu key or `Shift+F10` opens the context
  menu. `Ctrl+Plus` and `Ctrl+Minus` make the
  icons larger and smaller, `Ctrl+0` resets them to 100 %, and `Ctrl+Shift+1`
  through `Ctrl+Shift+8` pick Extra large, Large, Medium, or Small icons, List,
  Details, Tiles, or Content.
- The arrow keys move the selection (Shift extends it, Ctrl moves only the
  focus), typing a name jumps to it, and `Home` / `End` / `PageUp` /
  `PageDown` scroll the space.
- In a lens showing a subfolder, the Back button at the left of its title
  bar, `Backspace`, `Alt+Left`, `Alt+Up`, and the mouse's back button go to
  the parent folder, never above the lens's own folder.
- Drag files from Explorer or the desktop onto a space to move them into it;
  hold Shift to leave them where they are, or Alt to add a shortcut instead.
  Over a lens, Shift (keep in place) is refused, and dragging an item from a
  lens onto a normal space moves its file there.
  A right drag onto a space opens a menu to move or copy the files, create
  shortcuts to them, or just show them; a right drag out of a space to
  Explorer or the desktop shows the shell's own menu.
  Apps dragged from the Start menu or the taskbar become shortcuts.
- With the desktop takeover on, dropping anything on the desktop itself opens
  a new space there with it, an item dragged out of another space included.
- Hiding the spaces (tray, space menu, or hotkey) hides only the spaces; with
  the desktop takeover on, your loose desktop icons stay visible. Hiding and
  showing are animated (a roll by default); pick the effect and its speed
  under Settings > Animations, where the first card also animates new spaces and
  the spaces appearing at startup (one after another by default) and
  leaving at exit, before Explorer's icons come back (within 2 s). Delete
  and Fold have their own cards; deleting plays the first card's effect by
  default. Press the hotkey again mid-way and the animation turns around.
  DeskSpace follows Windows' "Animation effects" switch: with it off,
  nothing animates.
- The tray icon opens Settings on left-click (or keyboard select) and offers
  Undo, Redo, Settings, hide/show spaces, new space, new lens, check for
  updates, and exit on right-click.
- Settings > Theme & colors saves a space's whole look to a theme file and loads one
  with "Save theme…" and "Load theme…". A theme carries the colors, border,
  shadow, icon size and spacing, and labels; the Theme list shows the
  `.deskspace-theme.toml` files in the `themes` folder beside your settings
  file (reopen Settings to see a theme you just saved). A load is a preview,
  so Cancel puts the old look back.
- Press `Ctrl+Alt+D` to hide or show the spaces. The Hotkeys settings page
  changes it and can also bind keys for a new space and for Settings. While
  spaces are hidden, the desktop's right-click menu (under "Show more options"
  on Windows 11) has "Show DeskSpace spaces".

## Configuration

Settings are saved to a TOML file in your user profile
(`%APPDATA%\DeskSpace\DeskSpace\config\deskspace.toml`). Files dropped into
spaces are moved into a shared store
(`%LOCALAPPDATA%\DeskSpace\DeskSpace\data\storage`). Passing an explicit
`--config <FILE>` puts both the settings and a `storage` folder next to that
file, so a scratch profile never touches your real data.

Every setting can also be changed in the settings window, so you never have to
edit the file by hand. Older settings files are upgraded on load, and an
unreadable file is backed up before defaults are used.

## Project layout

```
crates/deskspace-core      The data model and layout logic (no Windows code)
crates/deskspace-config    Reading, writing, and upgrading the settings file
crates/deskspace-platform  The Windows layer: windows, drawing, tray, menus,
                           and the settings window
crates/deskspace-update    Checking for, downloading, and installing updates
crates/deskspace-app       The program itself: the command line, event
                           handling, and the crash helper
```

The platform is the only crate that talks to Windows, and the parts that do not
(the model, layout, and settings) stay free of it. The app describes what to
show and the platform turns that into windows and pixels.

## Documentation

| File | Contents |
|------|----------|
| [`ENGINEERING.md`](docs/ENGINEERING.md) | Engineering rules, commands, and gotchas |
| [`CONTEXT.md`](docs/CONTEXT.md) | Architecture and current behavior (authoritative) |
| [`ROADMAP.md`](docs/ROADMAP.md) | The plan, milestones, and the feature index |
| [`TASKS.md`](docs/TASKS.md) | Open, one-commit work items and the on-screen check list |
| [`TOOLS.md`](docs/TOOLS.md) | Agent tools, scripts, diagnostics, and how to find a hang |
| [`docs/archive/`](docs/archive/) | Finished tasks and the progress log up to v0.2.0 (history) |
| [`CHANGELOG.md`](CHANGELOG.md) | Notable changes in each release |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | How to report bugs and contribute changes |
| [`AGENTS.md`](AGENTS.md) | A brief for automated agents (points to the above) |
| [`RELEASING.md`](RELEASING.md) | How to cut a release, and the versioning policy |
| [`SECURITY.md`](SECURITY.md) | Supported versions and how to report a vulnerability privately |
| [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) | The Contributor Covenant this project follows |

## Contributing

Contributions are welcome. [`CONTRIBUTING.md`](CONTRIBUTING.md) explains how to
set up, find a task, and submit a change; [`ENGINEERING.md`](docs/ENGINEERING.md)
has the engineering rules. Please report security problems privately as described in
[`SECURITY.md`](SECURITY.md), and follow the
[Code of Conduct](CODE_OF_CONDUCT.md).

## License

Copyright 2026 Timothy W. Brown. Licensed under the Apache License, Version 2.0;
see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
