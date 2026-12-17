<div align="center">
  <img src="docs/media/logo.png" width="80" height="80" alt="">
  <h1>Plinth</h1>
  <p><strong>Spaces for your shortcuts, live views of your folders, and instant filtering, right on the Windows desktop.</strong></p>
  <p>
    <a href="LICENSE"><img alt="License: Apache 2.0" src="https://img.shields.io/badge/license-Apache%202.0-236548?style=flat-square"></a>
    <a href="https://github.com/generalchad/Plinth/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/generalchad/Plinth?style=flat-square&amp;label=release&amp;color=4154ab"></a>
    <img alt="Platform: Windows 10 and 11, x64" src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20x64-0067b8?style=flat-square">
  </p>
  <p>
    <a href="https://github.com/generalchad/Plinth/releases/latest"><strong>Download for Windows</strong></a> ·
    <a href="#key-features">Features</a> ·
    <a href="#theme-demo">Theme demo</a> ·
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
A **space** holds the shortcuts you choose. A **lens** shows a folder and keeps
up as files arrive and leave.

### Spaces that fold, snap, and stack

Double-click a title bar to fold a space down to its header. Double-click again,
and it opens exactly as you left it.

![Three spaces: Apps, Quick access, and a Projects folder in Details view. The Projects and Apps spaces roll up to their title bars and roll back down.](docs/media/fold.gif)

A folded space can shrink to a compact pill that opens when you point at it or
click it, and folds again when you move on. In **Settings → All spaces → Folding**,
turn on **Compact when folded** and set **Open when folded** to **Hover**.
To try this on just one space or lens, select it in Settings and choose
**Folding → Customize**. Tab groups keep their full width.

![Three compact pills along the top of the desktop. Pointing at each one unfolds it to show apps, photo thumbnails, and recent documents, then it folds away.](docs/media/fold-hover.gif)

Drag a space by its title bar and resize it from any edge. Edges snap to nearby
spaces, and guides measure the gaps so rows line up. Hold `Alt` to place a space
freely. Drop one title bar onto another to stack spaces as tabs.

<table>
  <tr>
    <td width="50%"><img src="docs/media/snap.gif" alt="A Projects space is dragged beside Apps and snaps level with it while a guide reads 32 px, then Quick access snaps under Apps."></td>
    <td width="50%"><img src="docs/media/tabs.gif" alt="Documents and Pictures are dragged onto the Projects title bar and become tabs of one space."></td>
  </tr>
  <tr>
    <td align="center">Snap to neighbors</td>
    <td align="center">Stack as tabs</td>
  </tr>
</table>

### Lenses: live folders, filtered as you type

Point a lens at Downloads, a project, or any other folder. It updates as files
change, opens subfolders in place, and goes back with `Backspace`. Add filter
tabs such as Pictures or Documents, or show only recent files.

Press `Ctrl+F` in any space or lens and start typing. The view narrows with each
letter. `Esc` clears the query, and a second `Esc` closes the filter.

![A Downloads lens with sixteen files. Typing jpg leaves four pictures, and typing pdf leaves two PDFs. Pressing Esc brings every file back.](docs/media/filter.gif)

Each space and lens offers Explorer's views: icons at any size, List, Details,
Tiles, and Content. `Ctrl` + mouse wheel moves smoothly through all of them.
`Ctrl+Shift+1` to `Ctrl+Shift+8` jump straight to one, as in Explorer.

Right-click a space and choose **Fit to contents** to fit its items. An
uncapped icon-view space then grows and shrinks as items change, up to its
configured column count. For a lens, switch to **Details** first. Fit adjusts
the columns and the lens width to the folder's data while keeping its height and your place in the
list. Plinth asks before using more than 30% of the available screen area
or when the content would extend past it. Choose **Continue** to fit within
the screen and scroll through any overflow.

![Ctrl and the mouse wheel zoom a Projects lens from large icons down to small icons, then through List, Details, Tiles, and Content views.](docs/media/zoom.gif)

### Privacy mode

Blur icons and turn names into bars before you share your screen or step away.
Point at a space to reveal it. Move the pointer away, and it masks again. Turn
privacy on for one space from its menu, or for every space from the tray or a
hotkey. A space can also hide from screen capture altogether.

<table>
  <tr>
    <td width="50%"><img src="docs/media/privacy.png" alt="Apps, Pictures, and Documents spaces with blurred icons and every name replaced by a gray bar."></td>
    <td width="50%"><img src="docs/media/privacy.gif" alt="The pointer moves over each masked space in turn, and only that space shows its names and icons."></td>
  </tr>
  <tr>
    <td align="center">Masked</td>
    <td align="center">Point to reveal</td>
  </tr>
</table>

### Animations

Pick how spaces appear and disappear, how a deleted space leaves, and how a space
folds. Set each in **Settings → All spaces → Animations**, with its own duration.
To change the effects for one space or lens, select it and choose
**Animations → Customize**. **Follow All spaces** restores the shared effects.
Folding offers Roll, Scroll, and Magic lamp. When Windows' **Animation effects**
setting is off, Plinth does not animate.

<table>
  <tr>
    <td align="center"><img src="docs/media/effect-roll.gif" width="260" alt="A space rolls up into its title bar and rolls back down."><br>Roll</td>
    <td align="center"><img src="docs/media/effect-fade.gif" width="260" alt="A space fades out and back in."><br>Fade</td>
    <td align="center"><img src="docs/media/effect-pixelate.gif" width="260" alt="A space breaks into coarse pixels and rebuilds."><br>Pixelate</td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/effect-gradient.gif" width="260" alt="A soft gradient wipes the space away and back."><br>Gradient</td>
    <td align="center"><img src="docs/media/effect-dissolve.gif" width="260" alt="A space dissolves into scattered specks and reforms."><br>Dissolve</td>
    <td align="center"><img src="docs/media/effect-fly.gif" width="260" alt="A space slides down out of view and flies back up into place."><br>Fly</td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/effect-crt.gif" width="260" alt="A space collapses to a bright line like an old CRT screen turning off, then on."><br>CRT</td>
    <td align="center"><img src="docs/media/effect-burn.gif" width="260" alt="A space burns away behind a glowing edge and returns."><br>Burn</td>
    <td align="center"><img src="docs/media/effect-bounce.gif" width="260" alt="A space lifts away, then drops back in and settles with a bounce."><br>Bounce</td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/effect-scroll.gif" width="260" alt="A space scrolls up into its header like a window blind."><br>Scroll</td>
    <td align="center"><img src="docs/media/effect-magic-lamp.gif" width="260" alt="A space bends and pours into a corner like a genie into its lamp, then flows back out."><br>Magic lamp</td>
    <td align="center"><img src="docs/media/effect-black-hole.gif" width="260" alt="A space spins into a black hole that shrinks to a point, then spins back out."><br>Black hole</td>
  </tr>
</table>

### Make it yours

In Settings, press **Ctrl+F** to find a setting by name or choice. Try
**hover** or **compact**, then select a result to jump to its control.

Style every space at once from **All spaces**, or give one space its own look.
Choose the backdrop (Acrylic, Blur, Mica, Clear glass, or Solid), tint, corners,
border, shadow, icon size, labels, and a font for each kind of text. Save the
look as a theme file to share it, then load it from Settings or apply it from a
script.

<p align="center">
  <img src="docs/media/settings-themes.png" width="560" alt="The Plinth Settings window on the All spaces Theme and colors page, with the Theme list open on thirteen saved themes.">
</p>

### Theme demo

![A light silver Acrylic look with Bahnschrift titles: Studio, Notes, and Web and mail spaces of app icons.](docs/media/theme-spectral-silver.png)

![Near-black Acrylic with pale blue text: a Launch space of developer tools beside a Documents folder in Details view.](docs/media/theme-moonlight-black.png)

![Three red spaces with dark title bars for Workspace, Utilities, and Development.](docs/media/plinth-crimson.png)

![A pale frosted Basecamp space of apps beside six folded pills: Trail maps, Gear list, Permits, Photos, Weather, and Contacts.](docs/media/theme-glacier.png)

![A green-on-black terminal look in Cascadia Mono: a /usr/bin list of tools beside a ~/projects folder in Details view.](docs/media/theme-phosphor.png)

![Soft pink Acrylic with Candara titles: a Pictures folder of photo thumbnails beside a Create space.](docs/media/theme-sakura.png)

![Deep blue panels with large icons: Work and System spaces.](docs/media/theme-cobalt.png)

![A gold reading list in Details view beside three folded spaces with pale gold headers.](docs/media/plinth-gold.png)

![Purple panels in Constantia: a Favorites list beside a lens with Projects, Documents, and Downloads tabs.](docs/media/theme-amethyst.png)

![Cream paper panels in Palatino: a Desk space beside a Manuscripts folder in Details view.](docs/media/theme-paper.png)

![Red and amber Blur in Rockwell: a Now playing music folder in Content view beside a Tools space.](docs/media/theme-ember.png)

![Clear teal glass in Trebuchet: an Everyday list of small icons beside a Music folder in Tiles view.](docs/media/theme-aurora.png)

![Warm rose-brown panels in Sitka: an Evening reading folder in Tiles view beside an Unwind space.](docs/media/theme-dusk.png)

![Clear glass with magenta borders over a vivid wallpaper: Play, Make, and Talk spaces in Bahnschrift capitals.](docs/media/theme-neon.png)

![A translucent blue-green desktop with small app icons and a folder lens in Tiles view.](docs/media/plinth-lagoon.png)

![Dark copper panels in Book Antiqua: a Ledger folder sorted by size beside a Workshop space.](docs/media/theme-copper.png)

### Lightweight and native

- **Native.** Rust on Win32, Direct2D, and DirectWrite. No browser engine and no runtime to install.
- **Small.** `plinth.exe` is about 6 MB. A separate watchdog under 1 MB restores Explorer's icons if Plinth stops unexpectedly.
- **Responsive.** Background workers load icons and list folders, so the desktop keeps responding while a large folder opens.
- **Private.** Organizing works offline, with no account and no telemetry. You can turn off update checks, and Plinth asks before it downloads icons.

## Installation & Quick Start

### Download for Windows

On **Windows 10 or 11 (x64)**, open the [latest release](https://github.com/generalchad/Plinth/releases/latest)
and choose a package under **Assets**.

- **Installer.** Run the file ending in `x64-setup.exe`, then open Plinth from Start. Installed copies can update themselves.
- **Portable ZIP.** Extract the file ending in `x86_64-pc-windows-msvc.zip` and run `plinth.exe`. Keep `plinth-watchdog.exe` beside it so it can restore Explorer's icons if Plinth exits unexpectedly.

Windows may warn about an unsigned build. The [download verification guide](CODE_SIGNING_POLICY.md#verifying-a-download)
explains how to check a file before you run it.

**Coming from DeskSpace?** DeskSpace was renamed Plinth in version 0.4.2. The
installer, and DeskSpace's own in-app update, replace DeskSpace with Plinth. On
first launch, Plinth copies your DeskSpace settings and stored shortcuts and
leaves the originals in place. If you used the DeskSpace ZIP, run the Plinth ZIP
instead. The [changelog](CHANGELOG.md) lists what changed between releases.

### Set up your first desktop

On first launch, **Keep my layout** leaves your desktop icons in place.
**Create starter layout** adds an empty **Apps** space and a live view of
**Downloads**. Neither choice moves files. Starting with Windows and checking
for updates are optional. Closing the welcome window keeps your layout and
leaves both options off.

1. If you chose **Keep my layout**, right-click the tray icon and choose **New space**. Right-click its title bar, choose **Rename**, and call it **Apps**.
2. Right-click inside **Apps** and choose **New shortcut → From installed apps…**. Pick the apps you use most.
3. If you need a Downloads lens, choose **New lens…** from the tray menu and select **Downloads**. Right-click an empty area of the lens and choose **New filter tab → Pictures**.
4. Click in the lens, press `Ctrl+F`, and type part of a file name. Use `↑` or `↓` to pick a match and `Enter` to open it.

> [!IMPORTANT]
> **Where do dropped files go?** A space makes shortcuts to the files and folders you drop on it, and moves existing shortcut files into Plinth's storage. A lens shows a real folder, so dropping files there normally moves them into that folder. To choose, drag with the right mouse button and pick an action when you release.

On a fresh install, Plinth also draws the desktop icons outside your spaces. To
hand them back to Explorer, clear **Take over the desktop** in
**Settings → Plinth → Desktop integration** and click **Apply**.

### Build from source

Plinth builds on Windows with [rustup](https://rustup.rs/), the x64 MSVC
toolchain, and the Windows SDK. Visual Studio Build Tools installs the compiler
and SDK with the **Desktop development with C++** workload. Rustup picks up the
pinned toolchain from [`rust-toolchain.toml`](rust-toolchain.toml).

```powershell
git clone https://github.com/generalchad/Plinth.git
Set-Location Plinth
cargo build --release --locked -p plinth-app
.\target\release\plinth.exe
```

For day-to-day work, run `.\scripts\dev.ps1 -OnTop` from the repository root. It
builds a debug copy, keeps its profile in `%TEMP%\plinth-dev`, and holds the
spaces above your editor. Before you open a pull request, run the main CI checks:

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

[Tools](docs/TOOLS.md) covers the scripts and the app's own diagnostics.

## Usage & Shortcuts

`Ctrl+Alt+D` shows or hides every space from anywhere. In
**Settings → Plinth → Hotkeys** you can change it and bind keys for a new space,
Settings, Peek spaces, Privacy mode, and Quick-hide, which start unbound.
Other keys act on the space or lens you last clicked.

| Control | Action |
| --- | --- |
| Click the tray icon | Open Settings. |
| Right-click the tray icon | Open the tray menu: new spaces and lenses, Privacy mode, Quick-hide, and Peek. |
| Drag a title bar / an edge | Move / resize a space. Hold `Alt` to skip snapping. |
| Drag a scroll bar | Scroll vertically or horizontally. Click along its track on either side of the bar to move one page. |
| Double-click a title bar | Fold or unfold the space. |
| Drag a title bar onto another | Stack the spaces as tabs. Drag a tab away to detach it. |
| Right-click an item / an empty area | Open Explorer's menu for the item / the space menu. |
| Drag with the right mouse button | Choose to move, copy, or make a shortcut when you release. |
| `Ctrl` + click / `Shift` + click | Add or remove an item from the selection / select a range. |
| Arrow keys, then `Enter` | Move the selection, then open the item. |
| `Ctrl` + mouse wheel / `Ctrl+0` | Zoom through icon sizes and views / reset the zoom. |
| `Ctrl+Shift+1` … `Ctrl+Shift+8` | Choose a view, from Extra large icons to Content, as in Explorer. |
| `Ctrl+F` | Filter the view by name as you type. |
| `↑` / `↓`, then `Enter`, in the filter | Pick a match and open it. `Enter` alone opens the first match. |
| `Esc` in the filter | Clear the query. Press it again to close the filter. |
| Double-click a folder in a lens / `Backspace` | Browse into the folder / go back to its parent. |
| `Ctrl+A`, `Ctrl+C`, `Ctrl+X`, `Ctrl+V` | Select all, copy, cut, and paste, as in Explorer. |
| `Delete` / `Shift+Delete` | Move the selection to the Recycle Bin / delete it permanently. |
| `F2` | Rename the selected item, or the space if nothing is selected. |
| `Alt+Enter` | Open Properties for the selection, or Settings if nothing is selected. |
| `F5` | Refresh every space, as `F5` refreshes the desktop. |
| `Ctrl+Z` / `Ctrl+Y` | Undo or redo a change, such as moving a space or renaming an item. |

Scripts can drive a running Plinth with `--verb`, which starts Plinth first if
needed:

```powershell
plinth.exe --verb new-space
plinth.exe --verb apply-theme .\sunset.plinth-theme.toml
plinth.exe --verb export-settings .\backup.plinth-settings.toml
```

Run `plinth.exe --help | more` in Command Prompt to list every option and verb.

## Architecture & Tech Stack

Plinth is a Windows-only Rust workspace (edition 2024) built on the
[`windows`](https://crates.io/crates/windows) crate. It draws with Direct2D and
DirectWrite and uses DWM for its translucent backdrops. When you move a space,
[`plinth-app`](crates/plinth-app) turns the gesture into a command,
[`plinth-core`](crates/plinth-core) applies it to the desktop model and computes
the layout, and [`plinth-platform`](crates/plinth-platform) draws the new scene.

| Crate | Role |
| --- | --- |
| [`plinth-core`](crates/plinth-core) | The desktop model, layout, themes, and commands. Pure Rust with no Windows calls, so it is tested directly. |
| [`plinth-config`](crates/plinth-config) | Settings and layouts as TOML, migration of older profiles, and theme files. |
| [`plinth-platform`](crates/plinth-platform) | Win32, DWM, Direct2D, and shell integration. The only crate with `unsafe` code. |
| [`plinth-update`](crates/plinth-update) | Checks for releases and verifies downloaded updates. |
| [`plinth-app`](crates/plinth-app) | The `plinth.exe` and `plinth-watchdog.exe` binaries: app state, menus, Settings, and the command line. |

The [architecture guide](docs/CONTEXT.md#3-architecture) follows an event from
input to screen. The [engineering rules](docs/ENGINEERING.md) explain the
constraints every change keeps.

## Contributing & License

[Report a bug or suggest a feature](https://github.com/generalchad/Plinth/issues/new/choose).
For code changes, start with the [contributing guide](CONTRIBUTING.md), pick an
[open task](docs/TASKS.md), and read the [engineering rules](docs/ENGINEERING.md).
The [roadmap](docs/ROADMAP.md) explains planned features and design decisions.

Please follow the [Code of Conduct](CODE_OF_CONDUCT.md) and
[report security issues privately](SECURITY.md).

Copyright © 2026 Timothy W. Brown. Plinth is licensed under the
[Apache License 2.0](LICENSE). See [NOTICE](NOTICE) for attribution.
