<div align="center">
  <img src="docs/media/logo.png" alt="Plinth logo" width="96" height="96">
  <h1>Plinth</h1>
  <p><strong>A fast, native, offline desktop organizer for Windows 10 and 11.</strong></p>
  <p>
    <a href="https://github.com/generalchad/Plinth/releases/latest"><img src="https://img.shields.io/github/v/release/generalchad/Plinth?style=flat-square" alt="Latest release"></a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011%20(x64)-0078D4?style=flat-square" alt="Windows 10 and 11 x64">
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=flat-square" alt="Apache-2.0 license"></a>
    <a href="https://github.com/generalchad/Plinth/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/generalchad/Plinth/ci.yml?branch=main&style=flat-square&label=CI" alt="CI status"></a>
  </p>
  <p>
    <a href="#features">Features</a> &middot;
    <a href="#download">Download</a> &middot;
    <a href="#controls">Controls</a> &middot;
    <a href="#build-from-source">Build</a> &middot;
    <a href="#documentation">Docs</a>
  </p>
  <p>
    <img src="docs/media/hero-desktop.png" alt="Plinth organizing desktop apps, quick-access tiles, and a live Projects folder lens with Windows 11 acrylic blur" width="100%">
  </p>
</div>

Plinth groups desktop icons into movable, frosted-glass **spaces** and mirrors any folder on your PC as a live **lens**. Written in Rust directly on Win32 and Direct2D, it starts fast, stays quiet at idle, and works completely offline without telemetry or background services.

> **Status:** Early but usable. Core spaces, lenses, themes, and settings are in place; see [`ROADMAP.md`](docs/ROADMAP.md) for upcoming work such as auto-hide, multi-page layouts, and snapshots.

## Why Plinth

- **Native performance.** Built directly on Win32, Direct2D, and DirectWrite with no web view or JavaScript runtime.
- **Private and offline.** No accounts, analytics, or telemetry. Network access happens only when you check for updates or accept the one-time Fluent icon download.
- **At home on Windows 11.** Uses Windows 11 acrylic blur, rounded corners, dark and light themes, and Explorer's native file dialogs and context menus.
- **Your files stay put, with full undo.** A space holds shortcuts to your files, which stay where they are; a lens shows a real folder's files. Move, rename, delete, or reorder with `Ctrl+Z` / `Ctrl+Y` undo and redo.

## Features

### Spaces

Organize shortcuts to your apps, files, and folders into clean containers anywhere on your desktop. Drag title bars to move (with magnetic alignment, automatic gutter-distance matching, and live measuring guides; hold `Alt` to place freely), drag edges to resize, lock a layout in place, or fold spaces into full-width bars or compact title pills—unfolding temporarily on hover, click, or file drag-over, or permanently with **Unfold (keep open)**.

- **Shortcuts, not moves.** Dropping a file or folder into a space adds a shortcut to it and leaves the original where it is; a dropped shortcut file moves into a shared local store. Drop onto a lens to move files into its folder.
- **Space icons and per-space looks.** Match Fluent UI icons automatically from space names or pick your own while renaming. Customize colors, acrylic/blur/Mica/solid/clear backdrops, borders, shadows, and fonts globally or per space.
- **Privacy mode and screen-capture hiding.** Privacy mode blurs a space's icons and turns its names into plain bars until you point at it; turn it on per space, or for every space from the tray or a hotkey, and choose in Settings whether it also hides titles and tabs. *Hide from screen capture* keeps a space out of screenshots and screen sharing while it stays on your screen.
- **Desktop takeover.** Plinth draws loose desktop icons by default and respects your saved preference. To leave icons with Explorer, clear *Take over the desktop* in Settings > Plinth > Desktop and click Apply. Closing Plinth restores Explorer's icons, and `plinth-watchdog.exe` restores them if the app exits unexpectedly.

### Lenses and Explorer views

Create a **lens** from any folder to mirror its live contents directly on your desktop without moving a single file. Browse subfolders in place, filter files with include/exclude patterns, make a smart lens that shows only the newest items or those changed recently, and switch views at any time while keeping your sort order and status bar.

- Supports Explorer's eight views: **Extra large**, **Large**, **Medium**, and **Small icons**, **List**, **Details** (with resizable, reorderable columns, plus OneDrive **Status** on OneDrive lenses), **Tiles**, and **Content**, with inline OneDrive availability icons across views on OneDrive lenses.
- Shows Explorer-style thumbnails for images, videos, documents, and folders across lenses, normal spaces, and the taken-over desktop in icon views and Tiles; toggle per space from **View ▸ File thumbnails** or **Settings > This space > View > Thumbnails** (**Automatic** follows Windows' *"Always show icons, never thumbnails"* setting).
- Sort by Name, Date modified, Type, Size, or Date created; group items under collapsible headers; or tighten rows with Compact view.

<p align="center">
  <img src="docs/media/lenses-views.png" alt="Three live Plinth lenses showing the same folder in Details, Tiles, and Grouped icon views" width="100%">
</p>

### Native animations

Smooth animations accompany hiding, showing, startup, exit, deleting, and folding. Effects honor Windows' *Animation effects* setting and include **Burn**, **Scroll**, **Magic lamp**, **Black hole**, **Roll**, **Fade**, **CRT**, **Dissolve**, **Pixelate**, **Fly**, **Gradient**, and **Bounce**—and pressing your toggle hotkey mid-way reverses the animation cleanly.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/media/demo-burn.gif" alt="Plinth Burn animation showing spaces burning away with flames and smoke and un-burning back in" width="100%"><br>
      <strong>Burn</strong> &mdash; seeded fire spread, embers, and rising smoke
    </td>
    <td align="center" width="50%">
      <img src="docs/media/demo-scroll.gif" alt="Plinth Scroll animation curling spaces smoothly into their title bar and unrolling them" width="100%"><br>
      <strong>Scroll</strong> &mdash; shaded page curl on show, hide, and fold
    </td>
  </tr>
</table>

### Settings and themes

Open Settings from the tray icon or `Alt+Enter` to adjust every option with live preview. Changes are organized clearly by scope (**Plinth**, **All spaces**, and each individual space), and the custom color picker includes an eyedropper and recent colors. Save and share any space's look as a `.plinth-theme.toml` theme file (legacy `.deskspace-theme.toml` files also load). Export all of Plinth's settings to a `.plinth-settings.toml` file (legacy `.deskspace-settings.toml` files also import), import them on another PC, or reset them to their defaults, without touching your spaces; scripts can do the same with `plinth --verb export-settings <file>` and `--verb import-settings <file>`.

<p align="center">
  <img src="docs/media/settings-window.png" alt="Plinth Settings window showing grouped scopes, theme controls, and color picker swatches" width="90%">
</p>

## Download

Requires **Windows 10 or 11 (x64)**. Acrylic blur requires Windows 10 1803 or newer; rounded corners require Windows 11.

Download the latest release from the [Releases page](https://github.com/generalchad/Plinth/releases/latest):

| Package | File | Notes |
|---------|------|-------|
| **Installer** *(recommended)* | `plinth_<version>_x64-setup.exe` | Per-user install with Start menu entry, uninstaller, and signed in-app auto-updates. |
| **Portable ZIP** | `plinth-v<version>-x86_64-pc-windows-msvc.zip` | Extract anywhere and run `plinth.exe` (keep `plinth-watchdog.exe` beside it). Verify with the `.sha256` file. |

> **Note:** Releases are not code-signed yet while SignPath Foundation approval is pending (see [`CODE_SIGNING_POLICY.md`](CODE_SIGNING_POLICY.md)), so Windows SmartScreen may warn on first launch. Choose **More info**, then **Run anyway**.

## Controls

### Mouse and space actions

| Action | Result |
|--------|--------|
| Drag title bar / edge | Move or resize a space |
| Double-click title bar or click fold chevron | Fold or unfold a space (temporarily open spaces fold right back closed) |
| Right-click a space | Undo/redo, fold, rename, lock, Never hide (during Quick-hide), Privacy mode or hiding from screen capture, fit to contents, add shortcuts or files, view/tabs/sort/group, add to a tab group or detach a tab, create space or lens, or open Settings |
| Right-click an item | Explorer's menu for that item, or for every selected item when it is one of them (select several with `Ctrl` or `Shift` + click); Properties then edits them all at once, such as Read-only or Hidden |
| Right-click a lens > New filter tab | Add a tab on the same folder showing only pictures, documents, videos, music, archives, or installers, or your own patterns with Custom… |
| Click or wheel on a tab group's title bar | Show another space of the group; drag the free bar beside the tabs to move the group |
| Drag a space's title onto another space's title bar | Merge them into one tab group, the tab landing where the mark shows |
| Drag a group's shown tab | Along the bar to reorder it, or off the bar to detach it as its own space; Esc cancels |
| Click or wheel on a space tab strip | Switch pages when per-space tabs are enabled (wheel over the body also turns pages in Fit mode) |
| Mouse wheel | Scroll items vertically |
| `Shift` + wheel (or tilt wheel) | Scroll Details columns sideways |
| Click, drag, or right-click a Details header | Sort by a column, reorder or resize columns, size to fit, or choose shown columns (OneDrive lenses add **Status**) |
| `Ctrl` + wheel | Scale the focused or hovered space (16–256 px, optionally crossing into Explorer's Small icons, List, Details, Tiles, and Content views), or scale the desktop when no space is active |
| Drag files onto a space | A shortcut file moves in; any other file or folder gets a shortcut and stays where it is (`Shift` or `Alt` keeps every original; right-drag chooses). On a lens, files move into its folder (`Alt` creates a shortcut; right-drag chooses) |
| Double-click folder in a lens | Browse subfolder in place (use title-bar Back button, `Backspace`, or space menu **Go to lens folder** to return) |
| Left-click / right-click tray icon | Open Settings (left-click) or access Undo, Redo, Show/Hide, Quick-hide, Peek spaces, Privacy mode for every space, New space, New lens, Update check, and Exit |

### Keyboard shortcuts

Shortcuts apply while a space or the desktop is active.

| Shortcut | Action |
|----------|--------|
| `Ctrl+Alt+D` | Show or hide all spaces (customizable in Settings > Hotkeys; Quick-hide, Peek spaces, and Privacy mode can also be bound there) |
| `F2` | Rename selected item, or space title when nothing is selected (click the title icon while renaming to pick an icon) |
| `Enter` / `Escape` | Open selected item / clear selection |
| `Alt+Enter` | Open Properties for the selected items (one dialog for all of them), or Plinth Settings |
| `Delete` / `Shift+Delete` | Send selected items to Recycle Bin / permanently delete |
| `Ctrl+X` / `Ctrl+C` / `Ctrl+V` | Cut, copy, and paste items |
| `Ctrl+Z` / `Ctrl+Y` | Undo and redo layout, view, and file actions |
| `Ctrl+A` / `F5` / `Shift+F10` | Select all / refresh / open context menu |
| `Ctrl+F` | Filter items inline in the current space's title bar (also via the space menu's "Filter items…", or by typing directly when **Type to filter items** is enabled in Settings > Plinth > Desktop) |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom icons in or out on the focused space (or desktop), or reset to the default icon size |
| `Ctrl+Shift+1` .. `Ctrl+Shift+8` | Switch between Extra large, Large, Medium, Small icons, List, Details, Tiles, and Content |
| Arrow keys / typing / `Home` / `End` | Navigate selection, jump by name, or scroll |

## Configuration and CLI

Settings live in `%APPDATA%\Plinth\Plinth\config\plinth.toml`, and dropped files are stored in `%LOCALAPPDATA%\Plinth\Plinth\data\storage`. On first launch, Plinth automatically copies any existing DeskSpace configuration, stored shortcuts, cached icons, and packs without modifying the original DeskSpace files. Passing `--config <FILE>` keeps both the settings file and its `storage` folder beside that file for isolated testing. Older configs upgrade automatically on load.

<details>
<summary>Command-line options</summary>

```text
--config <FILE>          Path to an explicit configuration file
--placement <PLACEMENT>  top-level | desktop-background | desktop-foreground
                         (desktop-hosted spaces are opaque, with no blur,
                         and cannot hide from screen capture;
                         defaults to top-level)
--reset                  Ignore the saved configuration and start fresh
--hidden                 Start with spaces hidden
--show                   Ask the running instance to show its spaces, or start
                         with the spaces shown when none is running
--new-space              Ask the running instance for a new space, or start
                         with one when none is running
--settings               Ask the running instance to open settings, or start
                         with them open
--verb <VERB> [ARGS]...  Send a verb to the running instance, or start and do
                         it when none is running, such as show or new-space
                         (see Scripting below)
--no-icons               Do not populate spaces from the desktop folder
--click-through          Make spaces click-through (display only)
-v, --verbose            More logging: -v debug, -vv trace (RUST_LOG overrides)
```

Development inspection flags (`--on-top`, `--takeover`, `--takeover-layer`) are also available for testing appearance and desktop layering.

</details>

### Scripting

Scripts, shortcuts, and hotkey tools can drive Plinth with `plinth --verb <verb> [arguments]`. The verb goes to the Plinth already running for the same settings file, and the command exits; when none is running, Plinth starts and does it. Add `--config <FILE>` to reach a test copy instead. Plinth is a windowed program, so PowerShell does not show what it prints; to list every verb with its arguments, run `plinth.exe --help | more` in Command Prompt.

```powershell
# The installer puts Plinth here; for the portable ZIP, use your own folder.
$plinth = "$env:LOCALAPPDATA\Plinth.App\plinth.exe"

# Hide or show the spaces, open a new space under the pointer, or open Settings.
& $plinth --verb hide
& $plinth --verb show
& $plinth --verb new-space
& $plinth --verb settings

# Give All spaces a saved look; a space with its own look keeps it.
& $plinth --verb apply-theme "$HOME\Documents\night.plinth-theme.toml"

# Back up the settings, then apply them on another PC.
& $plinth --verb export-settings "$HOME\Documents\my-desk"
& $plinth --verb import-settings "$HOME\Documents\my-desk.plinth-settings.toml"

# With Plinth running, wait to learn whether the verb worked; any error goes to
# the file. With none running, this would start Plinth and wait until it quits.
$run = Start-Process $plinth -ArgumentList '--verb', 'show' -Wait -PassThru `
    -RedirectStandardOutput "$env:TEMP\plinth-verb.log"
if ($run.ExitCode -ne 0) { Get-Content "$env:TEMP\plinth-verb.log" }
```

The exit code is 0 when Plinth took the verb. It is 1 when the verb is unknown, its arguments are wrong, a theme or settings file to load does not load, or the running Plinth refused the verb or did not answer within 5 seconds. A relative path is read from the script's current folder. `export-settings` replaces the file, adding `.plinth-settings.toml` when the name lacks it. `import-settings` applies the file at once and keeps a copy of the old settings beside them, but leaves **Start with Windows** and **Take over the desktop** as they are. When Settings is open, an import or a theme shows there instead, for you to Apply or Cancel.

## Build from source

Install [rustup](https://rustup.rs) with the Windows MSVC toolchain. `rust-toolchain.toml` pins the exact Rust version automatically, with no extra system dependencies.

```powershell
cargo build --release
cargo run -p plinth-app -- --no-icons
```

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for the development loop, test suite, and quality checks.

### Project layout

| Crate | Responsibility |
|-------|----------------|
| [`crates/plinth-core`](crates/plinth-core) | Pure domain model, views, sorting, and layout logic (no Windows code) |
| [`crates/plinth-config`](crates/plinth-config) | Reading, writing, and migrating the TOML configuration |
| [`crates/plinth-platform`](crates/plinth-platform) | Win32, Direct2D, DWM, shell integration, tray, menus, and settings UI |
| [`crates/plinth-update`](crates/plinth-update) | Signed update checking, download, and installation |
| [`crates/plinth-app`](crates/plinth-app) | Application binary, CLI, event loop, and crash-recovery watchdog |

## Documentation

| File | Contents |
|------|----------|
| [`ENGINEERING.md`](docs/ENGINEERING.md) | Engineering rules, commands, and Win32 gotchas |
| [`CONTEXT.md`](docs/CONTEXT.md) | Architecture and current behavior (authoritative) |
| [`ROADMAP.md`](docs/ROADMAP.md) | The plan, milestones, and the feature index |
| [`TASKS.md`](docs/TASKS.md) | Open, one-commit work items and the on-screen check list |
| [`TOOLS.md`](docs/TOOLS.md) | Agent tools, scripts, diagnostics, and how to find a hang |
| [`docs/archive/`](docs/archive/) | Finished tasks and the progress log up to v0.2.0 (history) |
| [`CHANGELOG.md`](CHANGELOG.md) | Notable changes in each release |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | How to report bugs and contribute changes |
| [`AGENTS.md`](AGENTS.md) | A brief for automated agents (points to the above) |
| [`RELEASING.md`](RELEASING.md) | How to cut a release, and the versioning policy |
| [`CODE_SIGNING_POLICY.md`](CODE_SIGNING_POLICY.md) | Code signing policy and download verification (SignPath Foundation) |
| [`SECURITY.md`](SECURITY.md) | Supported versions and how to report a vulnerability privately |
| [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) | The Contributor Covenant this project follows |

## Contributing

Contributions are welcome. Start with [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`ENGINEERING.md`](docs/ENGINEERING.md). Report security vulnerabilities privately per [`SECURITY.md`](SECURITY.md), and follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

Copyright 2026 Timothy W. Brown. Licensed under the Apache License, Version 2.0; see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
