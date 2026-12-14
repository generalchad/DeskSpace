<div align="center">
  <img src="docs/media/logo.png" width="80" height="80" alt="">
  <h1>Plinth</h1>
  <p><strong>Group your shortcuts, keep folders in view, and find files right on your Windows desktop.</strong></p>
  <p>
    <a href="LICENSE"><img alt="License: Apache 2.0" src="https://img.shields.io/badge/license-Apache%202.0-236548?style=flat-square"></a>
    <a href="https://github.com/generalchad/Plinth/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/generalchad/Plinth?style=flat-square&amp;label=release&amp;color=4154ab"></a>
    <img alt="Platform: Windows 10 and 11, x64" src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20x64-0067b8?style=flat-square">
  </p>
  <p>
    <a href="https://github.com/generalchad/Plinth/releases/latest"><strong>Download for Windows</strong></a> ·
    <a href="#theme-gallery">Themes</a> ·
    <a href="#usage--shortcuts">Shortcuts</a> ·
    <a href="#build-from-source">Build from source</a>
  </p>
  <!-- Hero media slot. Keep the light and dark captures at the same aspect ratio. -->
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/media/plinth-dark.png">
    <img src="docs/media/plinth-light.png" width="100%" alt="Plinth on Windows with Apps and Quick access spaces beside a live project folder with tabs for documents and recent files">
  </picture>
</div>

## Key Features

Plinth (formerly DeskSpace) is a free, open-source desktop organizer for Windows.
Use a **space** for shortcuts you pick and a **lens** for a folder that changes throughout the day.

- **Spaces.** Drag and resize containers for apps, files, and folders. Snap their edges together, match the gaps between them, or stack them as tabs. Double-click a header to fold a space down to its title.
- **Lenses and search.** Watch a folder update as files arrive. Give Downloads a Pictures tab, or limit a project folder to recently modified files. Press `Ctrl+F` in any space or lens to filter icons by name as you type.
- **Themes.** Preview a look across all spaces or customize just one. Adjust the backdrop, tint, border, shadow, and icon spacing. Save a look as a theme file to use again or share.
- **Lightweight by design.** Plinth draws with native Windows APIs. Background workers load icons and build folder listings, so the desktop can respond while a large folder opens. Organizing works offline, with no account or telemetry.

### Theme gallery

Click the tray icon to open **Settings**. Start with **All spaces**, or select a
space and choose **Customize**. These examples combine appearance settings with
different fonts and views.

**Crimson** pairs red Acrylic at 80% opacity (`#B10D27`) with cream labels, square corners, and large app icons.

![Three red spaces with dark title bars for Workspace, Utilities, and Development](docs/media/plinth-crimson.png)

**Gold** uses solid amber panels (`#F9CA5A`), Georgia lettering, and rounded headers. A reading list stays open while the other spaces fold away.

![A gold reading list in Details view beside three folded spaces with pale gold headers](docs/media/plinth-gold.png)

**Lagoon** uses a Clear backdrop with a navy tint (`#011930`) at 46% opacity. Mint text in Consolas ties the borderless app list and tabbed folder together.

![A translucent blue-green desktop with small app icons and a folder lens in Tiles view](docs/media/plinth-lagoon.png)

## Installation & Quick Start

### Download for Windows

On **Windows 10 or 11 (x64)**, open the [latest release](https://github.com/generalchad/Plinth/releases/latest)
and choose a package under **Assets**.

- **Installer** — Run the file ending in `x64-setup.exe`, then open the app from Start. The installer supports in-app updates.
- **Portable ZIP** — Extract the file ending in `x86_64-pc-windows-msvc.zip` and run `plinth.exe`. Keep `plinth-watchdog.exe` beside it so it can restore Explorer’s icons if Plinth exits unexpectedly.

**Coming from DeskSpace?** Version 0.4.1 still ships as DeskSpace. In that ZIP,
run `deskspace.exe` and keep `deskspace-watchdog.exe` beside it. On first launch,
Plinth copies your existing DeskSpace settings and stored shortcuts, leaving the originals intact.
See the [changelog](CHANGELOG.md) for differences between releases and the current source.

Windows may warn about unsigned builds. See the [download verification guide](CODE_SIGNING_POLICY.md#verifying-a-download).

### Set up your first desktop

1. Right-click the tray icon and choose **New space**. Right-click its header, choose **Rename**, and call it **Apps**.
2. Right-click inside **Apps** and choose **New shortcut → From installed apps…**. Pick the apps you use most.
3. From the tray menu, choose **New lens…** and select **Downloads**. Right-click an empty area in the lens and choose **New filter tab → Pictures**.
4. Click in the lens, press `Ctrl+F`, and type part of a filename. Use `↑` or `↓` to pick a match and `Enter` to open it.

> [!IMPORTANT]
> **Where do dropped files go?** A regular space creates shortcuts to files and folders. Existing shortcut files move into Plinth’s storage by default. A lens shows the actual folder, so dropping files there normally moves them into that folder. Drag with the right mouse button and release to choose an action.

On a fresh install, Plinth draws the icons outside your spaces. To let Explorer
draw them, clear **Take over the desktop** in **Settings → Plinth → Desktop** and click **Apply**.

### Build from source

Build on Windows with [rustup](https://rustup.rs/), the x64 MSVC toolchain, and the
Windows SDK. Visual Studio Build Tools provides the compiler and SDK through
**Desktop development with C++**. Rustup reads the pinned toolchain from
[`rust-toolchain.toml`](rust-toolchain.toml).

```powershell
git clone https://github.com/generalchad/Plinth.git
Set-Location Plinth
cargo build --release --locked -p plinth-app
.\target\release\plinth.exe
```

For development, run `.\scripts\dev.ps1 -OnTop` from the repository root.
It builds a debug copy, stores its profile in `%TEMP%\plinth-dev`, and keeps
the spaces visible above your editor. See [Tools](docs/TOOLS.md) for diagnostics.

## Usage & Shortcuts

`Ctrl+Alt+D` works globally by default. Change it or assign a shortcut for **Peek spaces**
in **Settings → Plinth → Hotkeys**. For the other keyboard controls, click inside
an open space or lens first.

| Control | Action |
| --- | --- |
| Click / right-click the tray icon | Open Settings / open the tray menu. |
| `Ctrl+Alt+D` | Show or hide all spaces. |
| Drag a title bar or edge | Move or resize a space. Hold `Alt` to bypass snapping. |
| Double-click a title bar | Fold or unfold the space. |
| Drag one title bar onto another | Join the spaces as tabs. Drag the active tab away to detach it. |
| Right-click an item / empty area | Open the Explorer item menu / the space menu. |
| `Ctrl` + click / `Shift` + click | Toggle an item in the selection / select a range. |
| `Ctrl` + mouse wheel / `Ctrl+0` | Zoom the icons / reset the zoom. |
| `Ctrl+F` | Filter the current view by name. Matching ignores case. |
| `↑` / `↓` then `Enter` in the filter | Pick and open a match. Press `Enter` alone to open the first match when nothing is selected. |
| `Esc` in the filter | Clear the query. Press again to close the filter. |
| Double-click a folder in a lens / `Backspace` | Browse into the folder / return to its parent. |
| `F2` | Rename the selected item, or the space if nothing is selected. |
| `Alt+Enter` | Open Properties for selected items, or Settings if nothing is selected. |
| `Ctrl+Z` / `Ctrl+Y` | Undo or redo a change, such as moving a space or renaming an item. |

For scripts, `plinth.exe --verb new-space` asks the running instance to create
a space, starting Plinth if needed. Run `plinth.exe --help | more` in Command
Prompt for the available commands.

## Architecture & Tech Stack

Plinth is a Windows-only Rust workspace. When you move a space,
[`plinth-app`](crates/plinth-app) turns the gesture into a command.
[`plinth-core`](crates/plinth-core) applies it to the desktop model and computes
the layout. The app describes the updated scene, and
[`plinth-platform`](crates/plinth-platform) draws it with Direct2D and DirectWrite.
This crate owns Win32 integration and all unsafe code.

[`plinth-config`](crates/plinth-config) saves layouts and settings as TOML and
migrates older profiles. [`plinth-update`](crates/plinth-update) checks for
releases and verifies downloaded updates. See the [architecture guide](docs/CONTEXT.md#3-architecture)
for the full event flow.

## Contributing & License

[Report a bug or suggest a feature](https://github.com/generalchad/Plinth/issues/new/choose).
For code changes, start with the [contributing guide](CONTRIBUTING.md), pick an
[open task](docs/TASKS.md), and read the [engineering rules](docs/ENGINEERING.md).
The [roadmap](docs/ROADMAP.md) explains planned features and design decisions.

Please follow the [Code of Conduct](CODE_OF_CONDUCT.md) and
[report security issues privately](SECURITY.md).

Copyright © 2026 Timothy W. Brown. Plinth is licensed under the
[Apache License 2.0](LICENSE). See [NOTICE](NOTICE) for attribution.
