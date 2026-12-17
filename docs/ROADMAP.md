# ROADMAP

The plan for bringing Plinth to feature parity with comparable tools.
`CONTEXT.md` describes the current architecture and `ENGINEERING.md` the engineering
rules. `TASKS.md` breaks the next steps into concrete, one-commit work items.

How to read this file:

- Sections 1-3 are stable. They cover the goal, the decisions already made,
  and the principles.
- Section 4 says where the project is and what comes next.
- Section 5 lists the milestones in dependency order. Each one gives its goal,
  what is done, what remains (in the order to build it), and how to tell it is
  finished.
- Section 7 is the single index of features. Feature ids (`F-xx`), milestone
  ids (`Mx`), and decision ids (`Dx`) are stable and are cited from code and
  other docs, so never renumber them.
- The history of what landed up to v0.2.0 is in
  `archive/ROADMAP-progress-log.md`; read it only for background. A task id
  cited here (`E7`, `L2`, ...) is in `TASKS.md` while open; once finished,
  its commit names it (`git log --grep '(E7)'`), and tasks finished before
  2026-11-09 are also in `archive/TASKS-done.md`.

## 1. Vision

A native, lightweight, offline Windows desktop organizer that:

- owns the desktop icon layer and draws real desktop items itself,
- groups items into movable, resizable, lockable spaces,
- mirrors folders as live lenses,
- hides and reveals everything quickly (folding, auto-hide, peek),
- looks and feels modern (per-pixel alpha, blur, animation),
- stays fully configurable from a tray app, context menus, and a settings
  window,
- and speaks the user's language.

## 2. Decisions locked

- **D1. Desktop takeover.** Plinth hides Explorer's `SHELLDLL_DefView` icon
  listview and draws the desktop items itself on a desktop-hosted window.
  Items are real filesystem entries, so moving an item into a space relocates
  the real file.
- **D2. Rendering backend.** Each space is its own window.
  - Content is drawn with Direct2D/DirectWrite into a premultiplied-alpha HWND
    target over a DWM-extended frame.
  - The blur comes from the accent policy (`SetWindowCompositionAttribute`).
    Corners and dark mode come from DWM attributes. The border is painted
    by the space itself (amended 2026-10-19, maintainer): DWM draws its
    border outside the window's pixels, so it could not fade, dissolve, or
    burn with the space in an animation (D12), and it had one thickness
    and color. Its color is white in dark mode and black in light mode,
    as Explorer's window borders are; the Windows accent is a choice of its
    own, so "Use Windows accent color" now colors only the selection
    (amended 2026-10-19, maintainer: the accent border looked off and is
    not how Explorer draws borders).
  - GDI is retired. DirectComposition waits for the animation work in M5.
  - The documented `DWMWA_SYSTEMBACKDROP_TYPE` was rejected: system backdrops
    only render on active windows, and spaces are never active.
  - Fallback: without the accent API, spaces keep a translucent tint with no
    blur. Rounded corners need Windows 11. Desktop-hosted spaces are opaque,
    because child windows get no DWM material.
- **D3. Item storage model.** There are two mechanisms, kept strictly
  separate:
  - *Lenses* (comparable tools call them "Folder Portals") are views over a
    real folder. They read its contents live and never move, copy, or
    duplicate data on their own, whatever the folder's size. Dropping files
    onto a lens is a move into the bound folder that the user starts. It uses
    the shell's `IFileOperation`, so the standard conflict dialogs appear and
    Explorer can undo it. Amended 2026-10-21: a "Copy here" drop copies,
    keep-in-place (Shift) is refused, and paste and new shortcuts land in
    the folder the same way. A lens item dropped on a normal space gets a
    shortcut there (amended 2026-12-07, below). A lens never binds the store
    or a folder inside it.
  - *Amended 2026-11-15 & 2026-12-07 (maintainer); built (`C21`):* a
    lens is a window into a real folder with real files, and a normal space
    is a pure container for `.lnk` shortcuts. A `.lnk` (or other shortcut) dropped on a normal space moves
    into the store; a plain file, folder, or lens item dropped on a normal
    space gets a `.lnk` created for it through `App::create_shortcuts` and
    stays where it is. Shift/Alt modifiers, right-drop actions on normal
    spaces, Paste, "Add files…", and drops on the taken-over desktop (`D7`)
    all create `.lnk` shortcuts in the store as well (leaving source files in
    place; real files already in the store keep working with no migration).
    Decided 2026-12-12 (maintainer, `C21a`):
    - A right drop on a normal space offers "Move here" (a plain drop) and
      "Create shortcuts here" (every original stays); "Copy here" and "Show
      here without moving" remain on lenses only.
    - Shift and Alt keep every original: a dropped shortcut file is copied
      into the store.
    - A shortcut file that cannot move (another drive, or held open) or that
      lies in a lens's folder is copied into the store instead.
    - An item Plinth already lists moves between spaces whatever the keys.
    - The source is told a move only when every file it offered was taken,
      so a source that deletes after a move never loses a file that stayed.

    Paste and "Add files…" on a normal space keep every original, as Shift
    does (`C21b`). A cut still moves an item Plinth lists between spaces;
    a pasted copy leaves it where it is and links to its file.
  - *Normal spaces* hold individual items. Dropping an item into a normal
    space puts that one item in a managed store: a shortcut file moves there
    (an atomic rename on the same volume, so nothing is duplicated), and the
    shortcut made for anything else is written there.
    - The store is one folder shared by all spaces:
      `%LOCALAPPDATA%\Plinth\Plinth\data\storage`, or a `storage` folder
      beside an explicit `--config` file. Moving an item between spaces
      therefore never touches the file.
    - Before `C21`, two kinds of file were listed in place: one dropped with
      Shift held, and one on another drive, where a move would be a copy.
      Such items keep working.
    - Decided 2026-11-16 (maintainer): an item whose drive or share cannot
      be reached stays listed. Only a file that is gone for certain, on a
      drive that answers, takes its item with it. Before, a USB stick left
      out or a share that was down when Plinth started cost the space its
      items for good.
    - Name clashes get " (2)" as in Explorer, and nothing is overwritten.
    - Deleting a space moves its stored files back to the desktop. Amended
      2026-11-15 (maintainer, C17): when it holds stored files, its prompt
      offers "Move to the desktop" (the default) or "Delete them", which
      sends them to the Recycle Bin; items listed in place are only unlisted
      either way. Both are one undo entry, and undo brings recycled files
      back with the space.
    - Removing a single item is a delete (amended 2026-10-13): a stored file
      goes to the Recycle Bin, as the Delete key and Explorer's Delete do, and
      an item listed in place (Shift-dropped, or on another drive) is only
      unlisted, so the user's original is never deleted. The one way to take
      an item out of a space onto the desktop is to drag it there (not while
      takeover is on; D7, amended 2026-10-17). The item
      menu's old "Remove from space" / "Move back to desktop" entry is gone.
  - *Deleting a lens never deletes its folder.* A lens is only a view, so
    deleting the lens removes the view and leaves the bound folder and every
    file in it untouched. Removing a single item from a lens is a delete of
    that file in the folder (through the shell, to the Recycle Bin), the same
    as deleting it in Explorer.
- **D4. v0.2 scope.** The first usable release must have a tray icon,
  right-click context menus, and a settings window.
- **D5. Naming.** Containers are called *spaces* in the UI, the docs, and the
  code (`Space`, `SpaceId`). The folder-mirror feature is called a *lens* in
  the UI and docs. In code it is a space whose source is a folder
  (`SpaceSource::Folder`), which keeps the user-facing name out of the model.
- **D6. Distribution and updates (2026-10-10; installer moved to
  cargo-packager 2026-10-12).**
  - *Channels:* GitHub Releases is the source of truth. Each release ships
    an NSIS installer (the default), its update feed, and a portable zip.
    winget is added after the first stable release.
  - *Installer:* `cargo-packager` builds a per-user NSIS `setup.exe` with no
    admin prompt, Start-menu and desktop shortcuts, and an uninstaller. It is
    a CI-only tool (`cargo install cargo-packager`), so it adds no dependency
    to the workspace. Chosen over Velopack on 2026-10-12 because Velopack's
    Rust SDK pulled a TLS and advisory stack into the tightened `deny.toml`
    and needed an app-side startup hook; see the archived progress log
    (2026-10-12).
  - *Updater:* `cargo-packager-updater` (opt-in). It reads a signed JSON feed
    (`latest.json` plus a minisign `.sig`) published as a release asset and
    installs the **full** package; there are no delta updates.
  - *Install root vs user data:* the custom NSIS template
    (`packaging/nsis/installer.nsi`) installs into
    `%LocalAppData%\Plinth.App`. NSIS would otherwise default to
    `%LocalAppData%\Plinth`, the parent of the item storage
    (`%LocalAppData%\Plinth\Plinth\data`, via `ProjectDirs`); the two
    must stay apart, or uninstalling would delete the user's stored files.
    The config and the storage live under
    `%AppData%\Plinth\Plinth\config` and
    `%LocalAppData%\Plinth\Plinth\data`.
  - *Uninstall:* the template's uninstall section removes the Run value (F-34)
    and the desktop "Show spaces" verb and deletes the install root. It never
    touches stored files: the storage folder stays where it is, and a reinstall
    picks it up again.
  - *Upgrade from DeskSpace (2026-12-14, maintainer):* the app was named
    DeskSpace through v0.4.1, and its installer wrote another Apps & features
    entry and install folder. After installing, the installer runs a
    DeskSpace install's own uninstaller silently, so an update leaves one app.
    DeskSpace's config and stored files stay for Plinth to copy on first
    launch.
  - *Check policy:* opt-in. "Check for updates automatically" on the General
    page is off by default. Welcome offers an unchecked opt-in (D56). When it is on, the app
    checks about a minute after start and then every 24 h while running. A
    manual "Check for updates" tray entry is always available. No network
    traffic happens unless the user starts it or opts in; the icon
    download (D16) asks first.
  - *Apply:* prompt, then restart. The prompt shows the version and notes
    and offers Update / Later / Skip this version. Update downloads,
    installs, and restarts Plinth with the same config. Later asks again
    at the next check. A skipped version is stored and not offered again.
    An install that cannot start never leaves Plinth closed: it starts
    again on the current version and says why (2026-10-18).
  - *Automatic install (2026-10-16):* an opt-in "Install updates
    automatically" toggle under the check toggle, off by default and only for
    the installed build. With it on, an automatic check downloads a new,
    unskipped version without asking and installs it silently after 10
    minutes without input (not during a full-screen app or presentation, and
    not while the settings window or a rename is open). The tray offers to
    restart sooner. Every install quits through the normal teardown first,
    so the desktop is restored before the installer runs.
  - *Channels within the updater (amended 2026-12-07, maintainer):* stable by
    default, plus an opt-in pre-release update channel (`F-97`, `C55`, ahead of
    v0.4.0 pre-releases) reading a second signed feed published by
    `release.yml` for every tag and controlled by a `WindowSettings` switch.
    Amended (`C55`, 2026-12-12, maintainer): the second feed is the
    `latest.json` asset of a rolling `update-prerelease` GitHub pre-release,
    which every tag replaces unless it already names a newer version. A
    pre-release, it never becomes GitHub's "latest".
  - *Pending automatic updates (2026-12-13, maintainer).* Applying a channel
    change discards automatic work from the old channel, including a ready
    package. Ignore late results. Recheck the new channel when the committed
    preferences allow it. A preview or Cancel leaves the current channel in
    force. An automatic install still requires both opt-ins at install time.
    If the installer cannot start, relaunch with the same configuration and
    persistent options. Never repeat one-shot actions from the original launch.
  - *ARM64 builds (2026-12-07, maintainer, `F-82`, `C41`):* ship separate x64
    and ARM64 installers and portable zips with architecture-keyed update feeds
    (`windows-x86_64`, `windows-aarch64`), adding `aarch64-pc-windows-msvc` to
    `rust-toolchain.toml`, CI cross-build checks, and `release.yml`.
  - *Managed install (2026-12-07, maintainer, `F-86`, `C45`):* ship a WiX MSI
    via `cargo-packager` for machine-wide silent deployment alongside the
    per-user NSIS installer, keeping user config/data separate from the install
    root and auto-disabling in-app self-update when the install root is
    read-only to standard users, documented in `docs/DEPLOYMENT.md`.
  - *Portable zip:* the same opt-in check, but notify only. It offers to open
    the release page and never replaces its own files.
  - *Signing:* SignPath Foundation (free for open source), wired into
    `release.yml` via `signpath/github-action-submit-signing-request@v3`
    (asynchronous two-stage signing for `plinth.exe`,
    `plinth-watchdog.exe`, and the NSIS installer, before minisign), gated
    on Actions secrets until SignPath Foundation approves the application.
    Amended 2026-10-31 (maintainer): the update feed turns on in v0.3.0, ahead
    of signing. The minisign signature already proves an update is ours, and
    waiting would tie the release to SignPath's approval. Installers show
    SmartScreen's warning until R10 lands.

- **D7. Desktop takeover model (2026-10-10).**
  - The desktop's loose icons - the Desktop-folder files that are not in any
    space - are their own model type, `DesktopLayer`, not a `Space`. It holds
    items with free positions in virtual-desktop coordinates, one entry per
    loose file, and no chrome (no title bar, border, lock, resize, fold, or
    sort). It is drawn on a chrome-less desktop-hosted window and sits behind
    the spaces.
  - The shell is the source of truth for membership and positions.
    `DesktopLayer` is a refreshed cache: `Command::SyncDesktop` replaces it
    from a platform snapshot and reconciles by path so `ItemId`s survive. A
    loose item's position is absolute; a space item's stays relative to its
    content area.
  - Item interaction is shared, not duplicated. The app's hit-test, hover,
    selection, rubber-band, drag, drop, clipboard, delete, and info-tip paths
    take a `Surface` (`Space(id)` or `Desktop`) instead of a `SpaceId`.
  - A loose item dropped into a space uses the existing file-move path (move
    into storage, then `Command::MoveItem`); moving a space item back to the
    desktop is `Command::MoveToDesktop`; dragging a loose item repositions it
    (`Command::SetDesktopItemPosition`).
  - *Amended 2026-10-17 (maintainer):* a drop on the taken-over desktop
    (the layer) opens a new space holding what was dropped: files from
    Explorer, Start-menu and taskbar apps (as shortcuts), and items dragged
    out of another space alike, with the drop's usual modifiers and right-drop
    menu. The space opens at the drop point, nudged so it keeps one gutter
    from every space and from the work area's edges, the taskbar included
    (`placement::drop_space_origin`); it has the configured new-space title,
    size, and lock. So while takeover is on, an item leaves its space for the
    desktop only when the space is deleted. Before this the layer refused
    every drop. Later, an option may allow loose items on a taken-over
    desktop (Plinth drawing its own desktop).

- **D8. Takeover placement and safety (2026-10-10).** Resolves open questions
  1 and 2.
  - *Placement:* the desktop layer is a `WS_CHILD` of the desktop host
    (`Progman` / wallpaper `WorkerW`), so it survives Show Desktop (Win+D) and
    is opaque, as other hosted windows are. Spaces stay top-level with the
    DWM/accent blur.
    - Show Desktop was expected to hide the top-level spaces, and this decision
      called for a Win+D watcher to re-show them. Verified 2026-10-11 on build
      26300: it does not hide them, because Show Desktop (`MinimizeAll`) skips
      `WS_EX_TOOLWINDOW` windows and a space is
      `WS_POPUP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`. The watcher is dropped;
      see the 2026-10-11 progress entry. A space also ignores
      `WM_SYSCOMMAND`/`SC_MINIMIZE`, so survival does not depend on that
      exclusion and Show Desktop cannot tear down the accent blur.
    - *Amended 2026-12-01:* Show Desktop (`Win+D` and the taskbar corner
      button) also raises the desktop shell window (`WorkerW` or `Progman`
      hosting `SHELLDLL_DefView`) to the top of the non-topmost z-order band,
      burying windows pinned to `HWND_BOTTOM` (both top-level spaces and the
      top-level takeover desktop layer, which leaves only a blank wallpaper in
      Takeover mode). Aero Peek (`Win+,` and taskbar corner hover) also turns
      non-excluded windows into glass outlines. Top-level spaces, their
      shadows, and the top-level desktop layer therefore anchor directly above
      `desktop_shell::icon_host()` rather than `HWND_BOTTOM`, watch
      foreground/minimize/desktop-switch transitions with `SetWinEventHook`
      (`desktop_watch`) to stay glued above the raised desktop (and restore
      any window minimized directly via `WM_SIZE`/`SIZE_MINIMIZED`), and set
      `DWMWA_EXCLUDED_FROM_PEEK` on spaces, shadows, and animation overlays.
  - *Hiding Explorer's icons:* hide every `SysListView32` under a
    `SHELLDLL_DefView` in the desktop shell's window subtree (the view may be
    nested, not just a direct child) and restore it on a clean
    exit. Re-hide after Explorer restarts (`TaskbarCreated`) and on a
    low-frequency health timer.
  - *Crash safety:* a small watchdog helper process, launched before the icons
    are hidden, re-shows every listview if the main process exits without a
    clean shutdown. The main process signals a clean exit, so the watchdog
    only acts on a crash.
  - *Default (amended 2026-12-13, maintainer).* Takeover was opt-in through
    v0.4.1. With the layer and watchdog in place, enable takeover for new
    configurations and missing settings so Plinth also manages loose
    icons from first launch. Preserve saved choices, including an explicit
    opt-out. Settings > Plinth > Desktop gives control back to Explorer
    on Apply. The on-screen checks remain in `TASKS.md` section V.

- **D9. Interaction and build decisions (2026-10-11).**
  - *Takeover default.* See D8 for the change since v0.2.
  - *Ctrl+wheel under "Match Explorer's display":* it drives the desktop's
    own icon size (`IFolderView2::SetViewModeAndIconSize`), exactly as
    Ctrl+wheel on the desktop does, and spaces that match Explorer follow
    it, so they stay 1:1 with the desktop (amended by D28: the icon size
    and the column, not the row). Under the `Custom` preset it keeps
    changing Plinth's own global icon size. A customized space with its
    own `Custom` look keeps its size either way. Done (`TASKS.md` F13).
    Amended 2026-12-09 (maintainer, D52; C59): Ctrl+wheel and zoom keys over
    spaces zoom one space at a time across 16–256 px with optional
    Explorer-style view crossing; desktop-layer Ctrl+wheel keeps driving
    Explorer's desktop size.
  - *Rust toolchain:* pinned to an exact version in `rust-toolchain.toml`,
    which CI and the release workflow both use, and bumped deliberately in
    its own commit. `rust-version` in `Cargo.toml` stays the minimum
    supported version. Work item: `TASKS.md` E13.
  - *Right-button drag:* Explorer-style. A right drag on an item always
    starts a shell drag (it never reorders inside the space). Dropping on
    Explorer or the desktop shows the shell's own Move / Copy / Create
    shortcut menu; dropping on a space shows Plinth's equivalent menu.
    Work items: `TASKS.md` G5a-G5c.
  - *Hiding spaces leaves the desktop layer visible:* "Hide spaces" (tray,
    space menu, hotkey) hides spaces only. The takeover layer stands in for
    Explorer's icons, which hiding spaces never hid. Hiding everything
    (spaces and icons) is M5's hide-all (F-11), a separate command.

- **D10. New space placement (2026-10-17).** A new space used to open at
  the click or the pointer, so it often landed on top of another space.
  - Every way to create one (space menu, tray, desktop menu, hotkey) now
    uses the click or the pointer only to pick the monitor. The space goes
    one gutter to the right of that monitor's top row of spaces, its top in
    line with the row's. A full row gives way to the next one down, then to
    a new row under all of them; an empty monitor starts one gutter in from
    its top-left corner.
  - The gutter is the median gap between neighbouring spaces there (side by
    side first, then stacked), so it matches an even layout and takes the
    typical value of an uneven one. A gap the new space would fit in counts
    as open desktop, not a gutter. With nothing to measure, it is
    `DEFAULT_SPACE_GAP`, scaled for the monitor's DPI.
  - A slot must keep half a gutter clear of every space. When none does,
    the space opens at the click or the pointer, as before.
  - Code: `plinth-core/src/placement.rs`.

- **D11. Undo (2026-10-17).** Resolves open question 3.
  - *Depth:* multi-level, with redo. One user action is one entry (a drag of
    five files is one), labelled for the menus ("Move 3 items"). The stack
    keeps about 50 entries, and a new action clears the redo side.
  - *Session only:* the history lives in the app, like scroll state, and is
    cleared on exit. Nothing is added to the config.
  - *Scope:* every change Plinth makes through a user action: arranging,
    moving, resizing, sorting, locking, folding, and renaming spaces;
    creating and deleting spaces; moving items between spaces; and the
    files behind them. Files dropped into the store go back where they came
    from. Files a space's deletion returned to the desktop go back into the
    store. Copies, pastes, and new shortcuts go to the Recycle Bin. Shell
    renames are renamed back. Items deleted to the Recycle Bin are restored
    from it. Not covered: Shift+Delete (nothing to restore), settings-window
    edits (Cancel undoes those), positions on the taken-over desktop (the
    shell owns them), and drags out to Explorer (Explorer's own undo has
    them).
  - *Never clobber:* an entry stores, for each space it changed, the space
    before and after, and the file changes it made. It is undone only while
    those spaces still equal its after state, and every file is still where
    the action left it with its old place free; redo checks the before
    state the same way. Anything else changed them since (a prune, a look
    edit, a re-flow that moved items, a file moved outside Plinth), so
    the entry is stale: it is dropped with a message naming it, and nothing
    is changed. All checks run before the first file is touched. A lens's
    items are not part of this (amended 2026-10-31, maintainer): they are a
    live view of its folder, replaced by every listing, so an entry neither
    stores nor compares them. A lens brought back keeps showing what it holds,
    or lists its folder if it shows another. Item facts are not part of it
    either (amended 2026-11-02, maintainer; lands with `TASKS.md` P13a): a refresh
    of an item's size, dates, or attributes leaves an entry good, and on a
    kept-sorted space so do the order and positions that refresh changes.
    Restoring an entry brings its old facts back until the next refresh, which is
    harmless.
  - Amended 2026-11-02 (maintainer): a file step can still fail after the
    checks, for example when the Recycle Bin loses one of two deleted items.
    The steps already applied are then put back in reverse order; if that
    fails too, the entry is dropped and the alert names the files that are not
    where they were.
  - *A failed initial space deletion (2026-12-13, maintainer).* Keep the
    space and reverse completed moves or recycles in reverse order. When
    everything returns, leave the model and history intact. If recovery
    itself fails, reconcile the retained space with the files that can be
    accounted for and tell the user which paths need attention. Never
    overwrite another file or offer an undo that assumes full success.
  - *Model:* a restore is a `Command` that puts back exactly the stored
    spaces, so the model still changes only through `Command`s. Ids are
    never reused within a session, so a restored space or item cannot
    collide with a newer one.
  - *Keys and menus:* Ctrl+Z and Ctrl+Y act while a space is current, the
    rule Ctrl+V follows; otherwise they still reach Explorer. The space menu
    and the tray offer Undo and Redo, named for the action ("Undo Move 3
    items").
  - Work items: done (U1-U7, `archive/TASKS-done.md` section U).

- **D12. Animations (2026-10-17).** Decides F-33 and M5 item 5.
  - *Kinds:* three moments animate, each its own kind with its own
    settings (amended 2026-10-18, maintainer: Hide and show and New space
    merged into Startup). The desktop layer never animates.
    - **Startup:** spaces coming onto the screen and leaving it. Its In
      plays when Plinth starts, when the spaces are shown (tray, space
      menu, hotkey, desktop verb), and when a space comes into being (a
      menu, the hotkey, a drop, or undo); its Out when Plinth exits
      (D13) and when the spaces are hidden. Only startup and exit stagger:
      all at once, or one space after another (startup in reading order:
      top to bottom, left to right where tops are level; exit in reverse)
      with a set delay, 50 ms by default. Showing, hiding, and a new space
      move every space together. "Start with spaces hidden" plays nothing.
      M5's hide-all, auto-hide, and peek (F-11, F-13) reuse it when they
      land.
    - **Delete:** a space going away, by delete or undo. The model changes
      at once; only the window stays for the animation. Its default is
      "Same as startup", played as its Out.
    - **Fold:** a space folding to its title bar and unfolding (until now
      called roll-up; see below). Always a roll.
  - *Effects:* one shared list, so a new effect is one row and every kind
    gets it. Each effect has an "in" and an "out"; the out is the in played
    backwards. None, Roll (into the top edge and back down), Fade,
    Pixelate, Gradient (a soft edge sweeping down from the title bar),
    Dissolve, Fly (to and from the nearest edge of the space's monitor's
    work area, clipped to that work area so it never shows on another
    monitor or over the taskbar), CRT (a bright line that opens to the
    full space, and closes to a line, then a dot; amended 2026-11-15,
    maintainer: the whole space flashes white as the raster finishes
    filling, as a real monitor does when it switches on), and Burn (amended
    2026-10-18: the space burns up like a sheet of paper, from the bottom
    up along a ragged front, charring ahead of a glowing edge, with flames
    licking up around its frame; the flames rise past the space, so they
    are drawn on a click-through overlay window above it, since the
    space's own window carries the blur over its whole rect; amended
    2026-10-22, maintainer: the fire spreads unevenly, from the bottom
    and a few spots, climbing faster than it spreads, with embers
    smouldering in the char, warm light ahead of the edge, turbulent
    flames, and ash lifting off; it looks the same at every DPI and
    differs from play to play; `TASKS.md` T24-T33; amended 2026-11-05,
    maintainer: the fire gives off smoke, always, with no setting, a plume
    rising from the fresh char behind the edge and leaning as it climbs;
    `TASKS.md` T44). Smoke is also its own effect, planned after Burn's
    (`TASKS.md` T45; amended 2026-11-05, maintainer): the space sublimates
    into tinted plumes that carry its title and icons. It is offered only
    in the debug window until the maintainer approves its look on screen.
    Black hole (the space swallowed by a hole that
    opens at its own center) is planned after composition (T14). It
    needs the composition path; on Windows 10 and the accent path it
    plays Fade instead (amended 2026-10-29, maintainer). Also in
    the shared list (amended 2026-10-18, maintainer; `TASKS.md` T19-T21):
    - **Bounce:** the space drops in from beyond an edge of its monitor's
      work area (Automatic is the top), lands on its place, and settles in
      two shrinking rebounds, playing at twice the chosen duration so each
      one can be seen (amended 2026-10-31); out, it plays that backwards.
      It moves the window's rect, as Fly does, so the blur follows it.
    - **Scroll:** the space rolls up like a paper scroll. The body curls
      into a shaded cylinder, with the contents wrapped around it, that
      travels toward the edge (Automatic is the top) and grows as it
      winds, so it reads as 3D; in, it unrolls. The rect shrinks as Roll's
      does, so the blur follows it.
    - **Magic lamp:** a genie returning to its lamp (amended 2026-12-09,
      maintainer). Drawn per scanline with cosine Genie S-curves in fixed screen
      coordinates, bilinear resampling (3-tap horizontal supersampling when
      narrowed), and subpixel edge/corner anti-aliasing on a tight click-through
      overlay while the space's own window is hidden (`T21`, `T50`), playing at
      150 % linear pace so its multi-stage motion stays crisp. On Fold: when
      compact-when-folded is enabled, the title bar smoothly shrinks to its
      compact pill (honoring its Left, Center, or Right anchor) without
      squishing the title text or right-side buttons, rounding its bottom
      corners as the body streams into the pill; when full-width, the title bar
      stays put while the body pinches into a narrow central genie waist (~24 %)
      and tapers smoothly into it without flattening. On Delete and Startup's
      Out (exit and hide), the entire space streams along one continuous curved
      Genie funnel straight into Plinth's tray icon (falling back to the
      primary monitor's notification area, then the middle of the bottom edge of
      the space's work area). Startup's In plays it backwards, out of the tray.

    A kind can limit the list: Fold offers only None, Roll, Scroll, and
    Magic lamp.
  - *Controls:* each kind has the common ones: its effect and a duration
    (100 to 1000 ms). An effect adds only the options it uses: Detail (the
    block size, grain, or edge width) for Pixelate, Dissolve, and Burn, and
    Direction (which edge; Automatic is the effect's own: the top for Roll,
    Gradient, and Bounce, the nearest for Fly) for Roll, Gradient, Fly, and
    Bounce. A control the chosen effect does not use is greyed, so each page
    keeps its shape. The controls live in a Global-only Animations group of
    pages, one per kind, so no page grows too tall for a 1080-pixel display. Each effect sets
    its own pace (amended 2026-10-22, maintainer): its row stretches the
    chosen duration and picks its progress curve, so an effect that needs
    longer, or a different rhythm, is one value in its row, not a special
    case. Burn plays at twice the chosen duration on a curve that catches
    slowly and then races, so 250 ms burns in half a second. This changes
    how Burn plays for anyone already using it, on purpose (section 3,
    "never break users"). D56 separates fresh profiles from the defaults
    used to read earlier animation settings.
  - *Windows' setting:* when Windows' "Animation effects" is off
    (`SPI_GETCLIENTAREAANIMATION`), nothing animates, the page's controls
    are greyed, and a note says why, with a button that opens the Windows
    page holding the switch (`ms-settings:easeofaccess-visualeffects` on
    Windows 11, `ms-settings:easeofaccess-display` on Windows 10). The
    page follows a change made in Windows while it is open.
  - *Reversing:* any animation can turn around at any frame and play back
    from exactly where it is. An action that interrupts an animation
    reverses it rather than starting another effect over it: hiding a
    space that is still flying in flies it back out. A space that is
    hiding ignores drops; other input works as usual.
  - *The app decides, the platform plays:* the app turns the settings and
    Windows' switch into a `Play` (effect, in or out, duration, delay,
    detail, direction) for each window and passes it with the request
    (show, hide, create, destroy, fold). The platform runs one frame per
    display refresh (amended 2026-10-19: a window timer drifted against
    the refresh and stuttered) from pure frame math in `render/`, so
    there is still no per-frame callback into the app.
  - *Frames and overlays (amended 2026-10-19, maintainer):* a frame says
    how the space's contents are drawn as one `Content` (whole,
    pixelated, lit by CRT's line), never one frame field per effect;
    Scroll's strips (T20) are a new variant. An effect that draws beyond
    the space's own window does it on an `Overlay`, chosen per effect
    with a match that holds every effect to an answer: Burn's flames
    today, with its smoke drawn under them on the same overlay (T44), and
    the magic lamp (T21), the black hole's disk (T14), and Smoke (T45)
    later.
    Each is an extension point the compiler points at, so a new effect
    never adds a branch on one effect's name.
  - *The blur:* the Acrylic and Blur material is drawn by DWM behind the
    whole window (the accent policy, D2) and can only be on or off. Roll,
    Fly, Bounce, and CRT's opening change the window's rect, so the blur
    follows them exactly. The other effects change pixels: the painter applies
    them to the tint and the contents, the same on every path. For the blur to
    follow those too, spaces move to the Windows composition engine
    (`Windows.UI.Composition`), where the blur is a host backdrop brush
    that takes the same opacity and masks (T12, T13). The painter draws
    each see-through frame's opacity and mask a second time, into the
    blur's mask, which the backdrop shows through D2D's AlphaMask effect
    (a `CompositionMaskBrush` refuses a host backdrop); Pixelate's blocks
    are not masked, so the blur only fades with them. Wherever composition
    is not available (Windows 10, or when it fails to start), spaces keep
    the accent blur: it appears at the start of an "in" and goes at the end
    of an "out", in one step. The host backdrop
    ignores Windows' "Transparency effects" switch (T1), so with the switch
    off when Plinth starts, spaces keep the accent blur too, and a
    change while it runs applies at the next start (amended 2026-10-18,
    maintainer). Clear and Solid
    spaces have no blur, so they animate fully either way.
  - *Fold, not roll-up:* "roll up" read like a kind of hiding, so a space
    collapsed to its title bar is now **folded**, and the menu says "Fold"
    and "Unfold". The config key stays `rolled_up`, so every config still
    loads, and an older Plinth still reads a newer file.
  - *Recipes, packs, GPU flames, and debug-only effects (amended 2026-12-07,
    maintainer):*
    - **Recipes (`T34`–`T39`):** simple effects move to a pure `Recipe` in
      `plinth-core/src/animation.rs` reusing the existing `Curve` type and
      accepting `Detail` and `Direction` parameters so `Fade`, `Roll`, `Fly`,
      `Gradient`, and `Pixelate` become declarative rows.
    - **Effect packs (`T40`):** `.plinth-effect.toml` packs are stored by
      file name in a kind's settings (falling back to `Fade` with a warning if
      missing), excluded from Fold unless Roll-compatible, and ship with 1–2
      example files.
    - **GPU flames (`T32`):** Step 1 click-through composition spike is
      approved to verify `WS_EX_LAYERED | WS_EX_TRANSPARENT |
      WS_EX_NOREDIRECTIONBITMAP` before committing to Step 2.
    - **Debug-only effects (`T45`):** a `debug_only: bool` flag on `EffectSpec`
      keeps experimental effects (such as Smoke) out of Settings while leaving
      them selectable in the Debug window.
  - Work items: `TASKS.md` section T.

- **D13. Graceful startup and exit (2026-10-18).** Plinth comes onto
  the screen and leaves it the way a space does, with the Startup
  animation (D12).
  - *Startup:* already so (T10): every window is created hidden, gets its
    scene, and then plays Startup's In, staggered; with takeover on,
    Explorer's icons are hidden and the desktop layer drawn first.
  - *Exit:* Exit from the tray or a space menu, and the quiet-moment
    update install, play Startup's Out on every shown space, staggered in
    reverse reading order, and only then tear down. Explorer's icons come
    back after the spaces have left, as the teardown already restores them
    after destroying every window; the watchdog still covers a crash.
  - *Limits:* the whole exit takes at most `EXIT_LIMIT` (2 s): the stagger
    shrinks to fit, and a timer tears down at the limit whatever is still
    playing. A second Exit while leaving quits at once. Signing out or
    shutting down Windows skips the animation (Windows allows an app only
    seconds there), and so do Ctrl+C in a console and a forced end, which
    nothing can animate.
  - *The app decides, the platform plays:* the app builds each space's
    `Play` and calls `Ui::quit_after(plays, limit)`; the platform plays
    them and posts the usual close when the last one ends or the limit
    passes. `Event::CloseRequested`, the save, and the teardown are
    unchanged.
  - Work items: `TASKS.md` T16.

- **D14. The debug window (2026-10-18, maintainer).** Decides F-61.
  `--debug` opens a Plinth Debug window: a live log console plus tools
  for setting up, inspecting, and breaking the app on purpose while
  developing and checking the section V rows.
  - *Who and where:* a hidden flag, like `--on-top`, accepted by every
    build. Release builds have no console, so this is their only way to
    see the log, which also helps a user attach one to a bug report. It is
    left out of `--help` and the README.
  - *The window:* its own modeless, resizable top-level window, not a
    settings page, because its actions commit at once and its console
    must stay open while the spaces and the settings window are used. A
    section list on the left, the chosen section's controls to its right,
    and the console under both. It follows the dark or light setting as
    the dialogs do. Closing it does not quit Plinth; the tray's
    "Debug…" entry (only with `--debug`) opens it again.
  - *Data-driven like settings:* the app describes the window as a
    `DebugPanel` (sections of buttons, toggles, choices, readouts, and
    tables), the platform builds it, and input comes back as
    `Event::Debug`. The panel's shape is fixed for a session; only values
    change, and the app pushes the panel only when they did. A control is
    one id, one table row, and one match arm.
  - *The console:* a `tracing` layer beside the stderr one, installed only
    with `--debug`, records into a bounded ring (10,000 lines, oldest
    dropped) from the moment `main` starts, so startup is in it. It has its
    own level, changed live from the console, and leaves stderr and
    `RUST_LOG` alone. The window shows it with a level and text filter,
    pause, auto-scroll, clear, copy, and save. A panic is logged at error
    in every build, with or without `--debug`.
  - *One way to change things:* every action calls what the menus,
    settings, and drops already call. The debug window never gets its own
    path to the model or the files. Its toggles are session-only and never
    saved; its actions record no undo entry (D11), because they are tools,
    not user edits. The animation settings are the one exception (amended
    2026-10-18, maintainer): an "Animation settings" box in Animations
    shows the kind chosen in its Kind box (Startup, Delete, or Fold), and
    an edit there is the settings window's own edit, saved at once, so an
    effect tried there stays. An open settings window shows it, and its
    Cancel keeps it. The box keeps every row for every kind and greys what
    the kind or its effect does not use, as the settings pages do, so the
    window keeps its shape. The shadow settings are a second exception
    (D15).
  - *Destructive actions* (Delete all spaces, Delete stress spaces, Crash
    now, read-only config) always ask first. The question names the config file and, when no
    `--config` was given, warns that this is the real configuration.
  - *Delete all spaces* sends every stored file to the Recycle Bin without
    asking where, unlike Delete space, which returns them to the desktop by
    default (D3): test files would
    otherwise pile up on the real desktop on every cycle, even with a
    scratch `--config`. Items listed in place are only unlisted, as for a
    single delete. A space whose files cannot be recycled stays, as Delete
    space keeps one whose files cannot be returned. *Delete stress spaces*
    does the same for the spaces "Create a stress space" made, found by the
    title it gave them ("Test: Stress 50"); a renamed one is left alone
    (amended 2026-10-18, maintainer: deleting a stress space by hand had
    put its shortcuts on the real desktop).
  - *Create test spaces* makes four ordinary spaces (Apps, Tools, Places,
    Web) through the New space path, each holding shortcuts made through
    the one shortcut writer, covering a program, a program with
    arguments, a folder, and a web address. Nothing marks them as test
    spaces.
  - *The other sections:* Spaces (fold, lock, refresh, prune, make and
    delete stress spaces), Config (dump, open folders), Diagnostics (versions, paths,
    resources, copy a report), Windows (on-top, highlight, window and
    monitor tables), System (what Windows reports), Animations (slow
    motion, ignore Windows' switch, play an effect on a space, and the
    chosen kind's settings), Takeover
    (restore or re-hide Explorer's icons, re-sync, watchdog), and
    Simulate (theme change, Explorer restart, a read-only config, a
    crash).
  - Work items: done (`archive/TASKS-done.md` section X); a new control follows
    the `TASKS.md` recipe "a debug control".

- **D15. Drawn shadows (2026-10-19, maintainer).** Moving spaces to
  composition (D12) took away the Windows 11 window shadow: it comes with
  DWM's rounded corners, and it could not fade with an animation, so
  composition spaces turned DWM's corners off. Plinth draws its own.
  - *Where:* each space gets a shadow window of its own. It is layered,
    click-through, and never activated, kept directly below its space and
    above the desktop layer, and sized to the space plus the shadow's
    reach, so clicks pass through it. Making the space window bigger was
    rejected: the margin would take clicks from the desktop and other
    apps, and every rect and hit test would shift.
  - *Which spaces:* the ones DWM casts no shadow for. That means
    composition spaces, and accent spaces whose corners DWM does not round.
    An accent space DWM rounds keeps the system shadow whatever the
    setting. Clear spaces have no edge to cast from. Desktop-hosted spaces
    and the desktop layer get no shadow either.
  - *Settings:* three look settings on the Appearance page, so a space can
    have its own. "Show shadow" is on by default, so an upgrade gets back
    the shadow composition took away. That is a change on purpose
    (section 3). "Shadow size" is how far the blur reaches, in pixels at
    96 DPI, and "Shadow opacity" how strongly the black is laid down.
    (Amended 2026-10-27, maintainer: the setting is the black's own alpha,
    not the darkest pixel. The blur leaves its peak at about three quarters
    of it below the space and half beside it; this is what shipped and what
    O3 checks.)
  - *Animations:* the shadow follows the window's rect (Roll, Fly, Bounce,
    CRT). It fades with any frame that leaves the window see-through.
    (Amended 2026-10-31: Fly and Bounce cast none while the
    work area clips them. A shadow of a new size reaches the screen a frame
    after its window, and it is hollow, so crossing the edge left an empty
    outlined box. Transformed visuals such as Black hole also cast none while
    transformed, because the stationary hollow shadow cutout would otherwise
    stay as a ghost border as the space recedes from its borders.)
  - *Debug window (amends D14):* a "Shadow settings" box edits the three
    settings as the settings window does, and saves them at once, as the
    animation settings box does. Two session-only toggles outline every
    shadow window and hide every shadow, and the Windows table lists the
    shadow windows.
- **D16. Space icons (2026-10-18, maintainer).** Decides F-62. A space can
  show an icon to the left of its title, picked from its name or chosen by
  the user.
  - *Library:* Fluent UI System Icons (Microsoft, MIT), the one-color set
    Windows 11's own icons come from, drawn in the title's color so it
    follows the theme. The Segoe Fluent Icons font was ruled out: it is
    only on Windows 11, has no keywords, and its terms do not cover
    shipping it. Sets are read in the Iconify JSON format, which every
    candidate set is published in, so more sets can become a user's choice
    later (the colorful Fluent System Color Icons and Fluent Emoji Flat
    first, then Lucide, Phosphor, Tabler, or Material Symbols) with no new
    loader. Each set's license and author show on Settings > About, and
    `NOTICE` names the sets Plinth offers.
  - *Packs (amended 2026-10-18, maintainer: scaffold for more packs soon):*
    every set is one row of a table (prefix, upstream package and version,
    the size and style kept, a revision, its curated words, its credits),
    and everything else (the cache, the download, the picker, the saved
    names) is keyed by the set's prefix. Adding a pack is a row plus its
    published file; no code names Fluent outside its row. The picker shows
    a choice of set once there are two.
  - *Delivery:* downloaded on first use, not bundled. A script trims the
    pinned upstream set to one size and style and publishes it as an asset
    of Plinth's own GitHub release, signed with the updater's minisign
    key (D6). Plinth fetches it the first time an icon is needed (a new
    space with an automatic icon, or the picker opening), verifies it, and
    keeps it under `%LocalAppData%`; a release that needs a newer set
    fetches it once. Offline or on a failed check, spaces show no icon and
    the picker says why; nothing else waits on it.
  - *Consent (amended 2026-10-18, maintainer):* D6's promise holds: no
    network traffic unless the user starts it or opts in. An automatic
    request waits for a space menu, tray interaction or icon action.
    A timer could take focus while the user typed elsewhere. Default to
    "No thanks" (amended 2026-12-17). Plinth asks once whether to download the icons
    from GitHub, and saves the answer (allowed or declined); the General
    page can change it. The starter layout uses no title icons and asks
    for no downloads (D56). Declined, spaces show no icon and
    the picker says so. A build with no signing key cannot verify a set, so
    it does not ask, saves no answer, and greys the General page's choice
    (amended 2026-10-31, maintainer).
  - *Matching:* pure and unit-tested, outside the platform. The space's
    title is split into words and scored against a curated table of
    English words to icon names ("games", "work", "photos", "school"), then
    against the set's own names and aliases. A word that finds no icon as
    written or in the singular also tries its "-ing" stem ("browsing" to
    "browse"), and then a curated word or icon name at its start or end
    ("artcraft" to "art"); the stem is tried only after the word itself
    finds nothing, so a title that picks an icon today keeps it. The best
    score wins; ties break by a fixed order; below a threshold, no icon.
    Other languages follow M9.
  - *Model:* each space stores its icon as automatic, none, or a chosen
    set and name, a `#[serde(default)]` field changed through a `Command`.
    Icon names are saved, so a set's trimmed copy never renames or drops
    one it has shipped. The match runs again when an automatic space is
    renamed; a chosen icon never changes by itself.
  - *Existing spaces:* default to no icon, so nothing changes under current
    users. New spaces start automatic; the New spaces page gets an "Icon"
    choice (Automatic or None).
  - *Changing it:* while the title is being renamed, the icon becomes a
    button that opens an icon picker: a search box, a grid, and Automatic
    and None. The picker is its own activated window, as the color picker
    is, since spaces never take keys. A space's Settings page has the same
    picker beside its title.
  - *Interaction (amended 2026-10-18, maintainer):* changing the icon is
    part of renaming. Outside a rename the icon is display only: no hover,
    no cursor change, no click, and no menu entry. Once a rename starts,
    the icon (or a placeholder, for a space with none) becomes a button,
    and one click opens the picker; the rename stays open behind it. The
    picker's choice applies at once.
  - *Settings (amended 2026-10-18, maintainer):* a space's header pairs its
    icon with its name, as the space does on the desktop, and the scopes
    pane shows each space's icon beside its name. Double-clicking the
    header's name renames the space inline; during that rename the icon
    becomes the same button. Both apply at once, as a desktop rename does,
    so the window's Cancel does not undo them. (Amended 2026-11-04,
    maintainer, by D26: double-clicking the header's icon opens the picker
    at any time, not only during a rename, and a space with no icon always
    shows the placeholder there. The desktop rule is unchanged.)
- **D17. Views, sort rules, and lens settings (2026-10-21, maintainer).**
  Decides M4 phase 4 (F-08, F-09, F-17's Lenses page, F-31's kept rule).
  - *Telling a lens from a space:* each row of the settings window's
    scopes pane gets a glyph for its kind (Global, space, lens), from
    Segoe Fluent Icons (Segoe MDL2 Assets on Windows 10), so it follows
    DPI and dark mode. On the desktop, a lens's title bar shows its
    folder's own shell icon, so a lens on Downloads shows the Downloads
    icon. A normal space's title bar is unchanged.
  - *Views belong to every space,* not only lenses. Normal-space items
    carry the same facts (size, type, date), and a lens-only path in the
    renderer would be the special case rule 2 forbids. The views are
    Explorer's eight (Extra large, Large, Medium, and Small icons, List,
    Details, Tiles, Content), with Explorer's Ctrl+Shift+1..8. A view is
    per space, as Explorer keeps one per folder, so it lives in `Space`,
    not `SpaceLook`, as tabs do (J1). The default view, "Settings icon
    size", is today's: the look's icon size, Ctrl+wheel, and Match
    Explorer (D9) as before. The four icon views set a fixed size for that
    space (256, 96, 48, and 16 px at 96 DPI), which Ctrl+wheel leaves
    alone, as it leaves a customized Custom look alone. List, Details,
    Tiles, and Content place items by their order and never write
    `Item.position`, so switching back to an icon view restores a hand
    arrangement. (Amended 2026-11-02: Small icons places items by order too,
    since W16; the three larger icon views keep the grid.) (Amended 2026-11-02,
    maintainer; landed with `TASKS.md` P14c: those three views use Explorer's
    measured cell and never the look's, so the look's spacing applies only to
    "Settings icon size". Scaling the whole cell by icon size made three Extra
    large columns about 1,500 px wide. No release has these views yet, so this
    lands before the next one, and no saved space needs a migration.)
    (Amended 2026-11-11, maintainer: the cell is as wide as Explorer's narrowest
    column and as tall as the item draws with the space's label lines and
    size. Explorer's rows grow to their longest label, which one row height per
    space cannot copy, and its row would clip Plinth's looser label. The
    icon stops at 256 physical pixels, as Explorer's Extra large does.)
  - *One sort rule for both kinds:* `SortRule { key, descending,
    folders_first }`. A space keeps its last rule, and "Keep sorted"
    decides whether it holds as items come and go. A lens is always kept
    sorted, since its items have no saved positions. Dragging to rearrange
    a kept-sorted space is refused, as Explorer refuses it in a sorted
    folder. Sort by ▸ takes Explorer's folder shape: the keys as radio
    items, then Ascending and Descending, then Folders first and Keep
    sorted (checked and grey on a lens).
  - *The status bar* is per-space chrome too, not a look setting. A look
    setting cannot be on for lenses and off for spaces while both follow
    Global. It shows Explorer's segments ("12 items", "3 items
    selected", and the selected files' size) on the left. On the right
    it has Explorer's two view buttons: Details (Ctrl+Shift+6), "Displays
    information about each item in the window", and Large icons
    (Ctrl+Shift+2), "Displays items by using large thumbnails". It is off
    for new spaces and on for new lenses, from the Lenses defaults page.
    Spaces that exist before it lands keep it off.
  - *A lens's title* follows its label setting: the folder's name (the
    default for a new lens), its path from the user's profile folder
    (`C:\Users\me\Documents\Work` shows as `Documents\Work`, and a folder
    outside the profile shows its full path), the full path, or custom
    text. Renaming the title by hand (F2, or the Lens page) makes it
    custom. A lens that predates the setting loads as custom, so its
    title does not change under the user.
  - *Settings pages:* every space lists a View page (the view, the status
    bar, and the sort rule), always enabled like Shortcuts, because
    views are not part of the look. A lens also lists a Lens page (its
    folder, its title, and hidden files). Global gains a Lenses page that
    holds the defaults for new lenses. View and Lens edits preview, and
    Cancel undoes them. Change folder… commits at once, as the menu
    does.
  - Lenses are unreleased (2026-10-21), so `FolderView`'s sort fields may
    move into `SortRule` without a migration.
  - Work items: done (W8-W23, `archive/TASKS-done.md` section W).

- **D18. Lens and view extras, M4 phase 5 (2026-10-21, maintainer).**
  Builds on D17. It was planned to ship after v0.3 so it would never hold
  up the lens release; it landed first, so v0.3.0 includes it (amended
  2026-10-31, maintainer).
  - *Browsing into subfolders:* double-clicking a real folder in a lens
    shows that folder in place, as Explorer does. A shortcut to a folder
    still opens as today, because a shortcut can point anywhere. A Back
    button in the title bar, Alt+Left, Backspace, Alt+Up, and the mouse's
    back button go to the parent. A lens never goes above its own folder.
    The folder shown is session state: a restart, or Change folder…,
    returns to the lens's folder. The title bar shows `Root › Sub`; the
    scopes pane and the settings window keep the lens's own title.
    Every file operation (drop, paste, new shortcut, delete) acts on the
    folder shown, and the storage-folder rule (D3) applies to every folder
    shown, through its final path, so a junction cannot lead into the
    store.
  - *Group by,* for every space, with Explorer's keys and group names.
    A grouped space places items by group and order, and dragging to
    rearrange is refused, as for Keep sorted. Folded groups are session
    state. An item in a folded group cannot be selected: Ctrl+A and the
    marquee skip it, and folding a group drops its items from the
    selection, so a delete never acts on files the user cannot see.
  - *Ctrl+wheel through the views:* on a space set to one of Explorer's
    views, Ctrl+wheel and Ctrl+Plus/Minus step through them in the View
    menu's order and stop at the ends; Ctrl+0 returns to "Settings icon
    size". The zoom pop-up does not show for a view step. A space on the
    default view zooms exactly as D9 says. Amended 2026-12-09 (maintainer,
    D52; C59): unified with per-space 16–256 px zoom behind a toggleable
    Explorer-style view-crossing setting.
  - *Lens filters:* "Show only" and "Hide" lists of `*` and `?` wildcards,
    separated by `;`, matched without case against names only. "Show
    only" applies to files, so folders stay browsable. "Hide" applies to
    both. No regular expressions: a hand-written matcher is linear in time
    and adds no dependency. Pattern count and length are capped, and
    clamped when the config loads. A lens whose filters hide everything
    says so in its placeholder.
  - *File name extensions* per space: Automatic (today's rule: Explorer's
    setting under Match Explorer, else hidden), Show, or Hide.
  - *Details columns:* Name is always first and always shown. Explorer's
    header menu chooses the others; dragging a divider resizes and
    dragging a header reorders. Widths and order are kept per space.
    Date created joins as a column and a sort key. It comes from the same
    listing record as the other dates, at no extra IO.
  - *Compact view* per space, as Explorer's. It tightens the views that
    place items by order. The icon views keep the Layout page's spacing,
    so there is one spacing control per view.
  - *The lens's path as a tip* on hovering its title, read from the
    model and never from the disk.
  - *The default view for new spaces* goes on the New spaces page; its
    default is today's view.
  - *The rest of F-40:* Explorer's desktop offers only icon views, which
    the default view already follows. A check confirms this, then F-40
    closes.
  - Work items: done (W24-W49, `archive/TASKS-done.md` section W).

- **D19. A lens follows its folder (2026-10-29, maintainer).** Resolves
  open question 5 and decides F-67.
  - When a lens's folder is renamed or moved, the lens follows it, but
    only on the same volume, where a move is a rename the watch's handle
    follows. It never follows into the Recycle Bin (deleting in Explorer
    moves a folder there) or into Plinth's storage folder (D3). In
    every other case it says "Folder not available", as today.
  - Following is one undo entry, as Change folder… is. Ctrl+Z points the
    lens back at the old path.
  - The lens says where it went. Plain text along the bottom of its content
    area reads "Folder moved:" and the new path for about 3 s (drawn like the
    placeholder, amended 2026-11-15, maintainer), and a log line records the
    move. `SpaceScene::notice` is a general space notice, drawn and timed so
    later messages reuse it.
  - A lens browsed into a subfolder (D18) whose subfolder moves returns
    to its own folder.
  - Amended 2026-11-02 (maintainer): a browsed lens holds its watch on its
    own folder and lists the subfolder it shows, because Windows refuses to
    rename a folder while a directory below it has an open handle. Renaming
    the lens's own folder therefore stays possible, and the lens follows it;
    a renamed subfolder still returns to the lens's own folder.
  - F2 on a lens's title stays a nickname, never a folder rename (W46).
    Renaming the folder from Plinth is a later, explicit
    "Rename folder…" in the lens menu.
  - Work items: `TASKS.md` W45.

- **D20. Translation format (2026-10-29, maintainer).** Resolves open
  question 4 for F-60. Messages use Fluent (`fluent-bundle`), so plurals,
  named placeholders, and grammar live in the translator's file. Catalogs
  are embedded in the executable, so the portable zip stays one file. A
  test checks that every key the code uses has English text. The rest of
  the design is R18 in `TASKS.md`.

- **D21. Measuring guides (2026-10-29; amended 2026-12-09).** Decides F-66
  and F-35 (M6 item 4). Moving and resizing snap magnetically to sibling
  spaces' edges and centers, workspace centers/margins, and an inferred
  auto-gap gutter (the median existing gutter between neighboring spaces on
  the same monitor, or the DPI-scaled default gutter) before falling back to
  the uniform DPI grid (`WindowSettings::snap_to_spaces`); holding `Alt`
  bypasses both space and grid snapping (and cell-fitting on resize).
  `WindowSettings::show_measuring_guides` controls live alignment lines and
  pixel gap badges (with `= N px` for matched equal gutters) rendered in a
  click-through `UpdateLayeredWindow` overlay (`win32/guide_overlay.rs`). Both
  toggles sit on the Desktop settings page under "Moving and resizing spaces".

- **D22. Resizing follows the view's grid (2026-10-31, maintainer).**
  Resolves the rest of F-03's whole-cell fit for the views added in D17.
  - "Snap resized spaces to whole columns and rows" keeps its name, field
    (`GridSpec::fit_to_grid`), and default, but fits to the current view's
    cells: icon cells for the icon views; Small icons, List, and Tiles' own
    cells; Details and Content rows only, with the width left free at the
    `snap` step. Details' header and a space's status bar count as chrome.
  - The resize dead zone is half an item's shorter side (a row view uses its
    row height), never less than half `snap`, so a wide List cell does not
    make the grab sluggish.
  - Amended 2026-11-02: the smallest a space resizes to follows its view:
    one cell high below the title, status bar, and any header, and one cell
    wide when the view has columns. Details and Content keep the icon grid's
    minimum width.
  - Work items: `TASKS.md` C11.

- **D23. Fit to contents on an item's menu (2026-10-31, maintainer).**
  - An item's right-click menu in a space offers "Fit to contents" beside
    Plinth's Rename, before Explorer's own entries. It fits the space
    that holds the item, as the space menu's entry does, and is greyed when
    the space is locked or already fits. A desktop item's menu does not
    offer it.
  - Fit to contents never makes a space larger than the work area of its
    monitor; an icon view that is capped scrolls. This closes the gap where
    only the order-placed views were capped.
  - Amended 2026-12-15. All entry points use the monitor containing the
    space's center. Ask before the fit would occupy more than 30% of its
    usable area or overflow either dimension. Cancel is the default.
    Continue shifts the space inward as needed and caps it to the work
    area. Overflow scrolls. A lens follows D29.
  - Work items: `TASKS.md` C12.

- **D24. Details scrolls sideways (2026-11-02, maintainer).** Columns past a
  space's width are cut off today; Explorer scrolls them.
  - The offset is session state in `ViewCache`, beside the scroll, and is never
    saved. It is clamped where it is read, with
    `details_max_scroll(columns, width, padding)`, so a resize, a column change, or
    a view change needs no code of its own.
  - `details_columns` shifts each column's `rect.x` by the offset, in that one
    place. Header and cell painting, `divider_at`, `column_drop_index`, and the
    header's hit test read those rects, so they follow it. The header scrolls with
    the columns and never with the rows.
  - It costs what vertical scrolling costs: a notch rebuilds the scene, and a scene
    holds only the visible rows.
  - List keeps its one `ScrollAxis`. Only Details gets a second offset.
  - Shift+wheel and the tilt wheel scroll the columns.
  - Amended 2026-12-15. Both axes in Details and the single bar in other
    views support dragging the thumb and clicking its track to page.
    The track takes precedence over the items and resize edge beneath it.
  - Work items: P15a-P15f, done; their checks are in `TASKS.md` section V.

- **D25. Measuring labels in a space (2026-11-02, maintainer).** For "Size all
  columns to fit" and List columns sized to the longest label.
  - The seam is `Ui::measure_label_widths(&[&str], font) -> Vec<i32>` over
    DirectWrite, which is what draws these labels. The app stays Win32-free.
    As built (P16b), the font is the `ItemLayout` and label size the scene
    already carries, which pick the format the painter draws a name with.
  - There is no worker and no cache, so nothing has to show "until it answers".
    Character count picks the candidates: scan the labels without measuring, keep
    the longest 64, and measure only those. A wide label short on characters can
    come out a few pixels short, so the width gets a small slack.
  - Fitting columns measures Name that way, and the other columns on their visible
    rows: dates and sizes are nearly one length, and are formatted only for visible
    rows.
  - No scene or wheel notch measures.
  - This is for what Direct2D draws. The settings window's native controls draw
    with GDI and already measure with `DT_CALCRECT`, so R18 starts from that.
  - Work items: `TASKS.md` P16.

- **D26. Settings window polish (2026-11-04, maintainer).** Decides F-68.
  - *Scope follows what changes (amended 2026-12-16, maintainer).*
    Keep application and Windows integration in Plinth. Put shared space
    and lens settings in All spaces. This supersedes the earlier placement
    of space controls. Folding and animation effects can each follow All
    spaces or be customized separately from appearance (D12, D36). Startup
    order and spacing in time coordinate the whole desktop and stay shared.
  - *Wheel over a drop-down (amended 2026-12-16).* Settings and Debug keep
    the native Windows behavior so users can step one item per notch without
    opening the list. Sliders still pass the wheel to the page.
  - *The highlight fades.* The outline that marks the space selected in the
    settings window fades in (150 ms) and out (250 ms) rather than switching.
    It still holds for the same time. The platform plays the fade, so the app
    goes on sending a plain on or off. While Windows' "Animation effects" is
    off, it switches as before, which is the same rule `play_for` follows.
  - *The space's header.* On a space's page, the icon and the name sit on
    one line. Double-clicking the icon opens the icon picker. Double-clicking
    the name opens an inline edit, and Enter saves it. A space with no icon
    always shows the placeholder there, so there is something to
    double-click. This amends D16's *Settings* rule, under which the header
    icon took clicks only during a rename. Neither part has a keyboard path
    yet; that waits for M7's accessibility work.
  - *Long names.* A name too long for the header scrolls slowly to its end
    and back, pausing at each end, and shows in full in a tooltip. Only the
    header scrolls. A scopes-pane row ends in an ellipsis and gets the
    tooltip, because several rows moving at once would be noisy. While
    "Animation effects" is off, the header ends in an ellipsis too.
  - *Cards.* Every page groups its fields on cards, as Windows 11's Settings
    does. A heading sits above its card, a hairline divides the rows, and a
    note right after a field becomes that field's grey description. The
    grouping is read from the page's existing `Heading` fields, so the form
    data does not change. Pages whose one heading covers unrelated fields
    are split into smaller groups. No setting moves to another page. One
    note does: the Colors page's note on materials goes to the Appearance
    page, which it describes.
  - *Grouped by what a setting changes (amended 2026-11-30, maintainer).*
    The old layout confused its own maintainer, so settings do move. The
    Global scope mixed three things and becomes two: Plinth (the program
    itself) and All spaces (the look and defaults spaces share). The look has
    four pages, each holding every setting of what it names: Theme & colors,
    Background, Border & shadow, and Icons & labels, in place of Appearance,
    Labels, Layout, Colors, and Advanced. Animations are one page with a card
    per kind. Takeover and snapping have a Desktop page, updates join About,
    and Fit to contents, which acts on one space, is on its View page. A
    space's Shortcuts and a lens's Lens page are named Items and Folder.
    Field ids and the saved configuration do not change.
  - *Saying what is going on (same day).* The header names the scope and the
    page. A line under it says what the page applies to, and on a space's look
    pages whether the space follows All spaces, with the button that changes
    it, in place of the "Customize this space" check box. A customized space
    is marked in the scopes pane, and one that follows is no longer dimmed,
    which read as disabled. A greyed group says why, and an action that Cancel
    does not undo says so.
  - *No fonts for Plinth's own windows (same day).* Nobody should want or
    need to change how Settings and the dialogs look, so only the spaces'
    text roles are offered, loaded, and saved. The debug window's session-only
    box still lists every role.
  - Work items: `TASKS.md` section G, and S11 and S12 (amended the same day).

- **D27. Draw a space on the desktop (2026-11-13, maintainer).** Decides
  F-69.
  - *The gesture.* A right-button drag that starts on an empty spot of the
    desktop draws a lasso rectangle, as it does in Explorer. The menu that
    opens on release offers "New space here" and "New lens here…", and the
    new space or lens takes the drawn rectangle. A right click without a
    drag is unchanged: the plain entries, placed by D10.
  - *The rectangle.* The space takes the drawn position and size, snapped
    to `snap`. With "Snap resized spaces to whole columns and rows" on
    (`GridSpec::fit_to_grid`), its size fits whole cells of the new space's
    view, as a resize does (D22). It is never smaller than that view's
    smallest size and stays inside its monitor's work area. D10's placement
    does not apply, so it may overlap another space: the user drew it there.
  - *Icons inside.* "New space here" makes an empty space. When the lasso
    holds desktop icons, a second entry, "New space with these N items",
    also moves them in, as a drop into a space does. A lens never takes
    them, since it shows a folder.
  - *Undo.* One entry each, as a new space or lens is today (D11); "with
    these N items" is still one entry.
  - *Both desktops, as one piece of work.* It works on the taken-over
    desktop, where Plinth owns the right button and the menu, and on
    Explorer's own (takeover off). F-69 is done only when it
    works on both. On Explorer's desktop Plinth has to learn the
    rectangle from outside, and Explorer's menu carries only Plinth's
    registry verbs (F-52), so that half needs a design: `TASKS.md` C13,
    settled before any of the code lands.
    - *Amended 2026-12-07 (maintainer):* when takeover is off and either
      Explorer-desktop lasso (`F-69`) or empty-desktop double-click Quick-hide
      (`F-10`, `D35`) is enabled, one shared `WH_MOUSE_LL` hook on
      `win32/hook_thread.rs` observes desktop mouse input without ever
      swallowing or delaying events (auto-reinstalled if dropped). How
      "New space here" / "New lens here…" / "with these N items" reach
      Explorer's menu and how icons inside the lasso are read remain `C13`'s
      technical spike.
  - Work items: `TASKS.md` C13-C16.

- **D28. Items hug as Explorer's do (2026-11-14, maintainer).** An item's
  highlight in an icon view filled its whole cell, so it was much larger
  than Explorer's and uneven around the icon: 71 × 88 px beside Explorer's
  74 × 62 for the same one-line name.
  - *The highlight hugs the item.* It covers the icon and the lines the
    item's own label takes, as Explorer's does, so a one-line name gets a
    shorter highlight than one that wraps. Its sizes were measured on
    Explorer's desktop on Windows 11 at 100 % with 40 px icons: 2 px above
    the icon, the label close under it, 2 px below the label, and one pixel
    short of the next cell. The hover and the focus rectangle follow it.
  - *Rows are tight.* A space's row is as tall as an item draws with the
    look's label lines, plus that one pixel. It is no longer Explorer's
    row step, which leaves an empty band under every item (92 px on that
    desktop, where two label lines need 79). This amends D9's "1:1 with
    the desktop": a space that matches Explorer keeps Explorer's icon size
    and column, and its rows are closer together than the desktop's.
  - *Every icon view.* Match Explorer, Custom, and the fixed icon views
    (D17) share the rule. Custom keeps its icon spacing between the rows.
    The desktop layer keeps Explorer's own cell, since its items sit where
    Explorer put them, so only its highlight changes.
  - *Existing spaces* change on upgrade, on purpose (section 3, "never
    break users"): a space that sizes itself gets shorter, and a space the
    user sized keeps its size and fits more rows.
  - *A click* still lands on the whole cell, so the strip under a one-line
    name in a two-line row selects that item.
  - *Measuring.* A label's line count comes from DirectWrite when a scene
    is prepared and is remembered per label, so a hover or a selection
    change measures nothing again. This is the painter's own measuring,
    apart from D25's seam for the app.
  - *Check boxes (2026-12-01, maintainer).* Explorer's windows put an icon
    view's check box in the highlight's corner, and its desktop on the icon's.
    A space follows the windows in every icon view, Match Explorer included,
    although its highlight's size is the desktop's. The desktop layer follows
    the desktop.

- **D29. A lens keeps its size (2026-11-30, maintainer).** An icon-view lens
  the user had not sized resized itself with every change to its folder, so
  it moved its own edges with nobody at the mouse.
  - *By default* no change to the contents resizes a lens, and neither does a
    refresh: it keeps its size, flows its items to its width, and scrolls.
    Existing lenses change on upgrade, on purpose (section 3, "never break
    users").
  - *"Resize to fit when contents change"* turns the old behavior on. It is
    per lens, on the Folder page, with a default on New lenses, and is off in
    both. It applies from the folder's next change. As before, a lens the
    user sized keeps that size.
  - *A new lens* opens at the New spaces page's size.
  - Amended 2026-12-15. Manual Fit is available on an unlocked lens only in
    Details. A folder can have arbitrarily many rows, so keep the height
    and fit the columns and window width together, shrinking or growing.
    Measure headers and the entire current listing in batches, including
    offscreen rows. The header menu's separate command still uses D25's
    sample. Leave the automatic resize preference alone.
- **D30. Smart lenses (2026-12-02, maintainer).** Decides F-72, from idea
  Y2. A lens can be a query: "Show at most" N entries and "Modified" in the
  last N days, two dropdowns in the Folder page's Filter, both off by
  default.
  - *Both apply to files and folders alike*, unlike "Show only", which keeps
    folders browsable (D18): a smart lens is about recency. An entry with no
    modified time is left out while a window is set.
  - *Order:* the filters and the window first, then the sort, then the
    limit, so "the 20 newest" is a sort by Date modified with the newest
    first and a limit of 20.
  - *Aging:* the window's cutoff moves once an hour, so an entry leaves a
    lens within an hour of aging out even when its folder never changes.
    The worker builds the list again from its last listing, without reading
    the folder.
- **D31. OneDrive status icons outside Details (2026-12-04).** Decides `C31`
  under F-73. On a OneDrive lens, non-Details views (Extra large / Large /
  Medium / Small icons, List, Tiles, Content) draw the item's `CloudStatus`
  glyph inline immediately before line 1 of the item label (`12.0` px glyph +
  `3.0` px gap at 96 DPI, scaled by `text_dpi`), rather than leaving
  non-Details views indistinguishable from local folders.
  - *Icon grid (`ItemLayout::Grid`):* reserving the leading prefix narrows
    the label box and switches the label to left-aligned wrapping so line 2
    aligns under line 1 to the right of the glyph; `label_lines` narrows its
    measurement width by the same prefix so 1- vs 2-line highlights match the
    drawn text.
  - *Row/tile views (`Inline`, `Tiles`, `Content`):* only line 1 shifts right
    (`Tiles` lines 2-3 and `Content` metadata stay aligned). `Details` keeps
    the `Status` column only.
  - *Rename & tooltips:* inline rename hides the status glyph and keeps the
    full unshifted edit rect; non-Details views keep Explorer's standard item
    info tip. Non-OneDrive lenses and normal spaces keep `CloudStatus::None`
    with zero layout or measurement change.
- **D32. Peek overlay (2026-12-06, maintainer).** Decides F-13 (`C24`).
  - *Trigger & dismissal:* Toggle on a configurable global hotkey
    (`WindowSettings.peek_hotkey`, default empty/unbound; never hardcode
    Windows-reserved `Win+Space`) and a **"Peek spaces"** tray menu entry.
    *(Amended 2026-12-07, maintainer, `C56`:* an opt-in **"Use Win+Space for
    Peek"** toggle, off by default, lets the low-level keyboard hook catch
    `Win+Space` when explicitly enabled, with a note warning that it overrides
    Windows' input-language switcher.)
    Dismisses on: pressing the hotkey again, `Esc` (caught via a lightweight
    keyboard hook flag even while a maximized app holds foreground focus),
    clicking outside spaces (other apps, Explorer desktop, or the takeover
    desktop layer), opening a non-folder item (browsing into a lens subfolder
    stays Peeked), or completing a drag out.
  - *Z-order & isolation:* Promotes visible non-hosted, non-`--on-top` spaces
    and their shadows into the topmost band directly below the lowest foreign
    topmost window (keeping taskbars usable, matching `Win+D`'s shield
    placement), tracked in a dedicated Peek state in `zorder.rs` separate from
    `runtime.on_top` and the `Win+D` shield so `on_window_pos_changing`,
    `reanchor_desktop_stack`, and `shield_for_show_desktop` never sink Peeked
    spaces early. On dismiss, demotes them back to non-topmost and re-anchors
    directly above `desktop_shell::icon_host()`.
  - *Visibility, animation, and modes:* Instant z-order jump when spaces are
    already visible. If spaces are hidden when Peek starts, temporarily show
    them using Startup's In animation and re-hide them with Startup's Out
    animation on dismiss. If `--on-top` (or Debug's "Keep spaces above other
    windows") is already on, leave z-order alone so dismissing never clears
    `--on-top`. Folded spaces stay folded.

- **D33. Inline search/filter bar (2026-12-06, maintainer; amended
  2026-12-13)** (F-71):
  - *Trigger & placement:* `Ctrl+F` while a non-folded space is current (plus
    a space-menu `"Filter items…"` item, disabled when folded) opens an
    inline search/filter bar inside the space's title bar so the content
    viewport never shifts. On wide spaces and merged tab groups it sits on the
    right beside the title or shortened tab strip (left of any fold button or
    lock glyph); on narrow spaces it spans the title slot (leaving any Back
    button and title icon visible and hiding title tabs while active). An
    active inline title rename suppresses the filter box without discarding
    its query.
  - *Type to filter:* `WindowSettings.type_to_filter` (global, off by default,
    under `Settings > Plinth > Desktop`) lets typing any non-whitespace
    character in a space or lens open and type into the filter bar instead of
    Windows type-to-select (while the taken-over desktop layer keeps
    type-to-select).
  - *Per-space session lifecycle:* Each space keeps its own session-only
    filter query and open state; nothing is persisted to config and nothing
    enters the undo stack. Clicking outside the filter bar (on items, on
    another space, or outside Plinth) unfocuses the bar while keeping it
    open and active until dismissed with `Esc` (on an empty query) or the
    bar's `×` clear button, or closed automatically when the space is folded
    or deleted.
  - *Matching & composition:* Case-insensitive substring match over
    displayed item labels (`item_label`), applied in memory on top of
    `Space.items` without mutating `Space.items` or stored `Item.position`.
    Composes cleanly on top of a lens space's Folder-page filters. Outer
    space size stays fixed while filtering. In-space drag-to-reorder is
    disabled while a non-empty filter is active (drag-out and drops into
    the space still work).
  - *50,000-item budget:* Pure `FilterQuery` matching + `FilterProjection`
    index mapping composed with `ViewLayout` and `Grouping` so hit tests,
    marquee selection, keyboard navigation, and scrolling see only matching
    items without re-reading disk. Status bar shows `"M of N items"` while
    filtered and `"No items match \"...\""` when empty.
  - *Keyboard focus & hand-off:* Typing uses `EDITING | FILTERING` hook
    mode (reusing `TextEdit`). `Down`/`Up` moves keyboard focus into matching
    items while keeping the bar open; `Enter` opens the selected match (or
    the first match if none is selected) and keeps the bar open; `Esc`
    clears a non-empty query first and closes the bar when empty; `Ctrl+F`
    while focused selects all query text (while `Ctrl+F` in other apps is
    untouched); `Alt` or `Win` unfocuses without clearing and passes through.
- **D34. Privacy mode and capture exclusion (2026-12-07, maintainer)** (`F-70`,
  `F-98`, `C25`):
  - *Scope & persistence:* A per-space `Space` flag (saved in config, not in
    `SpaceLook`) plus a session-only global Privacy mode toggle (tray menu,
    hotkey, and Settings).
  - *Reveal behavior:* Hovering anywhere over a masked space reveals its icons
    and labels (with a brief leave delay so moving into a context menu does not
    flicker). Active keyboard selection or inline rename inside the space also
    keeps it revealed.
  - *Masking visuals:* Blurred item icons via Direct2D `CLSID_D2D1GaussianBlur`
    on the composition / `ID2D1DeviceContext` path with a CPU pixelate fallback
    on plain `ID2D1HwndRenderTarget`, redacted pill bars for labels, masked
    Details columns (Date/Type/Size), and suppressed hover info tips while
    masked.
  - *Capture exclusion (`F-98`):* A companion toggle on spaces applies
    `SetWindowDisplayAffinity` with `WDA_EXCLUDEFROMCAPTURE` (Windows 10 2004+)
    to the space window, its shadow, and its overlays so spaces remain visible
    to the user on screen while omitted from screen shares and screenshots.
  - *Decided 2026-12-12 (maintainer, `C25c`):* a space's menu holds a
    "Privacy" submenu after "Lock position" with "Privacy mode" and "Hide
    from screen capture". In Settings, a space's View page has a Privacy card
    with both, and Plinth › General has "Privacy mode for all spaces",
    which acts at once, is never saved, and is not undone by Cancel. Global
    Privacy mode masks spaces and lenses only, never the taken-over desktop's
    loose icons. A space masks again 400 ms after the pointer leaves it, the
    grace hover-fold uses (D36).
  - *As built (`C25d`):* the painter picks the blur by what a target can do,
    not by its kind. On Windows 10 and 11 a plain `ID2D1HwndRenderTarget`
    also runs effects, so every space blurs, and the CPU pixelate runs only
    where an effect fails. Label bars are sized from the font, not measured.
  - *Decided 2026-12-12 (maintainer, after `C25d`):* what Privacy mode hides
    is the user's choice, one for every space, on Plinth › General under
    "Privacy mode for all spaces", saved and backed up with the settings:
    "Blur icons", "Hide item names and details", and "Hide titles and tabs"
    (the title and the names of the title bar's and the tab strip's tabs,
    as bars; the title icon stays), and "Show a space when you point at it".
    Titles are shown by default; the others are on, so Privacy mode does
    what it did before. Item info tips follow the names, and a lens's title
    tip the titles. With pointing off, a rename or the keyboard still
    reveals a space. The choices preview at once and Cancel puts them back.

- **D35. Quick-hide (2026-12-07, maintainer)** (`F-10`, `F-11`, `F-77`, `C36`):
  - *Trigger:* Double-clicking an empty spot of the desktop toggles Quick-hide
    (alongside a tray entry and global hotkey). On the taken-over desktop the
    layer handles the double-click; when takeover is off, the shared
    `WH_MOUSE_LL` hook (`D27`) detects empty-desktop double-clicks without
    swallowing input.
  - *Scope & exceptions:* Hides spaces and desktop icons together (hiding the
    takeover layer, or Explorer's listview via `desktop_icons::hide` with the
    watchdog armed). A `"Keep loose icons visible"` global option leaves desktop
    icons visible, and a per-space `#[serde(default)]` `"Never hide"` flag keeps
    chosen spaces visible.
  - *Reveal & animation:* Double-clicking empty desktop again, the tray entry,
    or the hotkey restores hidden spaces and icons using Startup's Out and In
    animations (`D12`). Peek (`D32`) remains a temporary reveal while hidden.
    Idle auto-hide (`F-11`) is kept as a separate follow-up task (`C36d`).

- **D36. Fold open modes, compact folded bars, and title fold button (2026-12-09,
  maintainer).** Decides F-04 and F-78 (`C37`).
  - *Per-space policy.* An explicit `FoldSettings` on `Space` overrides
    `WindowSettings.new_space_fold` (D26). The controls cover
    `open_mode` (`Manual`, `Hover`, or
    `Click`), `hover_delay_ms` (`0..=2000`, default `250`, where `0` is instant),
    `idle_fold_secs` (`0..=3600`, default `0` = off), `compact` (D56),
    and `anchor` (`Left` default, `Center`, or `Right`).
  - *Title-bar fold button:* `Theme::fold_button` (`FoldButtonVisibility`:
    `OnHover` default, `Always`, or `Hidden`) lets users show or hide the
    chevron button on the right of the title bar (left of the lock glyph when
    locked) globally or per space.
  - *Temporary auto-unfold & safety:* Opening via `Hover`, `Click`, or an OLE
    drag held over a folded space (~400 ms) is session-only (no config save or
    undo entry). Leaving the space re-folds it after a 400 ms grace delay;
    open context menus, inline rename, open filter bars, and active drags pause
    mouse-out and idle folding. Clicking the fold chevron (`^`) or double-clicking
    the title bar while temporarily unfolded folds immediately; the space menu
    offers **Unfold (keep open)** to pin it open via `Command::SetFolded`.
  - *Compact folded bar:* When `compact` is on and the space is folded, its
    title bar shrinks horizontally to fit its Back button (if any), icon,
    measured title, fold button, and lock glyph, anchored `Left`, `Center`, or
    `Right` inside `Space.rect`. Dragging the compact pill translates
    `Space.rect` by the same delta, and starting inline rename (`F2`)
    temporarily expands the bar to fit; grouped spaces keep full width so tabs
    stay usable.
  - *Supersedes Y14:* Hover-unfold covers peeking into a folded space without
    moving neighbours, while pop-up peeking without unfolding (`Y14`) remains
    deferred.

- **D37. Acrylic vs. Blur, Mica-style backdrop, icon tint, and wallpaper tint
  (2026-12-07, amended 2026-12-09, maintainer)** (`F-79`, `F-80`, `F-91`, `C38`,
  `C39`, `C50`):
  - *Acrylic vs. Blur (`C38`):* On Windows 11 Composition, `Backdrop::Acrylic`
    layers Windows 11-style subtle frosted noise grain and a light/dark
    luminosity veil over the live host backdrop blur, while `Backdrop::Blur`
    remains clean, smooth, grain-free blur (keeping their existing distinction
    on the Accent fallback path).
  - *Mica-style backdrop (`C38`):* `Backdrop::Wallpaper` serializes as
    `"wallpaper"` and displays as **Mica** in Settings, preserving the legacy
    `#[serde(alias = "mica")]` on `Backdrop::Blur` so older v2 configs keep
    their look. Renders a 1/4-resolution wallpaper-sampled Gaussian blur plus
    luminosity stabilization modulated by the space's Tint color and opacity
    slider on both Windows 11 and Windows 10 (never showing other windows),
    degrading cleanly to solid theme tint when Windows' *Transparency effects*
    is off or the desktop background is a solid color.
  - *Shared wallpaper sampler (`C38`):* Monitor wallpapers are decoded and
    blurred once at 1/4 resolution (~2 MB VRAM per 4K monitor) in a shared cache
    (`win32/wallpaper.rs` + `render/wallpaper.rs`), reloaded on
    `WM_SETTINGCHANGE`/`SPI_SETDESKWALLPAPER` and `WM_DISPLAYCHANGE`, with zero
    disk I/O during space move/resize. Reusable by `C39` (Icon tint) and `Y7`
    (Tint from wallpaper).
  - *Icon tint (`C39`):* A `Theme` look setting (`Off`, solid color, or from the
    wallpaper with strength) that tints item icons only (leaving thumbnails,
    space title icons, and the desktop layer untinted). Tinted bitmaps are cached
    in `IconCache` within its LRU bound so every render target gets the same
    appearance.
  - *Wallpaper tint (`F-91`, `C50`):* Adds a `"From the wallpaper"` tint source
    that computes a softened average color of the wallpaper under each space,
    sharing `C38`'s `IDesktopWallpaper` sampler.

- **D38. Multi-monitor and display-topology resilience (2026-12-07,
  maintainer)** (`F-19`, `C26`):
  - *Monitor identity:* Identifies monitors stably across reconnects and
    sleep/wake using `QueryDisplayConfig` target/EDID IDs with `MONITORINFOEXW`
    device-name and geometry fallback.
  - *Affinity & drift prevention:* Stores `#[serde(default)]` monitor affinity
    and logical 96-DPI work-area-relative home coordinates on `Space` to avoid
    cumulative rounding drift across mixed-DPI `WM_DISPLAYCHANGE`,
    `WM_DPICHANGED`, and sleep/wake cycles.
  - *Disconnect recovery:* Spaces on a disconnected monitor clamp and park onto
    an available monitor in session state without overwriting their saved home
    coordinates, and return to their home monitor when it reconnects.

- **D39. Layout and store snapshots (2026-12-07, maintainer)** (`F-20`, `C27`):
  - *Format:* `.plinth-snapshot.toml` pack sharing `N3`'s `PackHeader` and
    holding the full layout plus a manifest of managed-store entries (no binary
    file copies).
  - *Retention & restore safety:* Retains rolling automatic snapshots (last 10)
    before bulk operations. Restore never deletes or overwrites user files
    (`D3`) and reports any stored items missing from disk. Can optionally
    combine with `D50`'s settings backup as a "Full backup" (settings + layout
    + store manifest).

- **D40. Multi-page desktop layouts and virtual desktops (2026-12-07,
  maintainer)** (`F-12`, `F-94`, `C28`, `C53`):
  - *Pages (`C28`):* Named pages per monitor (`Work`, `Gaming`, `Media`) plus a
    per-space `"Pin to all pages"` flag (`#[serde(default)]`). Stored items stay
    in the single shared store so switching never moves files on disk.
  - *Switching & transitions:* Switches via a data-driven page-switcher bar,
    hotkeys, space/tray menus, and optional empty-desktop swipe or mouse tilt
    (without conflicting with scrolling or marquee drags), using Instant or
    `D12` Fly/Fade transitions.
  - *Virtual desktops (`F-94`, `C53`):* Runs a spike first to confirm
    `IVirtualDesktopManager` works on Plinth's never-activated tool windows;
    if viable, ships per-space `"All virtual desktops vs. one"` independently of
    Pages.

- **D41. Event-driven auto-consolidate rules (2026-12-07, maintainer)** (`F-21`,
  `C29`):
  - *Rule engine:* Ordered first-match-wins rules matching extension,
    `wildcard::matches` filename glob, or creation/age, with actions to route
    to a target space/lens, create a new space, or leave loose / ignore.
  - *Alignment with `D3`/`C21`:* Targeting a Lens moves real files into its
    folder (clearing the desktop); targeting a normal space moves `.lnk` files
    into the store and creates `.lnk` shortcuts for non-`.lnk` files without
    deleting the originals.
  - *Safety:* Watches the Desktop via `ReadDirectoryChangesW` whenever enabled
    (even with takeover off), skips partial downloads (`.tmp`, `.crdownload`,
    `.part`), locked files, and paths recently dragged out or returned by
    space deletion, takes an automatic `F-20` snapshot before `"Run rules now"`,
    records undo, and shows `SpaceScene::notice`.

- **D42. Multi-space selection and group movement (2026-12-07, maintainer)**
  (`F-74`, `C33`):
  - *Selection & visuals:* Ctrl+click on title bars everywhere, plus a marquee
    enclosing whole spaces on the taken-over desktop only (Ctrl+click only on
    Explorer's desktop). Selected spaces show a steady accent outline.
  - *Group movement & actions:* `Command::MoveSpaces { ids, delta }` refuses
    locked spaces, clamps the group's union rect to the work area, integrates
    with `F-35` snapping and `F-66` measuring guides, and records one undo
    entry. Space-menu Lock, Fold, and Delete act on the whole selection.

- **D43. Clickable lens breadcrumbs (2026-12-07, maintainer)** (`F-75`, `C34`):
  - *Hit-testing & cues:* Computes per-segment hit rects from the painter's
    DirectWrite cluster metrics (`D18`), showing an underline and hand cursor on
    hover; clicking a leading `…` jumps to the lens root folder.
  - *Drops:* Breadcrumb segments also act as drop targets to move or copy
    dropped items into that ancestor folder.

- **D44. Single-click to open (2026-12-07, maintainer)** (`F-81`, `C40`):
  - *Setting:* `WindowSettings` choice: `Automatic` (follows Explorer's
    `"Single-click to open an item"` via `SHGetSetSettings`), `SingleClick`, or
    `DoubleClick`.
  - *Behavior:* In single-click mode, hovering selects after the system hover
    delay and underlines hovered item labels while keeping drag-past-threshold,
    Ctrl/Shift clicks, marquee, and rename working; the desktop layer follows
    the same setting.

- **D45. Tabs in spaces (2026-12-07, maintainer)** (`F-49`, `TASKS.md`
  section J):
  - *Two-phase rollout:* Phase 1 (`J1`–`J6`) ships per-space pagination with a
    `TabSettings.paginate: Paginate` rule (`Fit`, `ByGroup`), keeping
    `ViewLayout` rule-free and storing tab chrome settings on `Space`. Phase 2
    (`J8`) adds merged tabbed container groups where multiple spaces or lenses
    share one window frame and tab strip with drag-tab-to-merge and detach.
  - *Phase 2 design (2026-12-09, maintainer):* the members' titles are the
    tabs, after Fences' tabbed fences, studied from public descriptions only
    and built clean-room (none of its code, art, or text). Each member keeps
    its own window, items, folder watch, view, and look, and records its
    membership on itself (`TabMembership`: group, order, active), so undo,
    save, and delete need nothing new. Members share one frame: moving,
    resizing, fold, and lock apply to the whole group. Only the active
    member's window shows, and switching is instant. The title bar holds
    one tab per member in equal shares, each the member's icon and title,
    the active one a lighter pill in its member's tint. Tabs shorten with an
    ellipsis to a minimum width, then the bar scrolls; the wheel over it
    switches tabs. Merge by dropping a space's title on another's title bar
    or with the menu's "Add to group"; a tab dragged along the bar reorders
    and off it detaches, fitting the detached space to its contents up to
    `FIT_AREA_LIMIT_PERCENT` (30% of the monitor's usable area per D23). Each is
    one undo step; switching tabs is not.
    Phase 1's page strip stays, inside each member.
  - *Filter tabs (`F-102`, 2026-12-09, maintainer):* a filter tab is a lens
    on the same folder with Show only patterns, made from a lens's "New
    filter tab" presets or Custom… (which opens its Folder page). Any lens
    with Show only patterns and no icon of its own shows a magnifier instead
    of its folder's icon, a deliberate change for existing lenses.
  - *Moving a group (2026-12-09, maintainer):* since a drag on a tab
    reorders or detaches it, tabs share the bar equally only up to a
    maximum width, and a grip at the bar's end is always left free; a drag
    there, or on the bar beside few tabs, moves the group. Tab drags start
    on the shown tab (a press on another tab still shows it at once).
  - *Custom filter tab (2026-12-09, maintainer):* the settings window gains
    `Ui::focus_settings_field`, so "Custom…" makes an unfiltered tab titled
    "Filter" and opens its Folder page with "Show only" focused, its text
    selected.

- **D46. Packs, colour schemes, and scripting verbs (2026-12-07, maintainer)**
  (`F-59`, `N3`, `N4`, `N5`, `R16`):
  - *Shared pack loader (`N3`):* `plinth-config/src/pack.rs` holds
    `PackHeader { format, name, author }`, `read_capped`, `list`, and `PackKind`
    (with `ConfigStore::pack_dir(kind)` replacing `themes_dir`).
  - *Colour schemes (`N4`):* Dedicated `ColorScheme` type in `plinth-core`
    (`Theme::colors` and `Theme::with_colors`) saved in `.plinth-colors.toml`
    packs.
  - *Scripting verbs (`N5`, `R16`):* `WM_COPYDATA` with `SendMessageTimeoutW`
    (4 KiB UTF-8 payload, same-session + UIPI trust check) and a `Verb` /
    `VERBS` table (`--verb`), keeping `--show`, `--new-space`, and legacy
    `SHOW_SPACES`/`NEW_SPACE` messages working.
  - *Amended (`N5d`, 2026-12-12, maintainer):* `apply-theme <file>` themes
    All spaces and applies at once, as `import-settings` does (D50): a
    space with its own look keeps it, an open Settings window shows the
    theme for Apply or Cancel instead, and a file that does not load exits
    1 before anything changes. `--settings` and the legacy `OPEN_SETTINGS`
    message became the `settings` verb too.

- **D47. Item presets and table-driven settings (2026-12-07, maintainer)**
  (`F-48`, `C6`, `R14`):
  - *Presets (`C6`):* Keeps `Preset` inside `Theme` (so `SpaceLook` inherits it
    per space). `Compact` and `Spacious` supply built-in icon/spacing/padding
    values and grey those fields like `MatchExplorer`, seeding `Custom` from the
    current preset's values when switching to `Custom`.
  - *Table-driven settings (`R14`):* Migrates settings fields to a declarative
    row table carrying label keys (for `R18`), scope/greyed predicates, and
    `Effect`, prioritized ahead of adding new M5/M6 settings.
  - *The row (`R14a`, 2026-12-09, maintainer):* `Setting<T>`, generic over
    what it edits, so its table is its scope. Labels stay English text in the
    row until `R18` settles keys. A setter that seeds from the screen gets an
    `Env` context. Fields fed by the session (themes, fonts, hotkeys, lens
    filters, OneDrive-only sort keys) stay hand-written.
  - *Amended (`R14e`, `R14f`, 2026-12-11, maintainer):* `Env` also carries
    Windows' "Animation effects" switch and reaches a row's greyed rule, so
    the whole rule lives in the row. A table's target is what its rows edit:
    the Startup card's rows edit `Animations`, which the debug window edits
    too.
  - *Amended (`R14g`, 2026-12-11, maintainer):* a group of controls several
    pages share, each page with its own field ids and effect, is one
    `const fn` per control that builds its row from the id and the effect.
    Each page's table names the rows it shows, so the control is written
    once and the ids never change. Rows are over what they edit
    (`SpaceView`, `FoldSettings`), and a field that reads which space is
    selected (a OneDrive lens's sort keys, a lens's Keep sorted) stays
    hand-written.
  - *Amended (`R14z`, 2026-12-11, maintainer):* the animation cards stay
    built per kind from `ANIMATION_CARDS`, not rows: a row's closures cannot
    hold a card's kind, and the Effect list's labels are built strings. One
    test (`every_editable_field_is_a_row_or_hand_written`) replaces the
    per-scope handler tests.
  - *Edits during a preview (2026-12-13, maintainer).* A committed menu action wins
    for the option it edits, even when Settings has a pending edit to that
    same option. Update the displayed value and Cancel baseline for that
    option alone. Other previews stay pending. Undo acts on the committed
    change, and Cancel discards the remaining previews (D11).

- **D48. Workplace policies, layout templates, and shared-device cleanup
  (2026-12-07, maintainer)** (`F-83`, `F-84`, `F-85`, `C42`–`C44`):
  - *Policies (`F-83`, `C42`):* `HKLM\SOFTWARE\Policies\Plinth` (winning over
    `HKCU`), overlaid as a pure `Policy` in `plinth-config` without writing
    to user config, plus ADMX/ADML templates verified by a completeness test,
    `"Set by your organization"` UI states, and `Command` enforcement.
  - *Layout templates (`F-84`, `C43`):* `.plinth-layout.toml` pack via `N3`'s
    loader sharing `C27`'s layout schema without the store manifest, supporting
    known-folder tokens (`{Documents}`, `{Downloads}`, `{OneDrive}`,
    `%USERPROFILE%`), `Locked`/`Flexible`/`Unlocked` modes, UNC read-only cached
    fallback, and `apply-layout` / `export-layout` verbs.
  - *Shared-device cleanup (`F-85`, `C44`):* Triggers at logon, by item age, or
    via `clean-desktop`, routing items to a space, an archive folder, or the
    Recycle Bin only when policy (`C42`) permits (never permanent delete), with a
    pre-run snapshot (`C27`), dry-run preview, single undo entry, and per-file
    log.

- **D49. OneDrive Shared status icon deferred (2026-12-07, maintainer)**
  (`F-73`, `C32`):
  - Deferred after the 2026-12-04 Windows 11 / OneDrive spike confirmed no
    documented Win32 Shell or Cloud Files API exposes OneDrive sharing status
    to unpackaged callers. Revisit when Windows or OneDrive exposes it.

- **D50. Settings import/export and reset (2026-12-07, maintainer)** (`F-99`,
  `C57`):
  - *Scope & separation from `D39`:* Lightweight settings backup covering global
    `Theme`, `GridSpec` (`desktop.layout`), `Typography`, `Animations`, hotkeys,
    new-space/new-lens defaults, `recent_colors`, and behavior preferences —
    without touching spaces, lenses, or the managed store (`F-20` / `D39` handles
    full layout + store-manifest snapshots and optional combined "Full
    backup").
  - *Machine-state exclusions & safety:* Excludes ephemeral machine/update
    state (`last_update_check`, `skipped_version`). Importing a backup that
    would toggle `start_with_windows` or `take_over_desktop` confirms with the
    user before applying those system side-effects.
  - *Format & validation:* Versioned `.plinth-settings.toml` pack sharing
    `N3`'s `PackHeader` (`format`, `name`, `author`), read through
    `read_capped` (256 KiB cap), `Config::migrate`, clamping, and lenient enum
    fallback (`known_or_default`). Wrong-type values fail the load, unknown
    keys are ignored, and a newer `format` loads with a warning.
  - *UI, preview, & rollback:* Lives under `Settings > Plinth > Backup &
    Reset` (or a Backup & Reset card on General) with **"Export settings…"**,
    **"Import settings…"**, and **"Reset to defaults"** buttons using the
    native Save/Open file dialogs (`C10b`). Import stages into `SettingsSession`
    so visual changes preview live, **Cancel** undoes cleanly, and **Apply**
    writes an automatic timestamped `.bak` of `plinth.toml` before
    committing and syncing hotkeys, Run key, and takeover.
  - *Scripting:* Adds `export-settings <path>` and `import-settings <path>` CLI
    verbs once `N5` lands.
  - *Amended (`C57a`, `C57b`, 2026-12-11, maintainer):* the buttons are a
    "Backup and reset" card on General, not a page of their own. Apply asks
    about `start_with_windows` and `take_over_desktop` only when an import or
    reset changed them, so a box ticked by hand applies as before, and No
    keeps them and applies the rest. An import or reset replaces the recent
    colors, and Cancel then puts them back. Reset to defaults resets all a
    backup covers, the icon-download answer and update preferences too. A
    backup's grid is clamped like the configuration's, with
    `GridSpec::clamped` now bounding the cell size, title height, and
    columns, which no setting shows. Export writes what the window shows,
    hotkeys as typed, and a failed `.bak` copy stops Apply.
  - *Amended (`C57c`, 2026-12-11, maintainer):* `import-settings` applies at
    once with the same `.bak`, keeping `start_with_windows` and
    `take_over_desktop` as they are, so a script is never asked; with
    Settings open it is staged in the window instead. The launching process
    loads the file first, so a file that does not load exits 1 and changes
    nothing. `export-settings` replaces an existing file and adds the
    `.plinth-settings.toml` extension. With no instance running, either
    verb starts Plinth and does it.
  - *Save and recovery (2026-12-13, maintainer).* Ordinary saves during preview write
    committed settings and current committed desktop changes. The backup
    made at Apply must still contain the settings from before the import or
    reset. Only a successful Apply advances the baseline. On failure, keep
    the window open for retry or Cancel. A windowless import reports the
    failure and discards its draft. D47 covers concurrent menu edits.

- **D51. File and folder thumbnails (2026-12-09, maintainer)** (`F-100`,
  `C58`):
  - *Scope & surfaces:* Inline Explorer-style thumbnails only (a larger
    hover/Spacebar preview pop-up is left as a separate future feature).
    Applies across every surface — lenses, normal spaces, and the taken-over
    desktop layer — matching Explorer.
  - *Source & folders:* Uses Windows Shell's `IShellItemImageFactory::GetImage`
    (`SIIGBF_THUMBNAILONLY | SIIGBF_RESIZETOFIT`, falling back to
    `SIIGBF_ICONONLY`) for files and folders alike (images, videos, PDFs,
    Office docs, folder-cover previews, and any installed shell thumbnail
    handler), sharing Windows' system thumbnail cache with zero new crate
    dependencies.
  - *Views & size threshold:* Shown in grid icon views (`ExtraLargeIcons`,
    `LargeIcons`, `MediumIcons`, and `Icons` when the effective icon size is
    at least `32` logical px at 96 DPI) and `Tiles`. `SmallIcons`, `List`,
    `Details`, `Content` (16 px), and zoomed `Icons` below `32` logical px
    stay plain icons.
  - *Per-space setting & Explorer parity:* Adds `SpaceView.thumbnails:
    Thumbnails` (`Automatic` default, `Show`, `Hide`,
    `#[serde(skip_serializing_if = "Thumbnails::is_default",
    deserialize_with = "known_or_default")]`), mirroring `Extensions` (`D18`).
    `Automatic` follows Windows Explorer's `"Always show icons, never
    thumbnails"` setting (`SSF_ICONSONLY` via `SHGetSetSettings` into
    `ShellDisplay::icons_only`) on every surface, including the taken-over
    desktop layer. Exposed as a `"File thumbnails"` check item in the space
    `View ▸` menu (undoable `"Change view"`) and a `"Thumbnails"` dropdown
    (`Automatic` / `Show` / `Hide`) on `This space > View` in Settings.
  - *Rendering, alpha, & `D37` compatibility:* `Icon` carries an
    `is_thumbnail: bool` flag so `C39` (Icon tint, `D37`) leaves thumbnails
    untinted. Non-square thumbnails preserve their natural aspect ratio inside
    the icon box — centered horizontally and bottom-aligned in
    `ItemLayout::Grid` (resting cleanly above the label baseline like
    Explorer) and centered in `ItemLayout::Tiles` — with a subtle 1 px
    translucent frame on opaque thumbnails and shortcut/shell overlays
    anchored to the fitted thumbnail bounds. `decode_bitmap` handles opaque
    32-bit DIBs with all-zero alpha bytes (common from JPEG/video handlers)
    while preserving true alpha for transparent PNGs/SVGs/folder covers.
  - *Async pipeline, OneDrive safety, & memory budget:* Two-phase loading off
    the UI thread: `plinth-icons` serves fast icons and already-cached
    thumbnails (`SIIGBF_INCACHEONLY`) immediately, while uncached thumbnail
    extraction runs on a dedicated `plinth-thumbs` STA worker sharing
    `IconQueue` (dropping scrolled-out paths and stopping without blocking
    exit so slow video/PDF codecs or dead UNC shares never stall icons or
    shutdown). `CloudStatus::OnlineOnly` placeholders always pass
    `SIIGBF_INCACHEONLY` and never hydrate cloud files. `IconCache` keys
    icon-only and thumbnail entries separately and adds a byte budget (default
    64 MiB soft cap, floored by active on-screen demand) so 256 px thumbnails
    stay memory-bounded; `icon_now` (drag images) reuses an already-cached
    thumbnail or falls back to the icon without blocking.

- **D52. Per-space zoom and Explorer-style view crossing (2026-12-09,
  maintainer)** (`F-101`, `C59`; amends `D9` and `D18`):
  - *Target priority:* Keyboard zoom (`Ctrl+Plus`, `Ctrl+Minus`, `Ctrl+0`) acts
    on the current (last-clicked) surface (`selection.surface`). Mouse
    `Ctrl+Scroll` gives precedence to the last-clicked space
    (`selection.surface` when it is a space); when no space is focused, it zooms
    the surface under the cursor (the hovered space, or the desktop layer when
    over empty desktop). Folded spaces ignore zoom.
  - *Global zoom:* Remains on empty-desktop / desktop-layer `Ctrl+Scroll`
    (driving Explorer's desktop icon size under `MatchExplorer` or global
    `Theme.icon_size` under `Custom`, which all spaces without a per-space
    override inherit) and `Settings > All spaces > Icons & labels`. No extra
    global scroll modifier over spaces.
  - *Model (`SpaceView`, never `SpaceLook`):* Per-space icon size lives on
    `SpaceView` as `icon_size: Option<u16>` in logical 96-DPI pixels
    (`16..=256`, `#[serde(default, skip_serializing_if = "Option::is_none")]`),
    with `None` meaning "inherit All spaces / Explorer". Zooming a space never
    sets `Space.custom = true`, so it keeps following All spaces' colors,
    backdrop, borders, and shadows. Also fixes right-click `Appearance > Icon
    size` so it sets the space's view icon size instead of mutating
    `SpaceLook.theme.icon_size` while leaving `Preset::MatchExplorer` active.
  - *Range & Explorer-style view crossing:* Matches Explorer's full `16–256 px`
    range at 96 DPI (`33 %`–`533 %`, with `48 px = 100 %`), supporting large
    `D51` thumbnails. A `WindowSettings.zoom_switches_views: bool` toggle
    (default `true`, under `Settings > Plinth > Desktop`) controls view
    crossing:
    - *On (default, Explorer-window style):* Zooming in any icon view
      (`Icons`, `ExtraLargeIcons`, `LargeIcons`, `MediumIcons`) scales smoothly
      across `16–256 px` (transitioning fixed icon views into `Icons` from
      their pixel size). Scrolling out past `16 px` crosses into `SmallIcons
      → List → Details → Tiles → Content`; scrolling back in past `SmallIcons`
      re-enters smooth icon zoom at `16 px`.
    - *Off:* Icon views zoom smoothly across `16–256 px` and stop at the ends
      without switching layout; non-icon views (`SmallIcons`..`Content`) step
      only among themselves.
    - *Reset (`Ctrl+0` or zoom-bar Reset):* Clears `view.icon_size` to `None`
      and returns the space to `ViewMode::Icons` (inheriting All spaces /
      Explorer again).
  - *Window sizing & bursts:* Keeps `keep_size_on_zoom` (`Command::KeepSize`),
    so zooming pins a self-sizing space's outer rectangle and reflows
    columns/scrolls (`Fit to contents` still re-fits it). Rapid wheel/key
    bursts reflow only the target space, debounce config writes via
    `schedule_save`, and do not push one undo entry per wheel notch.
  - *Floating zoom pop-up (`F-57`):* Tracks its target `Surface` so clicking
    `-`, `+`, or `Reset` acts on that space or the desktop. For a space, anchors
    centered just above the space (falling back below/inside and clamped to
    the monitor's work area) and displays the elided space title plus zoom
    percentage (or view name such as `"Details"` when crossed into a non-icon
    view). When no space is focused and zooming the desktop, keeps the
    existing compact bar centered at the top of the monitor.

- **D53. The item menu and Properties act on the selection (2026-12-11,
  maintainer)** (`F-14`):
  - *Menu:* Right-clicking an item that belongs to the set Delete acts on
    (the selection, or the independent check-box ticks) shows Explorer's
    menu for that whole set, as Explorer does for its selection: Open, Cut,
    Copy, Delete, Send to, Properties, and the rest act on every item.
    Right-clicking any other item selects it alone first, as before. The
    Menu key and Shift+F10 open the same menu on the focused item.
    Plinth's own Rename still renames the item right-clicked.
  - *Order and fallback:* The item right-clicked comes first, so the shell
    takes the menu's verbs from its type. When the shell cannot make one
    menu for the whole set (items in different folders, for example), the
    menu is that item's alone.
  - *Properties:* For several items it is Explorer's merged dialog, whose
    shared values (Read-only and Hidden among them) change every item at
    once. Alt+Enter opens it for the set the menu on the focused item
    covers.

- **D54. Auto desktop cleanup (2026-12-13, maintainer)** (`F-103`, M7).
  - *When to offer it.* Users can start cleanup at any time, even with ten
    or fewer desktop items. On the first run after installation, offer it
    once if the desktop has **more than ten items**. Ask “Review suggestions
    for organizing your desktop?” with **No** selected by default. Declining
    or closing the prompt ends the offer. Later launches and updates do
    not prompt again.
  - *Review.* Accepting opens a read-only preview. Group related files by
    suggested destination. Show the files and the actual destination path
    so the user can choose what to move. Resolve Windows known folders
    where they live, including redirected folders. For example, suggest
    Pictures for PNG, JPEG and other images, and a `Plinth Bin` subfolder
    of Documents for documents. Leave unmatched items in place.
  - *Lenses.* For each destination, suggest a lens name such as “Pictures”
    or “Documents” and offer a **Create lens based on folder** checkbox.
    Explain that a lens shows the whole destination folder (D3). Users
    can file documents without creating a lens.
  - *Confirm and undo.* Require an explicit confirmation of the selected
    moves and lenses. Cancel leaves files, folders and lenses untouched.
    Take the pre-operation layout snapshot (D39) before making changes.
    Never delete, recycle or overwrite files. Recheck each move, skip
    conflicts and report any skipped or failed items. Record completed
    moves and new lenses together for one session Undo (D11). The snapshot
    alone cannot reverse file moves.
  - *Scope.* Each request covers the reviewed items once. It never enables
    incoming-file rules (D41) or shared-device cleanup (D48).

- **D55. Standardized theming engine and Windows OS-era presets (2026-12-16, maintainer)** (`F-24`, `F-58`, M3).
  - *Composable primitives.* Every visual aspect of a space is expressed as
    orthogonal `#[serde(default)]` primitives on `Theme` (`theme/chrome.rs`:
    title bar fill/alignment/effect/divider, outer frame style, corner
    rounding including `CornerRounding::TopOnly`, surface sheen, scroll bar
    style/arrows/track, and control style for item highlights, checkboxes,
    inline edits, tabs, and headers). Direct2D paints them cleanly without
    special-case theme-name checks (`d2d/frame.rs`, `d2d/scrollbar.rs`), and
    `ZoomBar` follows the active space or global theme while Settings, Debug,
    and menus stay native to `ui_mode`.
  - *Per-space look & fonts.* `SpaceLook` carries `title_height` (synced with
    `GridSpec::title_height` on All spaces) and optional per-space
    `Typography` so spaces styled from different OS eras render simultaneously
    with their own title, label, Details, and zoom fonts (`text_for`).
  - *Built-in OS and modern themes (`BUILTIN_THEMES`, `theme/presets.rs`).*
    Compiled-in presets listed in Settings ahead of user theme files cover
    Windows 11, Windows 10 (with and without accent), Windows 8 (with and
    without accent), non-accent 2007 Aero Glass Windows Vista, Windows XP
    (Luna Blue and Frutiger Aero), Windows 95–98, plus modern Win11/Linux-style
    presets (`Obsidian Glass`, `Nord Frost`, `Catppuccin Mocha`, `Adwaita Dark`,
    `Paper Light`, `Matcha Mist`). `ThemeFile` adds optional `animations` and
    `ThemeDefaults` (applied on All spaces and reverted on Cancel), lists
    `ThemeFile::builtins()` before user files in Settings, and resolves built-in
    names alongside paths via `ThemeFile::resolve` for `--verb apply-theme`.

- **D56. First launch and appearance (2026-12-17, maintainer)** (F-104, M3).
  Keep takeover (D8) and leave desktop items in their shell positions.
  The previous automatic Desktop space exposed original files to Delete.
  A missing profile after migration is the only first launch. A saved
  empty layout is intentional. Offer the starter layout explicitly, with
  no file operations or icon downloads. Close and Escape keep the desktop
  and discard both opt-ins. Keep startup and update consent independent.
  Add the organization choice only with D54's review and undo safeguards.
  Give new spaces room for drops and keep idle chrome quiet. Use motion
  to distinguish visibility from folding. Keep the fresh look in
  `Config::fresh_install` so older settings and shared themes stay stable.

## 3. Guiding principles

- **Keep the domain pure.** All new behavior is a `Command` variant in
  `plinth-core`. Platform code never mutates the model directly.
- **Keep rendering and UI data-driven.** The app builds a `SpaceScene` /
  `SpaceStyle` per space, `MenuEntry` lists, and `SettingsForm`s. The platform
  only turns them into windows, controls, and pixels.
- **Make destructive operations recoverable.** File moves and layout changes
  get an undo path and a snapshot/restore mechanism.
- **Degrade gracefully.** If takeover or blur fails, fall back to plain
  top-level space windows with a translucent tint instead of crashing.
- **Verify before release.** Each milestone lands with tests, a clean
  clippy run, and a runnable binary. Track remaining on-screen checks in
  `TASKS.md` section V. Development can continue while those checks await
  a person (section 4).
- **Readable, maintainable, extensible first.** Every feature arrives through
  an existing extension point (`Command`, `Event`, `SpaceScene` /
  `SettingsForm` field, `#[serde(default)]` setting, `Surface`) or a newly
  designed one, never as a special case. When a milestone grows a file past
  about 800 lines of non-test code, the split is part of that milestone, not
  a later cleanup (`TASKS.md` section K). ENGINEERING.md "Design priorities" has
  the details.

## 4. Where we are

**Released:** v0.2.0 (2026-10-13, the first public release), v0.2.1 (in-app
update checking, F-45), v0.2.2 (adding shortcuts to spaces, F-50/F-53), v0.2.3
(the space menu's Add files, F-55, and the right-button drag, F-36),
v0.2.4 (animations, F-33, and the debug window, F-61), v0.3.0
(2026-11-13, "Lenses": M4 and everything else built since v0.2.4, and the
first release with an update feed; section 6 lists it), v0.3.1
(2026-12-01, post-v0.3.0 fixes, Burn and CRT animation improvements, Scroll,
and Settings regrouping), v0.3.2 (2026-12-01, Win+D and Aero Peek
protection and centered update dialogs), v0.4.0 (2026-12-09, tab groups,
filter tabs, per-space pagination tabs, space alignment and measuring guides,
thumbnails, per-space zoom, Peek overlay, inline `Ctrl+F` filter, OneDrive
status, smart lenses, Magic lamp, and Black hole), v0.4.1 (2026-12-13,
Quick-hide, Fold open modes and compact bar, Mica backdrop and frosted Acrylic,
Privacy mode and screen-capture hiding, scripting verbs, settings backup and
reset, shortcuts-first spaces, multi-item context menu and merged Properties,
pre-release update channel, Magic lamp Genie curves, and recovery/filter
fixes), and v0.4.2 (2026-12-16, the rename from DeskSpace to Plinth with its
installer upgrade, takeover on by default, the title-bar filter, type to
filter, themed dialogs and tooltips, seasonal icons, settings save fixes, D55
theming engine and built-in OS/modern themes, scroll bar controls and styling,
edge-to-edge list views, detached tab and Details column fit, and Mica/UI
fixes). Takeover was opt-in through v0.4.1 (D8, D9).
v0.3.0 followed the pre-release v0.3.0-alpha.1
(2026-11-05). It was tagged (maintainer) with every fix of its gate landed
and the gate's checks still open: the lens, file, undo, install, and update
rows of `TASKS.md` section V, which section Z now runs against the release.
The keyboard hook's stall (P32) shipped as a known issue in v0.3.0, and was
fixed in v0.3.1.

**Done:** M0 (foundations), M1 (renderer and Windows 11 look), and M4
(lenses, phases 0-5).

**In progress:** M2 (only the stored-file watch remains), M3 (entries that
wait on later milestones or design), and M5's space icons (built, the picker
and the settings header included; their checks are pending).
Undo (D11), drawn shadows (D15), and lenses (M4 phases 1-5) shipped in
v0.3.0. Section 5 lists what each has done.

**Next, in order** (decided 2026-10-31, maintainer: performance first, then
the release path; amended the same day: the icon picker moves after v0.3.0,
and the update feed no longer waits for signing; amended 2026-11-01: human
checks collect in `TASKS.md` section V and no longer block work):

1. **[done] Lens performance** (`TASKS.md` B37, archived): a big lens's list
   is built off the UI thread, and swapping in 50,000 items takes about 0.3 ms.
2. **[done] The signing key and the icon set** (2026-11-02): the minisign key
   is an Actions secret and its public half is compiled in (D6), and the
   Fluent set is published (`icons-fluent-r1`, S5).
3. **The human test compendium** (`TASKS.md` section V, R7): first the rows
   v0.3.0 shipped ahead of (`TASKS.md` section Z, with the dry run on clean
   machines, R12, and the first update through the feed, v0.3.0 to v0.3.1),
   then the rest, starting with the checks a script can make (section O).
   L1's findings (section L) join it.
4. **Code signing** (R10), when SignPath approves it.
5. **Engineering and feature work.** Follow the work below alongside the
   open milestone tracks. The top of [TASKS.md](TASKS.md) gives the current
   starting points. Section 8 keeps unsettled choices separate from the
   decisions in section 2.

Not next: mapping Explorer's desktop view mode. The desktop offers only the
three icon views, and its Small icons keep labels below, so F-40 closes with
no mapping.

### Reliability and extensibility across milestones

The 2026-12-13 review of `36b7ca8` found that the most expensive mistakes
occur when a second action interrupts the first. A save can capture a
preview, a folder refresh can leave yesterday's search results on screen,
and a failed operation can lose the record of steps that succeeded. Use
the following order for the engineering work. Independent fixes and human
checks can proceed alongside it.

1. **Protect the last recoverable state.** A downgrade must preserve the
   original file before any save. A failed space deletion must account for
   every completed file operation, even when the shell stops halfway. Test
   failure after success as carefully as an ordinary Undo (D3, D11).
2. **Make Settings predictable across entry points.** A preview belongs to
   the open session. An unrelated save must keep real file and layout
   changes without committing that preview. Apply, OK and a windowless
   import share one success boundary. A failed write or registration must
   leave the prior settings recoverable. Keep D50's explicit export of
   what the window shows.
3. **Keep derived state current.** A view, its hit tests and keyboard
   actions must agree after a same-length list change. Hiding a space must
   release its input. Recovery after an installer failure must preserve the
   launch context without repeating a command (D6, D33, D35, D45, D46).
4. **Make these cases testable without a desktop, and target the real risk in
   Update and Platform.** Keep commands and table-driven settings as the
   extension points (D47). Exercise decisions as data through the existing
   effects pattern. For operations that can fail, start with small substitutes
   for the writer, hotkey registrar and file operations. Use the results to
   inform R20's design. R19 owns native window lifetime. Both designs remain
   reserved for maintainer review. Raw line-coverage percentages in
   `plinth-update` and `plinth-platform` are not the goal:
   `plinth-update`'s pure signature and size-cap logic is already tested,
   while the real update risk sits in `app/update.rs`'s state machine (`P64`)
   plus local error, cap, and path-matching checks (`P65`). Likewise,
   `plinth-platform`'s maintenance burden is architectural rather than a
   missing-mock gap: avoid mocking Win32 APIs, and instead pay it down through
   `R20` (splitting pure UI data and math below Win32), `R19` (a safe
   space-window handle replacing repeated `unsafe fn` contracts), and `O10`
   (short observable Windows regression checks).

The test of this direction is a per-space option whose preview, Apply,
Cancel, independent menu edit, Undo and reload can be exercised together
without opening a window. Use Windows checks for actual shell behavior,
window lifetime, DPI and animation. Measure large tabbed lenses and the
pickers against the event budget in `ENGINEERING.md` section 3. Capture
the blocked threads on a disconnected share before changing the watch
worker. Keep transport thin in `plinth-update` and avoid Win32 mocks in
`plinth-platform`. The implementation and verification steps are in
`TASKS.md` sections P, B, D and O.

### After first launch (2026-12-17)

With D56 built, finish Settings isolation (P60b–P60c) and ensure automatic
updates respect changed preferences (P64a–P64b, P65). Verify takeover on
both Windows versions while this work proceeds. O12 coordinates the clean
profile checks in section V. Measure tabbed views and pickers (B58a, B49)
and attribute idle wake-ups before tuning the app (O11).

Finish M2's stored-file watch (C60a–C60c). Build assisted organization
(C61a–C61f) once the cleanup decisions, matching and snapshots are ready.
Then return to M5's Quick-hide gesture (C36e), icon tint (C39) and wallpaper
tint (C50). See [the task order](TASKS.md#tasks) for independent work.

## 5. Milestones

Milestones are ordered by dependency. Each item is marked **[done]**,
**[partial]**, or not marked at all (not started). Within "Remaining", items
are listed in the order to build them.

### M0 - Foundations and guardrails  **[done]**

Goal: a codebase that stays healthy as it grows: CI gates, honest events,
work-area bounds, error boundaries, and debounced autosave. The full section
is archived (`archive/ROADMAP-progress-log.md`, "Moved from the main
docs").

### M1 - Direct2D renderer and Windows 11 look  **[done]**

Goal: spaces that look native on Windows 10 and 11: the D2D renderer, the
accent blur with DWM corners, and per-monitor DPI (a mixed-DPI setup is still
to check, `TASKS.md` section V). The full section is archived with M0's.

### M2 - Desktop items and takeover  **[partial]**

Goal: Plinth owns the desktop icon layer, and every item behaves like an
Explorer item, both inside spaces and loose on the desktop.

Done (each feature's status is in section 7; the full list is archived with
M0's): space chrome (F-02, F-03, F-05, F-14), the managed store (D3),
Explorer-like items in spaces (F-06, F-36..F-43), shell-sourced icons, the
desktop takeover (D7, D8), non-file shell drags (F-50), and the right
drag's G5a-G5c (check pending).

Remaining:
1. **Watch stored files (F-105, C60a–C60c).** Changes made outside Plinth
   should reach the normal space without waiting for a restart. Reuse the
   folder worker and item facts path. Keep the store private to Plinth and
   preserve the refusal of lenses that resolve into it (D3).
2. **[done]** **Sleep/wake z-order and takeover resilience.** `WM_POWERBROADCAST`
   (`PBT_APMRESUMEAUTOMATIC` / `PBT_APMRESUMESUSPEND`) on the controller
   re-anchors top-level spaces, shadows, and the takeover layer above
   `desktop_shell::icon_host()` and re-hides Explorer's icons immediately
   after resume from sleep (D8; on-screen check pending in `TASKS.md`
   section V, I9).

Exit criteria:
- With Plinth running, Explorer's icon layer is gone and the desktop items
  are drawn and interactive.
- Dragging moves real files, and the move can be undone.
- Exiting, or a crash, restores the Explorer desktop.
- Show Desktop (Win+D) leaves the spaces visible.

### M3 - Control center: tray, context menus, settings  **[partial]**

Goal: every runtime setting can be edited without touching the TOML file.

Done (status in section 7; the full list is archived with M0's): the tray
(F-16), the space menu (F-14, F-24, F-31), the settings window (F-17) with
per-space looks (F-46), every `WindowSettings` field wired (F-18), dark mode
for Plinth's own chrome (F-30), the zoom pop-up (F-57), the color picker
(F-51), the ways to add items without a drag (F-53..F-55), and the desktop
background verbs (F-52).

Remaining:
1. Tray and menu entries:
   - pause takeover (unblocked now that the takeover exists);
   - new lens (M4);
   - snapshots (M6);
   - an Arrange submenu.
2. An Explorer "Send to" or right-click "Add to a Plinth space" entry
   (F-56). Deferred: it needs a hand-off to the running instance (the
   `--show` verb is the model) and, for the Windows 11 top-level menu, the
   M8 item 4 packaging.
3. More item presets and preset import/export (F-48). The "Item preset"
   dropdown now seeds the system with `Match Explorer's display` and
   `Custom`; named presets (Compact, Spacious) come later (`TASKS.md` C6).
   Sharing a preset is a theme file's job (item 4).
4. Theme files (F-58): save a whole look to a file and load it on Global or
   a space, so themes can be shared without forking (`TASKS.md` C10). A
   theme carries the item preset, since it sets icon size and spacing
   (decided 2026-10-29, maintainer). Done: the format, the dialogs, and the
   Colors page's save, load, and Themes list; the on-screen check is
   `TASKS.md` section V.
5. Settings window polish (F-68, D26): the highlight fades, a space's
   header pairs its icon and name, long names scroll, and pages group their
   fields on cards (`TASKS.md` section G).
6. Draw a space on the desktop (F-69, D27): a right-drag lasso, then "New
   space here" or "New lens here…" at the drawn rectangle, on the taken-over
   desktop and on Explorer's (`TASKS.md` C13-C16). Not scheduled: it is not
   in section 4's "Next" list.
7. Settings import/export and reset (F-99, D50, `TASKS.md` C57): export and
   import `.plinth-settings.toml` packs and reset global settings to
   defaults without touching spaces or stored files.
8. Per-space zoom and space-anchored zoom pop-up (F-101, D52, `TASKS.md` C59):
   focused/hovered per-space Ctrl+scroll across 16–256 px, toggleable
   Explorer-style view crossing, and a space-anchored zoom bar with title.

Exit criteria: every runtime setting can be edited in the UI, and the tray
menu can show and hide spaces and open settings.

### M4 - Lenses (folder views)  **[done]**

Goal: spaces that mirror a folder live: resize and scroll, the folder model,
the watch worker, the lens menus and drops (D3), Explorer's views and kept
sort rules (D17), and browsing, grouping, Details columns, and filters
(D18). `CONTEXT.md` describes how they work now; the phase-by-phase plan is
archived (`archive/ROADMAP-progress-log.md`, "Moved from the main docs").

### M5 - Visibility and flow

Goal: hide, reveal, and peek instantly; then animate it.

Remaining:
1. Fold policy: manual (done), automatic after idle, and fold on
   mouse-out / unfold on hover (F-04). Add a per-space fold button.
2. Hide all and Peek overlay: hide spaces and icons (including the takeover
   layer, which "Hide spaces" leaves visible, D9), and reveal them on a
   desktop click, a hotkey, or a peek (F-11, F-13). Double-clicking empty
   desktop toggles them, as in comparable tools (F-10). For Peek overlay
   (F-13, `TASKS.md` C24), a configurable global hotkey (`HOTKEY_BINDINGS`;
   avoid hardcoding Windows-reserved `Win+Space`) temporarily elevates all
   spaces above open or maximized windows so users can launch apps or drag
   files out without minimizing their workspace, then returns them to the
   desktop layer on release or dismissal.
3. Hover opacity: idle spaces fade to a chosen opacity and become solid on
   hover (F-32).
4. Title bar style: hidden, hover-only, or always shown, with alignment and
   size (F-28). A hidden title bar needs another way to move the space, such
   as Alt+drag or a grip.
5. Animations for hide and show, new spaces and startup, delete, and fold,
   from one shared list of effects, and spaces that animate in at startup
   and out at exit (F-33, D12, D13; `TASKS.md` section T). The
   composition groundwork they need for the blur (T1, T12, T13) is also the
   start of item 6.
6. Blurred spaces with corner radii beyond DWM's 8 px, using a composition
   backdrop clipped to an anti-aliased rounded shape.
   - Today the accent blur ignores window and blur regions, so blurred spaces
     are limited to DWM's radii.
   - First check that a host backdrop renders on windows that are never
     activated.
7. Space icons: an icon left of each space's title, matched from its name
   or chosen in a picker from the rename box or the space's settings, from
   a downloaded Fluent icon set (F-62, D16). Built (S1-S14), awaiting the
   on-screen checks in `TASKS.md` section V.
8. Privacy mode (F-70, D34): a per-space or global toggle that blurs
   icons and masks filenames until the pointer hovers over the space,
   protecting sensitive items during screen shares or in shared workspaces,
   with a companion switch that keeps a space out of screen captures (F-98).
   Complements hover opacity (F-32) and Y5. Built (C25b-C25d), awaiting the
   on-screen check in `TASKS.md` section V.
9. File and folder thumbnails (F-100, D51, `TASKS.md` C58): inline
   Explorer-style thumbnails via `IShellItemImageFactory` across lenses,
   normal spaces, and the taken-over desktop layer, with per-space
   `Automatic` / `Show` / `Hide` control following Explorer's `"Always show
   icons, never thumbnails"` setting.

Exit criteria: hide-all and peek are instant and reversible, and the fold
policy can be set per space.

### M6 - Multi-monitor, snapshots, pages

Goal: layouts that survive hardware changes and can be saved and switched.

Done:
- **[done]** Spaces work on any monitor. Bounds come from each monitor's work
  area, and scaling from its DPI (F-19, partial).

Remaining:
1. Assign spaces to monitors, handle display-topology and sleep/wake changes
   (`WM_DISPLAYCHANGE`, `WM_POWERBROADCAST`), and keep the layout when
   monitors are added, removed, or rearranged so spaces and the takeover
   desktop layer re-clamp and rescale without coordinate drift, blur, or
   scattering across mixed-DPI setups and sleep/wake cycles (F-19,
   `TASKS.md` C26; immediate sleep/wake z-order and takeover re-hide are
   `I9`).
2. Snapshots: export and import the full layout plus a manifest of the managed
   store, and restore from them (F-20, `TASKS.md` C27). Take a snapshot before
   bulk operations; optionally combines with `F-99` (`D50`) for a full
   settings + layout + store-manifest backup.
3. Pages: several named layouts per monitor, with horizontal swipe or toggle
   switching between distinct workspace layouts (for example Work, Gaming,
   Media) via a page switcher (F-12, `TASKS.md` C28). A page is a stored
   layout, so it builds on the snapshot format.
4. Snapping to other spaces, with alignment guides (F-35).
   - Optional measuring guides while a space is moved or resized (F-66),
     like the smart guides in Photoshop. Lines show when an edge or center
     lines up with another space or the work area. Labels give the gap to
     each neighbour in pixels, and mark equal gaps and equal sizes, so a
     layout can be made even by eye. A setting turns them on or off.
   - They come with snapping, and the setting is on the General page
     (D21).
5. A desktop overview map (F-47): a scaled picture of every monitor with
   its wallpaper and miniature spaces.
   - Clicking a miniature selects that space in the F-46 scopes pane.
   - Later, it hosts monitor assignment, the page switcher, and snapshot
     previews.
   - It needs monitor enumeration (today the platform only has
     `work_area_at`) and its own draw-list contract, so the platform stays
     data-driven.
   - It comes after items 1 and 3, so it is built on the final monitor and
     page model.
6. Tabs in spaces (F-49, `TASKS.md` section J; D45). Off by
   default. When on, a space is paginated: its items split across pages, one
   page shown at a time, so a space holds more icons without scrolling; or
   multiple spaces can be merged into one tabbed container group to conserve
   screen real estate while keeping related categories together (D45 offers
   both; a group's tabs are its members' titles). A tab strip
   drawn on a chosen edge (top, bottom, left, right) switches tabs or pages,
   and its size is set per space. A per-space "Tabs" settings section carries
   the basic options now (enable, orientation, size), with room for advanced
   visual and placement settings later.
   - Distinct from F-12: pages are whole-desktop layouts per monitor; tabs
     paginate a single space or group spaces in one frame. They share the
     idea of a switcher but not the model.

Exit criteria: layouts survive monitor changes, pages switch instantly, and a
snapshot restores both the layout and the store's contents.

### M7 - Rules, keyboard, accessibility, performance

Goal: new icons sort themselves, and the whole app works without a mouse.

Remaining:
1. Rules for new desktop items: consolidate incoming desktop files in real
   time via the existing `ReadDirectoryChangesW` Desktop watcher
   (`folder_watch/`, active whenever rules are enabled, even with takeover
   off) into target spaces by file extension, filename pattern, or creation
   date, create new spaces, or leave them loose (F-21, `TASKS.md` C29).
2. Include/exclude filters and an ignore list for shortcuts (F-22).
3. Keyboard navigation between spaces and onto the desktop layer (F-23).
   Within a space it is done: arrows, type-to-select, Home/End/Page, Enter,
   F2, Delete, and the Menu key.
4. Accessibility: keyboard focus, a high-contrast theme, and screen-reader
   labels.
5. Performance pass: idle CPU near zero, and large spaces handled well. Scenes
   already carry only the visible items, and the icon cache is already
   LRU-bounded.
6. Scripting verbs (F-59): a small, stable set of `--verb` commands handed to
   the running instance, the out-of-process extension point that the desktop
   menu (F-52) and "Send to" (F-56) can share (`TASKS.md` R16). In-process
   plugins are a non-goal for now.
7. Inline search/filter bar (F-71, `TASKS.md` C30): an on-demand inline
   search/filter bar inside a space or lens (for example `Ctrl+F`) to filter
   visible items live as you type, complementing the Folder page's
   persistent glob filters (F-22) and Y1 global search.
8. Auto desktop cleanup (F-103, D54). Reuse the file matching from C29b
   and the snapshot from C27c. C61a records the outstanding decisions on
   counting, move eligibility and existing lenses before implementation.
   C61b–C61f cover preview, confirmation, moves, Undo and the welcome entry.
   - Check first launch with 10 and 11 items, then launch again. Check
     manual cleanup below the threshold and after declining the offer.
   - Preview images and documents together. Cancel before creating the
     missing folder. Then confirm with just one lens checked. Verify a
     name collision leaves both files intact and Undo returns the moved
     files and removes only the lens created by this run.

Exit criteria: new icons file themselves according to the rules, and a full
workflow is possible without a mouse.

### M8 - Release engineering

Goal: a signed installer that works on a fresh machine.

Decisions: D6. Work items: R10-R13 in `TASKS.md` section D (maintainer
work); the finished E tasks are archived.

Remaining:
1. **[done]** A cargo-packager installer (D6), built by `release.yml` since
   v0.2.0; the clean-machine check is R12:
   - a per-user NSIS install in `%LocalAppData%\Plinth.App`, separate from
     the user data;
   - an option to start with Windows (F-34);
   - an uninstaller that removes the Run value and the desktop verb, restores
     the desktop if takeover was on, and leaves stored files in place.
2. **[done]** An `.ico` resource for the executable (`assets/plinth.ico`,
   embedded with version info by `winresource`), replacing the icon that was
   drawn in code (`TASKS.md` E1-E2; on-screen check pending).
3. Code signing through SignPath Foundation (D6), and release notes.
4. A Windows 11 top-level context menu entry. Move "Show spaces" out of
   "Show more options" with an `IExplorerCommand` handler.
   - The handler ships in a signed MSIX sparse package with the
     `windows.fileExplorerContextMenus` extension and an associated stub
     executable.
   - Registry-only verbs cannot reach the new menu, so this needs code
     signing.
   - M2 takeover may make it unnecessary by giving Plinth its own desktop
     menu.
5. **[done]** A release checklist and versioning policy (`RELEASING.md`) and
   a reproducible build. `.github/workflows/release.yml` publishes the
   installer, a zip (`plinth.exe`, `plinth-watchdog.exe`, `LICENSE`,
   `NOTICE`, `README.md`), and its SHA-256 on a `v*` tag that matches the
   workspace version.
6. Documentation: a user guide, and troubleshooting for restoring after
   takeover and for conflicts with Explorer.
7. **[done]** Auto-update from GitHub Releases (F-45), following D6. The
   `cargo-packager-updater` SDK and the network IO live in `plinth-update`,
   driven by the app, never in `core` or `config`; CONTEXT sections 5, 8, and
   10 describe the settings, controls, and code. `cargo deny` passes (the
   updater's `time` dependency moved the minimum Rust version to 1.88), and
   the `PLINTH_MINISIGN_KEY` secret and `UPDATE_PUBKEY` are set (v0.3.0
   shipped the first signed feed). It does not wait for code signing (item 3;
   D6, amended 2026-10-31), so until then unsigned updates trigger
   SmartScreen on every version.
8. A winget manifest in `microsoft/winget-pkgs` for the installer, updated
   per stable release by a workflow step, after the first stable release.

Exit criteria: a signed installer installs, runs, updates to a newer release,
and uninstalls cleanly on a fresh Windows 10 machine and a fresh Windows 11
machine.

### M9 - Translation

Goal: Plinth speaks the user's Windows display language, and adding a
language takes a translator, not a programmer (F-60).

Where we start: the UI is data-driven (section 3), so nearly every string a
user sees is built in `plinth-app` (menus, the settings form, message
boxes, the tray tooltip) and handed to the platform as data. A few are
written in the platform: the color picker, the installed-apps picker, the
custom shortcut dialog, the right-drop menu, and the info tip. Explorer's own
menus and dialogs (the item menu, conflict prompts, Properties) are already
in the user's language.

Remaining:
1. **Design.** The format is decided (D20); the rest is `TASKS.md` R18.
2. **Extraction.** Every user-facing string goes through one lookup, with
   English as the source text and no visible change. The platform takes its
   few strings from the app as arguments, so it holds no catalogs. A test
   fails on a key with no English text. Text the user owns (a space's title,
   the configured new-space title) is data and is never translated after it
   is written.
3. **Choosing the language.** Follow the Windows display language
   (`GetUserPreferredUILanguages`), falling back from region to language to
   English. A "Language" choice on the General page (Windows default, then
   each bundled language) applies on Apply; menus are built on demand
   already, and the open settings window is rebuilt.
4. **Layout that fits every language.** Settings labels have a fixed width
   today (`Builder::field`), and German or Finnish run about 30 % longer than
   English. Measure or wrap the text instead. A pseudo-locale (accented,
   padded English, as Windows' `qps-ploc`) shows untranslated strings and
   truncation in one on-screen pass.
5. **Plurals and placeholders.** Messages with counts (the tray tooltip's
   spaces and items) follow each language's plural rules, and placeholders
   are named so a translator can reorder them.
6. **The first languages,** from contributors, with a translator guide in
   `CONTRIBUTING.md`. The installer's pages follow (NSIS language files,
   through cargo-packager).
7. **Later.**
   - Right-to-left languages (Arabic, Hebrew) need mirrored layout
     (`WS_EX_LAYOUTRTL`, DirectWrite's reading direction) in spaces, the
     settings window, and the pop-ups; a project of its own.
   - Locale-aware natural sort of item names (`CompareStringEx`).
   - Full East Asian use also needs IME composition in inline rename
     (`CONTEXT.md` section 10).

Not planned for now: translating the docs, and a hosted translation platform
(Weblate, for example) before there are several translators.

Exit criteria: with Windows set to a bundled language, every Plinth string
is in that language and none is cut off at 100 % and 150 %; the pseudo-locale
shows no English; and adding a language needs no code change beyond its
catalog.

### M10 - Workplace

Goal: an organization deploys one desktop layout to many machines, locks
what its users may change, and keeps shared machines tidy, offline and with
no accounts. Comparable tools sell this as a business edition (reviewed
2026-12-06 against their release of 2026-11-18): templated deployment in
locked, flexible, and unlocked modes, layouts read from a network share,
admin controls, built-in scripting that cleans shared desktops, and silent,
managed installs.

Builds on the verbs (F-59, `TASKS.md` N5), snapshots (F-20, C27), and rules
(F-21, C29). Nothing here adds a network service: every input is a file or a
registry policy.

Remaining:
1. Policies (F-83, `TASKS.md` C42): registry policies, with ADMX templates,
   that set and lock settings.
2. Layout templates (F-84, C43): one layout for every user, from a file or a
   share, in Locked, Flexible, or Unlocked mode.
3. Shared-device cleanup (F-85, C44): rules that file a desktop's clutter at
   logon or on a verb, with a snapshot first, a report, and an undo.
4. Managed install (F-86, C45): a machine-wide silent installer and a
   deployment guide for administrators. It goes with M8 item 8 (winget).

Exit criteria: an administrator installs Plinth silently for every user
of a machine; a template on a share gives each of them the same spaces, and
a policy locks them; and a cleanup at logon files a shared desktop's clutter
with a report and an undo.

## 6. Release mapping

- **v0.2 "Take the desktop"** (v0.2.0-v0.2.4, section 4): M0, M1, and most
  of M2 and M3, with takeover opt-in (D8, D9). Section 5 tracks remaining
  work. Undo (D11) landed after v0.2.4.
- **v0.3 "Lenses"** (v0.3.0-v0.3.2, section 4): M4, phases 0-5 (D18, amended
  2026-10-31). It also ships everything else built since v0.2.4: undo (D11),
  drawn shadows (D15), theme files (F-58), space icons (D16), the settings
  window's polish (D26), and the first update feed (D6).
- **v0.4** (`v0.4.0`–`v0.4.2`, section 4): tab groups and per-space tabs,
  space alignment and live measuring guides, thumbnails, per-space zoom, Peek
  overlay, inline search/filter, OneDrive sync status, smart lenses, Magic lamp,
  Black hole, and `Win+D`/DPI polish (`v0.4.0`), plus Quick-hide, Fold open
  modes and compact bar, Mica backdrop and frosted Acrylic, Privacy mode and
  screen-capture hiding, scripting verbs, settings backup and reset,
  shortcuts-first spaces, multi-item menus/Properties, pre-release updates,
  and reliability fixes (`v0.4.1`), plus the rename to Plinth, takeover by
  default, the title-bar filter, themed dialogs, the D55 theming engine and
  built-in themes, and scroll bar controls and styling (`v0.4.2`); remaining
  M5/M6 items stay tracked below.
- **v0.5 "Rooms"**: M6, M7.
- **v1.0**: M8.
- **Translation (M9)** is not yet assigned to a release. Extraction (item 2)
  changes nothing visible and can land in any release; the maintainer picks
  the release that ships the first language.
- **Workplace (M10)** is not yet assigned to a release. It needs N5's verbs,
  C27's snapshot format, and C29's rules first.

## 7. Feature index

This is the single list of features, which also serves as the feature parity
checklist. "Check pending" means the feature is implemented and unit-tested
or smoke-tested, but has not yet been confirmed on screen. Every row that
was Done, Built, or Partial on 2026-11-13 shipped in v0.3.0 as its status
describes it, pending checks included. Global settings
belong in `Theme` / `WindowSettings` (a look setting in `Theme` is per space too,
through `SpaceLook`), and other per-space state in `Space`, as
`#[serde(default)]` fields changed through `Command`s.

| Id | Feature | Milestone | Status |
|----|---------|-----------|--------|
| F-01 | Spaces / icon groups | M2 | Done. Desktop takeover defaults on (D8). On-screen checks pending. |
| F-02 | Create / rename / delete space | M2 | Done; undo of a delete awaits its on-screen check (U5) |
| F-03 | Resize space | M2, M4 | Done (edges/corners, scroll, fit to contents); whole-column and whole-row fit checked 2026-10-12, gated by the General page's "Snap resized spaces" (`GridSpec.fit_to_grid`), and since D22 it fits the current view's cells (Details and Content rows only); Fit to contents is also on an item's menu and capped to the work area (D23) |
| F-04 | Fold spaces (formerly roll-up) | M2 (manual), M5 (policy) | Built (D36); checks pending (`TASKS.md` V: C37) |
| F-05 | Lock space | M2 | Done |
| F-06 | Drag icons in / out / between spaces | M2 | Done for spaces and for loose items on the takeover layer. A drop on the takeover desktop opens a new space (D7, amended 2026-10-17). Checks pending for the layer. |
| F-07 | Lenses (folder portals) | M4 | Done: lenses work end to end and phase 4 added the views, sort rules, status bar, and lens settings (M4 phases 1-4, W1-W23, 2026-10-24); on-screen checks in `TASKS.md` section V |
| F-08 | Lens sort rules | M4 | Done: one `SortRule`, Explorer's Sort by (W14), and Keep sorted (W15); check pending (`TASKS.md` V: W15) |
| F-09 | Lens show-as / icon size | M4 | Done: show-as (W11) and all eight Explorer views (W12, W16-W22), with Ctrl+wheel stepping through them (W39); checks pending (`TASKS.md` section V) |
| F-10 | Hide all on desktop double-click | M5 | Partial: Quick-hide from the tray and a hotkey built (D35; check pending, `TASKS.md` V: C36c); empty-desktop double-click trigger open (`TASKS.md` C36e) |
| F-11 | Auto-hide | M5 | Open; decided in D35 (`TASKS.md` C36d) |
| F-12 | Pages / multi-page desktop layouts (swipe or toggle between workspaces) | M6 | Open; decided in D40 (`TASKS.md` C28; after C26, C27) |
| F-13 | Quick peek overlay (elevate spaces above open windows on a hotkey) / transparency toggle | M5 | Built (D32); opt-in `Win+Space` (`C56`) decided; check pending (`TASKS.md` section V: C24) |
| F-14 | Right-click context menu | M2 (basic), M3 (full) | Space menu, Explorer item menu (for the whole selection, with merged Properties, per D53), and the takeover desktop menu done (desktop menu and selection menu checks pending); lens and arrange entries open |
| F-15 | Snap to grid / auto-arrange | Core | Done |
| F-16 | System tray | M3 | Done; a pause-takeover entry is open, snapshot entries wait for M6 |
| F-17 | Settings window | M3, M4 | Done: a scopes/pages/page layout and the Lens, View, and Lenses pages (W10, W20, W23); checks pending (`TASKS.md` section V) |
| F-18 | Hotkeys | M3 | Done; check pending (Hotkeys page binds show/hide, new space, and settings) |
| F-19 | Multi-monitor & display-topology resilience | M1, M6 | Partial: per-monitor work areas and DPI (`WM_DPICHANGED`); sleep/wake z-order and takeover re-hide built (check pending, `TASKS.md` V: I9); monitor assignment and `WM_DISPLAYCHANGE` topology resilience decided in D38 (`TASKS.md` C26) |
| F-20 | Backup / restore / snapshots | M6 | Open; decided in D39 (`TASKS.md` C27) |
| F-21 | Event-driven auto-consolidate rules for incoming desktop icons | M7 | Open; decided in D41 (`TASKS.md` C29) |
| F-22 | Exclude rules / filters | M7 | Partial: lens filters are done, check pending (`TASKS.md` V: W35); rules for normal spaces are open; decided in D18 |
| F-23 | Keyboard navigation | M7 | Partial: within one space (`TASKS.md` G1, G3; check pending); between spaces open |
| F-24 | Appearance: color, translucency, blur, OS-era chrome | M1, M3 | Done, globally and per space (a customized space has its own copy of every look setting, including chrome primitives, title height, classic/tracked scroll bars, and optional space fonts, D55); border thickness and color and drawn shadows (D15) built 2026-10-19, checks pending (`TASKS.md` section V, "Border settings", "Drawn shadows", "Windows OS-era themes (D55)") |
| F-25 | Icon size | M3 | Done (50-200 %, jumbo icons, per-monitor DPI, per-space 16–256 px; Ctrl+wheel per D9 and D52 / F-101); check pending (`TASKS.md` V: F13, Display, C59) |
| F-26 | Grid density | M3 | Done (icon spacing and edge padding) |
| F-27 | Label style | M3 | Done (lines, size, shadow mode) |
| F-28 | Title bar style | M5 | Open |
| F-29 | Windows accent color | M3 | Done; check pending |
| F-30 | Settings and menu theme override | M3 | Done; check pending |
| F-31 | Sort items in normal spaces | M3, M4 | Done: Explorer's Sort by (W14) and Keep sorted (W15); check pending (`TASKS.md` V: W15) |
| F-32 | Hover opacity | M5 | Open |
| F-33 | Animations: startup and exit, hide/show, new space, delete, fold | M5 | Partial: built for Startup, Delete, and Fold with the effects in `EFFECTS` (D12; `TASKS.md` section T), awaiting the on-screen checks in section V; Bounce and Scroll are built and await their checks (T19-T20); Magic lamp and Black hole are built and await their checks |
| F-34 | Start with Windows | M3, M8 | Done; check pending |
| F-35 | Snap to other spaces | M6 | Built (`D21`, `WindowSettings::snap_to_spaces`, `snap.rs`); check pending (`TASKS.md` section V: `F-35, F-66 (D21)`) |
| F-36 | Explorer-parity drag (move default, OLE drop target, right-button drag per D9) | M2 | Done (G5a-G5c); check pending |
| F-37 | Drag image | M2 | Done; check pending |
| F-38 | Clipboard cut / copy / paste | M2 | Done; check pending |
| F-39 | Delete to the Recycle Bin | M2 | Done; check pending |
| F-40 | Explorer icon size and view mode | M2, M4 | Done: icon size follows the desktop, whose View menu offers only Large, Medium, and Small icons, with labels below in Small icons (Windows 11, 2026-10-31; Windows 10 unverified, `TASKS.md` section V), so no view-mode mapping is needed (D18, W41) |
| F-41 | Independent item check boxes | M2 | Done; check pending |
| F-42 | Rubber-band, Ctrl+A, multi-item drag | M2 | Done within one space; check pending |
| F-43 | Info tips, compressed/encrypted colors, Explorer spacing | M2 | Done; check pending |
| F-44 | Title bar style (duplicate) | - | Merged into F-28 |
| F-45 | Auto-update from GitHub Releases | M8 | Done (D6; `TASKS.md` E8-E11); v0.3.0 is the first release with a signed feed, so the first update through it is v0.3.0 to v0.3.1; check pending (`TASKS.md` Z7c) |
| F-46 | Per-space looks in the settings window (scopes pane, Customize switch, highlight) | M3 | Done; check pending (`TASKS.md` H5, H4) |
| F-47 | Desktop overview map (monitors, wallpaper, miniature spaces) | M6 | Open; after F-19 and F-12 |
| F-48 | Item display presets (Match Explorer / Custom; more presets and import/export later) | M3, M6 | Partial: `Match Explorer's display` / `Custom` dropdown (`TASKS.md` C5); named presets (`C6`) decided in D47, sharing through theme files (C10) |
| F-49 | Tabs in spaces (per-space pagination or tabbed container groups, off by default) | M6 | Partial: Phase 1 (per-space pagination & ByGroup) built per D45; check pending (`TASKS.md` V: J1-J6); Phase 2 (titles as tabs) per D45: groups, their commands, one shown window per group, and titles as tabs, the menu entries, and the drag gestures built (J9-J14; checks pending, `TASKS.md` V: J11-J14) |
| F-50 | Accept non-file shell drags (Start menu / taskbar apps) as shortcuts | M2 | Done; check pending (`TASKS.md` V: L2; L1 findings) |
| F-51 | Modern color picker (replace the dated system `ChooseColor` dialog) | M3 | Done, and redesigned after the mockup: acrylic, hue and opacity sliders, hex/RGB/HSL entry, copy and paste, an eyedropper, and recent colors; check pending (`TASKS.md` V: F14) |
| F-52 | Spaces entries on the desktop background context menu (New space, Plinth Settings, ...) | M3 | Done: New space, Plinth Settings, and Show spaces (only while hidden) on the desktop background menu, each handing off to the running instance; check pending (`TASKS.md` section V: C9). M8 item 4 may move them into the Windows 11 top-level menu |
| F-53 | "New shortcut ▸": pick installed apps (Store apps included), or describe a custom target, to add as shortcuts | M3 | Done: the space menu's submenu and a space's Settings page "Shortcuts" (a preview with an X per item and a + tile); checked on screen 2026-10-13 |
| F-54 | "Paste shortcut" into a space, as in Explorer | M3 | Done; check pending (`TASKS.md` L5) |
| F-55 | "Add files…": pick files to add to a space | M3 | Done; check pending (`TASKS.md` V: L6) |
| F-56 | Explorer "Send to" / "Add to a Plinth space" entry | M3, M8 | Deferred; needs an instance hand-off and, for the Windows 11 menu, M8 item 4 |
| F-57 | Zoom pop-up: icon percentage or view name with zoom out, zoom in, and Reset (space-anchored for spaces, top-center for desktop) | M3 | Built (space-anchored update per D52 / F-101); check pending (`TASKS.md` V: C59) |
| F-58 | Theme files: save, load, and share a look | M3 | Done: the `.plinth-theme.toml` format (with optional space fonts, animations, and `ThemeDefaults`, D55), save/load dialogs, built-in OS and modern themes (`BUILTIN_THEMES`) listed in Settings, and `ThemeFile::resolve` for `--verb apply-theme`; checks pending (`TASKS.md` section V: C10c, "Windows OS-era themes (D55)") |
| F-59 | Scripting verbs for the running instance (out-of-process extension point) | M7 | Partial: `--verb` over `WM_COPYDATA` with `show`, `hide`, `new-space`, and `settings`, which `--show`, `--new-space`, and `--settings` now use, `apply-theme` (F-58), and the settings backup verbs (F-99); checks pending (`TASKS.md` V: N5c, N5d hide, N5d settings, N5d apply-theme, C57c); README's Scripting section shows them; decided in D46 (R16) |
| F-60 | Translation: the UI follows the Windows display language, with a Language override | M9 | Open; format decided in D20, the rest of the design is `TASKS.md` R18 |
| F-61 | Debug window (`--debug`): live log console, test-space tools, diagnostics, and simulations | Tooling | Built; awaiting on-screen check (`TASKS.md` section V, X4-X20 and extras) |
| F-62 | Space icons: an icon beside the title, matched from the space's name, changeable in the rename box and the space's settings | M5 | Built (S1-S14), decided in D16; awaiting the on-screen checks in `TASKS.md` section V |
| F-63 | Details columns: choose, resize, reorder, Date created | M4 | Done; check pending (`TASKS.md` V: W30, W31, W32); decided in D18 |
| F-64 | Browse into subfolders inside a lens | M4 | Done; check pending (`TASKS.md` V: W42, W43); decided in D18 |
| F-65 | Group by, as Explorer (every space) | M4 | Done; check pending (`TASKS.md` V: W37, W38); decided in D18 |
| F-66 | Measuring guides while moving or resizing a space: alignment lines, gaps in pixels, and equal-gap and equal-size marks (optional) | M6 | Built (`D21`, `WindowSettings::show_measuring_guides`, `render/guides.rs`, `win32/guide_overlay.rs`); check pending (`TASKS.md` section V: `F-35, F-66 (D21)`) |
| F-67 | A lens follows its folder when it is renamed or moved | M4 | Done; check pending (`TASKS.md` V: W45); decided in D19 |
| F-68 | Settings window polish: a fading highlight, a one-line icon and name header, scrolling long names, and cards | M3 | Done (built; decided in D26; G7 and G8 confirmed; S11, S12, G1-G6, G9, and G10-G12 awaiting on-screen checks in `TASKS.md` section V) |
| F-69 | Draw a space or lens on the desktop: a right-drag lasso, then "New space here" or "New lens here…" at the drawn rectangle, fitted to the grid | M3 | Open; decided in D27 (shared mouse hook decided 2026-12-07; Explorer menu spike `TASKS.md` C13) |
| F-70 | Privacy mode: per-space or global toggle that blurs icons and masks filenames until hovered | M5 | Built; decided in D34; check pending (`TASKS.md` V: C25d) |
| F-71 | Inline search/filter bar inside a space or lens to narrow visible items live | M7 | Built; decided in D33; check pending (`TASKS.md` V: C30) |
| F-72 | Smart lenses: show at most N entries, and only those modified in the last N days | M4 | Built; decided in D30; check pending (`TASKS.md` V: Smart lenses) |
| F-73 | OneDrive Status column in lenses: availability icon, tooltip, sort, and group from file attributes off the UI thread | M4 | Built; check pending (`TASKS.md` V: C18, P56, C31); Shared icon (`C32`) deferred in D49 |
| F-74 | Select several spaces (Ctrl+click title bars, or a marquee on the taken-over desktop) and move them together, as one undo entry | M6 | Open; decided in D42 (`TASKS.md` C33) |
| F-75 | Lens breadcrumbs: back to the lens's own folder in one step, and a click on any part of `Title › Sub › Sub2` goes there | M4 | Partial: "Go to lens folder" menu entry built (check pending, `TASKS.md` V: C34a); clickable title breadcrumbs decided in D43 (`TASKS.md` C34) |
| F-76 | "Show sync status" per lens: hide a OneDrive lens's status glyphs outside Details | M4 | Built; check pending (`TASKS.md` V: C35) |
| F-77 | Quick-hide options: keep loose icons visible, and spaces that never hide (with F-10, F-11) | M5 | Built (D35); check pending (`TASKS.md` V: C36c) |
| F-78 | Fold open modes: open on click or after a pause, beside F-04's open on hover | M5 | Built (D36); checks pending (`TASKS.md` V: C37) |
| F-79 | Mica-style backdrop: the wallpaper under the space, blurred and tinted, never other windows | M5 | Built (D37); check pending (`TASKS.md` V: C38) |
| F-80 | Icon tint: every icon drawn in one color, chosen or taken from the wallpaper, globally or per space | M5 | Open; decided in D37 (`TASKS.md` C39) |
| F-81 | Single-click to open, following Explorer's "Single-click to open an item" by default | M3 | Open; decided in D44 (`TASKS.md` C40) |
| F-82 | Windows on ARM: native ARM64 builds, installer, and update feed | M8 | Open; decided in D6 (`TASKS.md` C41) |
| F-83 | Policies: registry policies, with ADMX templates, that set and lock settings | M10 | Open; decided in D48 (`TASKS.md` C42) |
| F-84 | Layout templates: deploy one layout from a file or a share, in Locked, Flexible, or Unlocked mode | M10 | Open; decided in D48 (`TASKS.md` C43) |
| F-85 | Shared-device cleanup: rules that file a desktop's clutter at logon or on a verb, with a report and an undo | M10 | Open; decided in D48 (`TASKS.md` C44) |
| F-86 | Managed install: a machine-wide silent installer and a deployment guide (Intune, Group Policy) | M10, M8 | Open; decided in D6 (`TASKS.md` C45) |
| F-87 | Find anything: global hotkey search pop-up across all spaces and lenses | M7 | Open; approved from idea Y1 (`TASKS.md` C46) |
| F-88 | What's new in a lens: fading dot on newly arrived items and count on folded title | M5 | Open; approved from idea Y3 (`TASKS.md` C47) |
| F-89 | Step aside while presenting: auto-hide spaces during full-screen apps or presentation mode | M5 | Open; approved from idea Y5 (`TASKS.md` C48) |
| F-90 | Light and dark theme-file pairs: auto-switch when Windows switches light/dark | M5 | Open; approved from idea Y6 (`TASKS.md` C49) |
| F-91 | Tint from the wallpaper: average softened wallpaper color under the space as a tint source | M5 | Open; decided in D37, approved from idea Y7 (`TASKS.md` C50) |
| F-92 | Undo history submenu: "Undo ▸" lists recent entries to roll back to | M5 | Open; approved from idea Y9 (`TASKS.md` C51) |
| F-93 | Portable mode: `plinth.portable` marker keeps config and store local with zero registry writes | M8 | Open; approved from idea Y10 (`TASKS.md` C52) |
| F-94 | Spaces per Windows Virtual Desktop: show a space on all virtual desktops or one | M6 | Open; decided in D40, approved from idea Y11 (`TASKS.md` C53; spike first) |
| F-95 | Items glide on sort, Arrange, or lens change | M5 | Open; approved from idea Y12 (`TASKS.md` T49; after section T groundwork) |
| F-96 | Shake to tidy: shake a space by its title while dragging to Arrange it | M5 | Open; approved from idea Y13 (`TASKS.md` C54) |
| F-97 | Pre-release update channel: opt-in second feed for pre-release updates | M8 | Built: "Get pre-release updates" on Updates & About, and the `update-prerelease` feed `release.yml` refreshes; check pending (`TASKS.md` V: C55); decided in D6 |
| F-98 | Kept out of screen captures: omit spaces from screen shares and screenshots (`WDA_EXCLUDEFROMCAPTURE`) | M5 | Built; decided in D34, approved from idea Y16; check pending (`TASKS.md` V: C25d) |
| F-99 | Settings import/export (backup & reset): save/load `.plinth-settings.toml` packs and reset to defaults without touching spaces or stored files | M3, M6 | Built: Export settings…, Import settings…, and Reset to defaults on Settings > General, and the `export-settings` and `import-settings` verbs; checks pending (`TASKS.md` V: C57b, C57c) |
| F-100 | File and folder thumbnails: Explorer-style inline thumbnails across spaces, lenses, and the desktop layer via `IShellItemImageFactory` | M5 | Built; decided in D51; check pending (`TASKS.md` V: C58) |
| F-101 | Per-space zoom: focused/hovered Ctrl+scroll across 16–256 px with toggleable Explorer-style view crossing and space-anchored zoom pop-up | M3 | Built; decided in D52; check pending (`TASKS.md` V: C59) |
| F-102 | Filter tabs: a lens on the same folder showing only matching files (presets or custom patterns), merged as a tab or standing alone, marked with a magnifier | M6 | Built per D45; check pending (`TASKS.md` V: J15, J16) |
| F-103 | Auto desktop cleanup on request, with a first-run offer, suggested folders and optional lenses | M7 | Planned (D54, C61a–C61f). Depends on matching (C29b) and snapshots (C27c). |
| F-104 | Welcome and optional starter layout | M3 | Built (D56). Windows checks in TASKS section V. Cleanup follows F-103. |
| F-105 | Refresh stored items after outside changes | M2 | Planned (D3, C60a–C60c). Startup refresh exists. |


## 8. Open questions

Resolve each one during the milestone that raises it.

1. **Takeover safety (M2).** *Resolved:* D8.
2. **Desktop layer vs blur (M2).** *Resolved:* D8.
3. **Undo model (M2).** *Resolved:* D11.
4. **Translation format (M9).** *Resolved:* D20.
5. **A lens whose folder is renamed or moved (M4).** *Resolved:* D19.

Every other question raised so far is answered by a decision in section 2.

### Ideas waiting for a decision

Brainstormed 2026-11-05: features and small delights that no ROADMAP entry
covers yet. None is ready to build. Each says what it is, where it would
plug in, how big it is, and a recommendation. Once the maintainer approves
one, it gets an `F-xx` row (and a `Dx` decision if it needs one) in
this file, and its tasks are written in the `TASKS.md` section it belongs
to; then it leaves this list. A rejected idea is deleted with the reason in the
commit.

#### Features

- **Y4. Shell-folder lenses.** **Deferred (2026-12-07).** Lenses on the Recycle
  Bin, This PC (drives with a free-space bar), and Quick access. Fit: a
  `SpaceSource` variant whose listing comes from `IShellFolder` on the
  worker; D3's file rules need a line for each (Delete in the Recycle Bin
  deletes for good). Large; seniors only.
- **Y8. Colour labels.** **Deferred (2026-12-07).** Tag an item with a colour,
  drawn as a dot beside its label; a lens keeps its labels by path, capped.
  Fit: an `Item` field, a `Command`, a scene field, and an item-menu entry.
  Medium.

#### Quirks

- **Y14. Peek into a folded space.** **Deferred (2026-12-07).** Holding the
  pointer over a folded space's title shows its items in a pop-up below it,
  without unfolding it or moving its neighbours. Fit: a pop-up window drawing
  the space's own scene. Medium; deferred in favour of D36's unfold-on-hover.

## 9. Risks

- **Takeover fragility.** Hiding and driving Explorer's icon layer is
  undocumented and changes between Windows versions. It needs a watchdog and a
  hard "restore desktop" path.
- **Data loss on relocation.** Moving real files is destructive. Mitigations:
  move into the store with undo, never overwrite, and snapshot the manifest
  before bulk operations.
- **Uninstall deleting user data.** The installer deletes its install root on
  uninstall. Mitigation (D6): the custom NSIS template installs into
  `%LocalAppData%\Plinth.App`, distinct from the data parent
  `%LocalAppData%\Plinth`, and a test asserts the config and storage paths
  are never inside the install root (`TASKS.md` E7).
- **Composition complexity.** DirectComposition plus per-monitor DPI plus
  animation is the largest single technical investment.
- **Undocumented blur API.** `SetWindowCompositionAttribute` could change in a
  future Windows release. If it does, spaces simply lose their blur, and the
  code is isolated in `win32/dwm.rs`.
- **Undocumented drag sources.** What the Start menu and the taskbar put in a
  drag (formats and allowed effects) is not documented and may change between
  Windows builds. Mitigation: decide a drop by the allowed effects rather than
  by format (`TASKS.md` L2), and offer a non-drag path ("New shortcut ▸ From
  installed apps…", F-53).
- **Scope.** The parity checklist covers a lot of ground. The milestone gates
  exist to keep each release shippable.

## Appendix A. Progress log

Moved to `archive/ROADMAP-progress-log.md` (history up to v0.2.0). The git log
and the GitHub release notes record what landed since.
