# TASKS

Concrete, self-contained work items. `ROADMAP.md` says *what* to build and in
what order; this file says *how*, one task per commit. Tasks are written so a
contributor (human or model) can do one without designing anything new.

Only open work lives here. A finished task is deleted; the commit that
finished it is its record (`git log --grep '(K2)'`), and its id is retired
(rule 7). Tasks finished before 2026-11-09 are in `archive/TASKS-done.md`
(history only; its file and line pointers predate the R1 and K splits).
Built-but-unconfirmed work is listed in section V.

**Urgent first:** a task marked **[urgent]** goes ahead of everything else in
its section.

**Pick a task:** these are ready for any contributor, now that human checks
are collected in section V instead of blocking:
- section Z's check batches (Z5b-Z5g), for anyone with a screen, and Z7a
  and Z7c, for anyone with a clean VM: v0.3.0 shipped before them;
- section P's "Juniors and interns" list, the best place for a first task,
  ranked most severe first, so take one from the top;
- section B's icon picker tasks: B49 next;
- the M5-M8 and Workplace feature tracks in section C (C26-C59): their
  design decisions are recorded in
  `ROADMAP.md` section 2, so their one-commit implementation tasks are ready
  to pick up (with C32 deferred until Windows/OneDrive exposes sharing state);
- anything else not marked **[needs decision]**, "still to design", or in
  section D.

**Recommended next order (2026-12-17).** The
[engineering priorities](ROADMAP.md#reliability-and-extensibility-across-milestones)
explain the order. Skip a blocked task and take the next independent one.

1. **Wave 3 (settings atomicity, preview isolation, and update behavior).**
   Land P60b–P60c
   (field-scoped menu merge, windowless end-to-end test),
   and P64a–P64b (testable update transitions and channel invalidation). P65
   (local `plinth-update` edge-case tests) is independent and ready for any
   contributor.
2. **Check the desktop and measure performance.** With clean VMs take O12
   alongside the Z and V checks, including C21. With a screen take B49 or
   O11. B58a measures tabbed views. Investigate P52 when a live share is
   available. Keep O10 alongside the reserved R19 and R20 designs.
3. **Finish M2 and prepare cleanup.** Start with C60a for a small, testable
   slice of the stored-file watch. C60b–C60c connect it. For cleanup,
   C27b and C29b can proceed independently. C61a needs maintainer input
   before C61b–C61f. See [the feature tasks](#c-features-roadmap-m2-m3-m5-m7).
4. **Continue M5.** Take C36e (Quick-hide gesture), C39 (icon tint) or
   C50 (wallpaper tint) when the higher priorities are complete or blocked.
   Keep using shared settings rows (D47) and the pack loader (D46).

Section P's "Seniors only" list is for experienced contributors.

L1 needs a maintainer's on-screen findings. Skip tasks marked **[needs
decision]**, everything in section D, and the deferred ideas in ROADMAP
section 8, which are not tasks yet. Phases 4 and 5 are complete; their
on-screen checks are in section V.

## How to work a task

1. Use the file map below to find code, and follow the recipe for your kind
   of change. Read the `ENGINEERING.md` sections it names (all of it before
   an architectural change or Win32 work), then only the `CONTEXT.md`
   sections a task names.
2. One task per commit. Do not fix "nearby" things; note them under **Found
   while working** at the end of this file instead. A wrong sentence in a
   doc the task follows or changes is not nearby: fix it in the same commit
   (`ENGINEERING.md` section 2).
3. Line numbers drift; find code by the function or type name given.
4. If the code does not match the task, or the task needs a design decision
   it does not state, **stop and ask**. Do not improvise.
5. Copy the pattern the task points at, preferring the recipes below. Leave
   the code more readable than you found it, within the task's scope. If no
   extension point fits, stop and ask rather than special-casing.
6. Done means: fmt, clippy `-D warnings` (no new `#[allow]`), and tests pass
   (`ENGINEERING.md` has the commands), with new tests for new logic;
   `CONTEXT.md` updated where
   behavior changed, and the `ROADMAP.md` feature index (section 7) where a
   feature's status changed; a `CHANGELOG.md` "Unreleased" line for a
   change a user would notice; and the task's own "Done when" list.
7. Commit in the `ENGINEERING.md` style with the task id in parentheses
   (`refactor: split d2d.rs (K2)`). In the same commit, delete the task here
   and add its id and title as one line under "Retired ids" at the end of
   `archive/TASKS-done.md`. A new task takes an id that no task here and no
   line in the archive uses; `crates/plinth-app/tests/guards/task_ids.rs` fails
   on a reused one.
8. **[needs human]** tasks need an on-screen check you cannot do. Implement,
   list exactly what to check in the commit body, add a row to section V
   (the human test compendium), and retire the task as in rule 7. The check
   does not block the next task; work continues while it awaits a person.
   Run any `scripts/onscreen/` check that covers part of it first, and cut
   what it covers from the row, as section O's rules say. Anything only a
   human can record (for example L1's findings) is noted in the compendium.

## File map

Where each kind of code lives. Paths are under `crates/`.

| To change... | Look in |
|--------------|---------|
| The model (spaces, items, views, the desktop layer) | `plinth-core/src/{space,view,item,desktop,desktop_layer}.rs`; a space's title bar, tab strip, status bar, and resize edges in `space_chrome.rs` |
| A lens's list: filter, sort, ids, built on the watch worker | `plinth-core/src/lens_build.rs` (`LensBuilder`, `LensRules`), `App::sync_watches` in `app/lens.rs` |
| Item ordering, both kinds | `plinth-core/src/sort.rs` (`SortRule`) |
| A model mutation | `plinth-core/src/command/` (`Command` and the dispatch in `mod.rs`; one `apply_<variant>` method each in `space_ops.rs`, `item_ops.rs`, `lens_ops.rs`, `layer_ops.rs`, `tab_ops.rs`) |
| Tab groups: membership and what keeps a group whole | `plinth-core/src/tab_group.rs`, `tabs.rs` (`TabMembership`) |
| A lens's folder view and entries | `plinth-core/src/source.rs` (`SpaceSource`, `FolderView`, `FolderEntry`) |
| Grid, sizes, snapping | `plinth-core/src/layout.rs` (`GridSpec`, `arrange_space`), `plinth-core/src/snap.rs` (`snap_move`, `snap_resize`, `auto_gap_axes`, `measure_guides`) |
| Where each item sits in the current view, the scroll extent, and hit rects | `plinth-core/src/view_layout.rs` (`ViewLayout`, `ViewMetrics`) |
| A look setting or color | `plinth-core/src/theme.rs` (`Theme`, `Palette`, `*_RANGE`) |
| A non-look setting, config load/migrate | `plinth-config/src/schema.rs` (`WindowSettings`, `Config::migrate`) |
| Config file paths and atomic save | `plinth-config/src/store.rs` |
| CLI flags | `plinth-app/src/cli.rs` |
| Startup before the window loop | `plinth-app/src/bootstrap.rs` |
| Handling an `Event` | `plinth-app/src/app.rs` (`on_event`) |
| Timer and menu ids, preset tables | `plinth-app/src/app/ids.rs` (`Timer`, `MenuId`, `*_PRESETS`, `SORT_MENU_IDS`) |
| Saving, dispatching a `Command` | `plinth-app/src/app/persist.rs` |
| Undo and redo stack, applying entries | `plinth-app/src/app/undo/` (`mod.rs` applying and restoring, `stack.rs` the stack and entries, `files.rs` reversing file changes) |
| An `Effect` a pure decision returns, and `App::run` that carries it out (R17) | `plinth-app/src/app/effect.rs` |
| What a space looks like, refresh/re-flow, takeover | `plinth-app/src/app/view/` (`mod.rs`, `system_look.rs`, `cache.rs`, `look.rs`, `layer.rs`) |
| Surface (space or desktop layer) lookups | `plinth-app/src/app/hit.rs` |
| Mouse, resize, hover | `plinth-app/src/app/pointer/` (`mod.rs` gestures, `hover.rs` hover and cursor, `space_events.rs` the event entry) |
| Privacy mode: which spaces mask, reveal, re-mask | `plinth-app/src/app/privacy.rs` (`PrivacyRuntime`, `App::is_masked`), `plinth-app/src/scene/privacy.rs` (what a masked scene carries) |
| Privacy mode's drawing; hiding from screen capture | `plinth-platform/src/render/d2d/privacy.rs` (blurred icons, `draw_name`'s bars), `plinth-platform/src/render/privacy.rs` (the bars' word layout, the pixelate fallback), `plinth-platform/src/win32/screen_capture.rs` (`WDA_EXCLUDEFROMCAPTURE` on a space, its shadow, and its overlays) |
| The mouse wheel: zoom, Details sideways, the view's axis | `plinth-app/src/app/wheel.rs` |
| Ctrl+wheel, zoom, the zoom pop-up's behavior | `plinth-app/src/app/zoom.rs` |
| Drag, drag image, drag out | `plinth-app/src/app/drag.rs`, `plinth-app/src/app/snap.rs` |
| Dragging a Details header or its dividers | `plinth-app/src/app/columns.rs` |
| Selection, arrow keys, type-to-select | `plinth-app/src/app/selection.rs` |
| Group names and which group an item is in (pure) | `plinth-app/src/grouping.rs` |
| A grouped space's display order | `plinth-core/src/grouping.rs` (`Grouping`), read by `ViewLayout`; `App::sync_grouping` in `app/view/mod.rs` keeps it current |
| Inline rename | `plinth-app/src/app/rename.rs` |
| Drops, delete, prune | `plinth-app/src/app/files/` (`mod.rs`, `delete.rs`, `shortcuts.rs`) |
| A normal space's item facts, read again at startup | `plinth-app/src/app/facts.rs` (asking and applying), `plinth-platform/src/fact_jobs.rs` (the worker's batches), `IconCache::read_item_facts` in `win32/icons/` |
| Cut / copy / paste | `plinth-app/src/app/clipboard.rs` |
| Space, item, and tray menus | `plinth-app/src/app/menus/` (`mod.rs` the tray, item, and desktop menus, `space_menu.rs` the space menu's entries and choices, `new_space.rs`, `entries.rs`) |
| Settings window behavior (open, preview, Apply, Cancel) | `plinth-app/src/app/settings_session/` (`mod.rs` opening, edits, and previews, `apply_cancel.rs` Apply and Cancel) |
| Settings pages, fields, `field::` ids (pure) | `plinth-app/src/settings/` (`mod.rs`, `ids.rs`, `setting.rs` (`Setting`, a field as one row), `tables.rs`, `nav_groups.rs` (`Page`), `look_pages.rs` the look's pages, `config_pages.rs` Plinth's and the new-space defaults, `pages.rs` a space's own, `view_fields.rs` and `fold_fields.rs` the cards those share, `apply.rs`, `session.rs`) |
| Show/hide, desktop verb, start with Windows | `plinth-app/src/app/visibility.rs` |
| Update checks, downloads, automatic installs | `plinth-app/src/app/update.rs`, `plinth-update/src/lib.rs` |
| Model → `SpaceScene` (pure) | `plinth-app/src/scene/` (`mod.rs`, `details.rs`, `status.rs`, `chrome.rs`, `thumbnails.rs`, `privacy.rs`) |
| Test fixtures that build the model through `Command`s | `plinth-app/src/fixtures.rs` |
| Managed store for dropped files | `plinth-app/src/storage.rs` |
| Events the platform raises | `plinth-platform/src/input.rs` |
| Menu and settings-form data types | `plinth-platform/src/ui.rs` |
| `Ui` methods, the message loop | `plinth-platform/src/win32/runtime/` (`mod.rs`, `ui_spaces.rs`, `ui_input.rs`, `ui_shell.rs`, `ui_chrome.rs`) |
| Controller window (tray, hotkeys, timers, `WM_APP` dispatch) | `plinth-platform/src/win32/controller.rs` |
| `WM_APP` message ids | `plinth-platform/src/win32/messages.rs` |
| Keys (spaces are never focused) | `plinth-platform/src/win32/keyboard.rs` (`fn watched_key`), `win32/key_modes.rs` (the hook's flags), `win32/hook_thread.rs` (the thread the keyboard and mouse hooks run on) |
| Space window procedure, DWM, shadow window | `plinth-platform/src/win32/space_window/` (`mod.rs`, `zorder.rs`, `mouse.rs`, `frame.rs`, `paint.rs`), `dwm.rs`, `shadow_window.rs`, `render/shadow.rs`; `win32/press_trace.rs` logs where a press or the desktop menu's click came from |
| An animation effect | `plinth-core/src/animation.rs` (the tables), `plinth-platform/src/render/transition.rs` (frame math), `render/d2d/` (drawing), `win32/space_animation.rs` (playing it on a window), `win32/overlay.rs` and `win32/layered_overlay.rs` (windows beside the space); the recipe is section T |
| Drawing | `plinth-platform/src/render/scene.rs`, `render/guides.rs` (`GuidesVisual`), `render/d2d/` (`mod.rs` the `Painter`, `chrome.rs` headers and the status bar, `effects.rs` an animation's resources, `prepared.rs` the `PreparedScene`, `drag_image.rs` the drag image, `guides.rs` the measuring guides renderer) |
| Live measuring guides overlay | `plinth-platform/src/win32/guide_overlay.rs`, `render/guides.rs`, `render/d2d/guides.rs` |
| The zoom pop-up window and its layout | `plinth-platform/src/win32/zoom_bar.rs`, `render/zoom_bar.rs`, `render/d2d/zoom_bar.rs` |
| Settings window controls | `plinth-platform/src/win32/settings_window/` (`mod.rs`, `build.rs`, `field.rs`, `update.rs`, `nav.rs`, `paint.rs`, `commands.rs`, `preview.rs`, `cards.rs`, `header.rs` the line above the page, `title.rs` the title's scroll, `scroll.rs` a page taller than the window); the title's pure motion is `plinth-platform/src/title_scroll.rs`; the card grouping is `plinth-platform/src/settings_cards.rs` |
| The debug window (`--debug`) | `plinth-platform/src/win32/debug_window/` (`mod.rs`, `build.rs`, `layout.rs`, `pages.rs`, `console.rs`); the console's pure model in `plinth-platform/src/debug_console.rs`; the log capture in `plinth-app/src/debug_log.rs`; the panel and actions in `plinth-app/src/app/debug/` |
| The color picker popup | `plinth-platform/src/win32/color_picker/` (`mod.rs` the window, `state.rs` its input, `format.rs` the value box's text, `draw.rs` the settings swatch), `render/color_picker.rs` (layout), `render/d2d/color_picker/` (`mod.rs` the painter, whose ignored `render_preview` test writes PNGs; `pen.rs` its drawing kit) |
| Shell: open, item menu, drag out | `plinth-platform/src/win32/shell_items.rs` |
| Shortcuts from dropped shell items, custom targets | `plinth-platform/src/win32/shortcuts.rs` |
| The installed-apps picker and its cache, the custom shortcut dialog | `plinth-platform/src/win32/{app_picker,app_catalog,shortcut_dialog,dialog}.rs` |
| Desktop enumeration, icons | `plinth-platform/src/win32/desktop_items.rs`, `win32/icons/` (`mod.rs` the cache, `load.rs` the shell reads, `worker.rs` the load worker), `icon_queue.rs` (what the worker loads next) |
| Folder watching (lenses and Desktop) | `plinth-platform/src/win32/folder_watch/` (`mod.rs`, `worker.rs`, `folder.rs`, `timing.rs`) |
| Icon-set glyphs (SVG to pixels) | `plinth-platform/src/render/glyph.rs` (the document), `render/d2d/glyph.rs` (the rasterizer), `win32/glyphs.rs` (the cache) |
| Takeover: hide icons, watchdog | `plinth-platform/src/win32/{desktop_icons,watchdog}.rs` |
| CI and release | `.github/workflows/{ci,release,icons}.yml`, `crates/plinth-app/build.rs` |
| The file-size limit and its exceptions | `plinth-app/tests/guards/file_size.rs` (`ALLOWED`) |
| The other repository guards: task ids, ids in comments, unused pub items, doc references | `plinth-app/tests/guards/{task_ids,comment_ids,dead_pub,doc_refs}.rs` |

Ids (`WM_APP` messages, timers, menu ids, `field::` ids): never renumber
one. "Next free" in the recipes means the highest value in that list plus
one; read it from the code. `CONTEXT.md` section 6, "Message, timer, and id
tables", says where each list lives and which test guards it.

### Recipe: a new global setting

The pattern used by `Theme.icon_size` / `Theme.overlay_size`:

1. `plinth-core/src/theme.rs` (or `plinth-config/src/schema.rs` for a
   `WindowSettings` field): add the field with a `///` doc, give it a value in
   `Default`, and rely on the struct-level `#[serde(default)]`. If it is a
   range, add `pub const <NAME>_RANGE`/`<NAME>_DEFAULT` like `OVERLAY_SIZE_RANGE`,
   and clamp it in `Theme::clamped` so a hand-edited file loads in range.
2. `plinth-app/src/settings/`: add a row. A `field::` id goes in `ids.rs`
   (next free), and an option table in `tables.rs`. The setting is one
   `Setting` row (`setting.rs`) in the table of what it edits, shown on its
   page with `ROW.field(target, env)`; the row applies its own edits, so it
   needs no arm in `apply.rs`.
   - A look setting is a row in `LOOK_SETTINGS` (`look_pages.rs`; copy
     `ICON_SIZE`, `MODE`, `USE_ACCENT`, or `TINT`). It is fed the look being
     edited, so it is per space with no further work.
   - A setting over `Config` on Plinth's pages or the New pages is a row
     in `CONFIG_SETTINGS` (`config_pages.rs`; copy `START_HIDDEN` or `SNAP`).
   - A control the View, Sort, or Fold cards share is a `const fn` from a
     field id and an effect to its row (`view_fields.rs`, `fold_fields.rs`),
     listed in each page's table with that page's own id.

   A row returns its `FieldEffect` (see `settings/mod.rs`), keeps its
   label as English text until translation (R18), and reads Windows state from the
   `Env` it is handed. A `Choice` trades an index into its `(value, label)`
   table, so that table stays the one list; a control `Control` lacks is a
   new variant with `field` and `apply` arms and tests in `setting.rs`. A
   field that reads the session or which space is selected, or sends
   another command than its page's, stays a hand-written `Field` with its
   own handler, and `hand_written` in `settings/mod.rs`'s tests names it
   (ROADMAP D47). A button instead gets a `ButtonAction` variant
   (`settings/mod.rs`), a line in `button_action`, and an arm in
   `App::on_settings_button`. The tests `field_ids_are_unique`,
   `every_editable_field_is_a_row_or_hand_written`, and
   `every_button_has_an_action` fail until the field is wired up.
3. If Cancel must undo a re-flow or restyle, extend `settings::needs_relayout`
   or `needs_restyle` (called from `App::cancel_settings`).
4. If Apply must act outside the config, use `App::apply_settings`
   (`app/settings_session/apply_cancel.rs`). Identify what can fail and
   how to restore the previous state. Use D47 and D50 for what survives
   Cancel, a failed Apply and an ordinary save during preview.
5. Tests: a serde round-trip / missing-field default test in core or config,
   and an `apply_field` test in `settings/apply.rs` (copy
   `start_with_windows_is_pending`). For a per-space field also test
   preview, a separate menu edit, Cancel, Undo and reload. Keep the menu
   change undoable without adding a Settings edit to history.

A look setting outside `Theme` and `GridSpec` goes into `SpaceLook` (keep
`from_global`, `clamped`, and `grid` in step). The app reads a space's values
through `theme_for(id)`, `grid_for(id)`, and `palette_for(id)`, never
`config.theme` directly.

### Recipe: a new model change (`Command`)

1. `plinth-core/src/command/mod.rs`: a variant with a `///` doc and a
   one-line arm in `apply_with_layout` calling `self.apply_<variant>(..)`,
   written in `space_ops.rs`, `item_ops.rs`, `layer_ops.rs`, or `tab_ops.rs` (using
   `with_space` for a single space). Return `NotFound` for a missing id,
   `Rejected` when not allowed (for example a locked space), else `Applied`,
   also when the model already holds what was asked (`CommandOutcome`'s doc;
   `RefreshItemFacts` is an exception, `CONTEXT.md` section 4).
   Name the affected surfaces in `Desktop::touched_directly`
   (`command/touched.rs`). `Desktop::touched_by` adds their tab groups.
   Classify the command in `Command::mutates_items` so derived views
   see a new item revision even when the length stays the same.
2. Tests in `command/mod.rs`'s `tests` module: one per outcome. Copy the
   closest variant's tests there: `SetSpaceIcon`'s for a plain setter,
   `Reflow`'s for a layout change.
3. App: call it through `self.commit(ui, command, at)` (`app/persist.rs`),
   which repaints what `touched_by` names and saves; bare `self.dispatch`
   only when the caller repaints or saves in its own way. Never mutate
   `self.config.desktop` directly.
4. The variant's `///` doc is its documentation; no doc lists the variants
   (`ENGINEERING.md` section 7). Add a line to `CONTEXT.md` section 4,
   "Command layer", only for a rule that doc cannot show.

### Recipe: a new key

1. `plinth-platform/src/input.rs`: a `SelectionKey` variant (no data) with
   a `///` doc. Only a key that carries data gets its own `Event` variant and
   `WM_APP` id (in `win32/messages.rs`, decoded in `event_for` in
   `win32/controller.rs`).
2. `win32/keyboard.rs`: a `SEL_*` code and a branch in `fn watched_key` under
   the right flag (the `ENGINEERING.md` Keys table) that returns
   `SELECTION_KEY` with it, plus a row in that flag's `keys_for_*` test; map
   the code to the variant in `fn selection_key` (and its test).
3. `plinth-app/src/app.rs`: handle it in `App::on_selection_key`, calling
   a method in the `app/` module that owns the behavior.
4. Add the key to the `ENGINEERING.md` Keys table (the one flag-by-key
   list) and a user-facing line to `README.md` Controls. Add an exact step,
   range, or edge case to `CONTEXT.md` section 8 only if it has one.

### Recipe: a new global hotkey

1. `plinth-config/src/schema.rs`: a `WindowSettings` string field for the
   binding (default empty, so it starts unbound).
2. `settings/ids.rs`: two `field::` ids (the text field and its note).
3. `settings/tables.rs`: a `HotkeyAction` variant and a `HOTKEY_BINDINGS` row
   (action, ids, label, setting); the Hotkeys page, staging, Apply, and
   registration all read the table.
4. `app.rs`: the action's arm in `App::on_hotkey` (the compiler asks for it).
   Extend `each_action_has_one_binding` and
   `each_binding_stores_its_own_setting` in `tables.rs`.
5. Exercise a conflict after another binding has changed. Verify the old
   registrations and a successful retry through the shared Apply path.

### Recipe: a new menu entry

1. `app/ids.rs`: a `MenuId` variant (next free value) and its `ALL` entry. An
   entry in a family (opacity, icon size, sort) also gets a row in its preset
   table.
2. `app/menus/`: a `menu_item` in the builder (`app/menus/entries.rs` for pure
   entry-list and submenu helpers, `app/menus/space_menu.rs` for
   `show_space_menu`, `app/menus/mod.rs` for `show_tray_menu` and
   `show_item_menu`, and an arm for the chosen id). Entries shared by the tray
   and the space menu go through `run_common_menu`.
3. Update the user-facing menu list in `README.md` Controls; add a rule,
   range, or edge case to `CONTEXT.md` section 8 only if the entry has one.

### Recipe: a new visual in a space

1. `render/scene.rs`: a `SpaceScene` field with a `///` doc and a neutral
   default (copy `highlight`).
2. `plinth-app/src/scene/mod.rs`: fill it in `space_scene` (and
   `desktop_layer_scene` if the layer needs it), with a scene test (copy
   `the_settings_highlight_reaches_the_scene`).
3. `render/d2d/`: draw it in `Painter`'s paint path without allocating;
   pre-compute in `PreparedScene` if needed.

### Recipe: behavior on both spaces and the desktop layer

Take a `Surface`, not a `SpaceId`, and read through the `surface_*` accessors
in `app/hit.rs`. If one is missing, add it there for both variants rather than
matching on `Surface` at the call site.

### Recipe: a view or lens change

ROADMAP D3 (a lens's files), D17 (views, sort rules, lens settings), and D18
(lens and view extras) are the spec. A view, the status bar, and a sort rule
work the same on every space; only the folder, the title, and hidden files
are lens-only. `CONTEXT.md` section 11 has the words (watch, debounce, I/O
completion port).

- **Tables carry the design.** A view is a `VIEW_MODES` row
  (`settings/tables.rs`); the Sort by keys are `SORT_KEYS`, the Details
  columns `DETAILS_COLUMNS`, and the status bar's buttons `STATUS_BUTTONS`.
- **Derived views.** Give each cached result a test that replaces or
  reorders items without changing the count. Use the revision from
  `Space::items_revision` for item changes. Check that painting, hit
  testing and keyboard activation agree on the same visible items.
- **Explorer is the reference.** Match the same folder in Explorer beside the
  space at 100 % and 150 %. A measured size is a named constant in 96-DPI
  pixels whose comment says it was measured. Glyphs use only code points both
  Segoe Fluent Icons and Segoe MDL2 Assets have, each named beside its
  constant.
- **A scratch lens.** Use "New lens…" in `./scripts/dev.ps1 -OnTop` on a
  throwaway folder, never one you care about: Delete in a lens recycles real
  files. To hand-make one, exit the app and add this to
  `%TEMP%\plinth-dev\plinth.toml`, with an `id` no other space has:

  ```toml
  [[desktop.spaces]]
  id = 90
  title = "Lens test"
  rect = { x = 100, y = 100, width = 320, height = 240 }
  source = { folder = { path = "C:/Temp/lens-test" } }
  ```

- **Files.** A change that moves, copies, or deletes files lands complete or
  not at all. It acts only on items the user can see and selected (a
  filtered-out or folded item is never selected), inside the lens's own
  folder, and passes the storage check on its final path. Only an entry the
  listing marks a directory is browsable; a `.lnk` to a folder opens.
- **Events cross.** A listing is a posted message, so it can arrive after
  Change folder… or a step into a subfolder; it carries the folder it read,
  and `on_lens_listing` drops a stale one. `transfer_files`, `pick_folder`,
  and `alert` pump messages: hold no runtime borrow across them, and look the
  space up again afterwards. Anything that holds an `ItemId`, a group, or a
  column between events checks that it still exists and cancels quietly. A
  menu edit while Settings is open goes into its snapshot, so Cancel never
  undoes it. A key's handler looks up the current space when it runs.
  Bursts (column drags, Ctrl+wheel, typing in a filter) re-lay out per event
  and save once, through `schedule_save`.
- **50,000 files without a hitch.** Layout is arithmetic: the rect for index
  `i`, and prefix sums for groups. Text is formatted once, only for the items
  a scene carries. No IO on the UI thread beyond what the listing read. A
  change to `LensBuilder`, `SyncLens`, sorting, filtering, or grouping times
  itself on 50,000 entries and records the dated result in its commit body.
- **Config values are untrusted.** Clamp ranges, cap list lengths, drop
  duplicates, and ignore unknown names (`#[serde(other)]`); each new field
  gets a test that loads a hostile value. Patterns stay linear: no regex
  crate.

### Recipe: a debug control

ROADMAP D14 is the spec. The control is three edits: a `DebugId` variant
(`app/debug/ids.rs`, the next free value, and its `ALL` entry), a
`DEBUG_CONTROLS` row (`app/debug/table.rs`: id, section, label), and an arm
in both `App::debug_control` (what it shows) and `App::on_debug_control`
(what it does). The compiler and `every_control_has_one_row` point at
whatever is missing. Then:

- An action calls the `App` method or sends the `Command` that the menus,
  settings, or drops already use; if none fits, stop and ask.
- Session only: no config field, no saved toggle, and no undo entry.
- Ask before anything destructive with `self.debug_confirm(ui, question)`,
  which adds the config path and the real-config warning.
- Log what an action did with one `tracing::info!` line starting `debug:`.
- One file per section in `app/debug/` holds its actions; `mod.rs` keeps the
  framework and the two routing matches.

### Recipe: an icon set or a space-icon change

ROADMAP D16, amendments included, is the spec.

- **Packs are rows.** An icon set is one `IconSetSpec` row in `ICON_SETS`;
  the cache, the download, the picker, and saved names are keyed by its
  `prefix`. Reach a set through `ICON_SETS`, `icon_set(prefix)`, or
  `default_set()`; no code outside the Fluent row names Fluent.
- **The network only after consent.** `plinth_update::fetch_signed`,
  started from `IconStep::Fetch`, which only an `Allowed` consent produces,
  is the one way to download a set.
- **Saved names never change.** A config stores `<prefix>:<name>`;
  `assets/icons/<prefix>-names.txt` lists every name a set has shipped, and
  the trimmer refuses to drop one.
- **Display only, outside a rename.** The title icon has no hit test, hover,
  or click except while its space's title is being renamed;
  `title_icon_rect` is the one place its geometry lives.
- **Glyphs are rasterized off the paint path,** through the `GlyphCache`; a
  scene carries a finished `Icon`.
- **One undo entry** per icon change, through `App::record_effects`,
  labelled "Change icon".

---

## Z. v0.3.0's checks, after the tag (ROADMAP section 4)

v0.3.0 was tagged on 2026-11-13 (maintainer) with every fix of its gate
landed and the gate's checks, Z5 and Z7, not yet run. They stay open here
and run against the released v0.3.0. Nothing waits for them: the freeze on
other work ended with the tag.

A check that fails becomes a fix task in section P for v0.3.1, unless the
maintainer keeps it as a known issue; then it joins "Known issues" in
`CHANGELOG.md`'s "Unreleased" section. P32 shipped as one.

Who takes what:

- **Interns with a screen:** the Z5 batches, Z7a, and Z7c.
- **The maintainer:** what the failures become.

- [ ] **Z5. Pass the marked rows (maintainer).** **[needs human]** R7,
  limited to the `(v0.3)` rows, scripted ones first (section O). Rule 8 and
  section V's rules hold: a passing row is deleted, and a failing one is
  handled as above.
  - Split into batches, one intern and one sitting each, grouped by the
    setup they share. The rows for P36 and P46 are in batches Z5g and Z5d;
    those for P49 and P50 are in Z5d.
  - Until P49 (found 2026-11-08), a space drawn through composition could
    show an old frame, another space's, or nothing after a click. Any row a
    batch passed on a build without it, where the picture matters, is run
    again. v0.3.0 has the fix; v0.3.0-alpha.1 does not.
  - Rules for every batch:
    - Run `./scripts/dev.ps1` for a scratch config, never the real one.
      Never pass `-Fresh` without asking the maintainer first: it deletes the
      scratch config and its stored files (`AGENTS.md`, Directive 1).
    - Use throwaway folders and files only. Rows that recycle or delete
      files go on a VM or a test account.
    - Do the `(script)` and `(part script)` parts by hand until the O tasks
      script them.
    - Report each row as pass, fail, or not covered (this machine lacks the
      setup), with the Windows version, the display scale, and what you saw.
      Whoever commits the results follows section V's rules; a failure goes
      to the maintainer.
  - [ ] **Z5b (intern). Views and sorting.** W8, W9, W11, W12, W13, W15,
    W16, W17, W18, W19, W21, W22, W23, W28, W33, W37 and W38, W39, W47, W48.
    W18, W21, W22, and W33 need Explorer open beside the space.
  - [ ] **Z5c (intern). Details and browsing.** W27, W30, W31, W32, W35,
    W42, W43, W44.
  - [ ] **Z5d (intern). Drops, drags, and the clipboard.** F1-F5, G5a, G5b,
    G5c, Right-drop greying, C21a, C21b, L2, L5, L6, Drag and drop,
    Clipboard and rename, P25, P37.
  - [ ] **Z5e (intern). Undo.** U3, U4, U5, U6, U7, P10. After Z5d, whose
    moves these undo.
  - [ ] **Z5f (intern). The taken-over desktop.** Takeover on (Settings >
    General) in the scratch config: I8, Desktop menu, Menu at the click, New
    on the desktop, Layer rename, Desktop drop, Spaces above the layer. Turn
    takeover off afterwards.
  - [ ] **Z5g (intern). The debug window and startup.** `--debug`: X7, X8,
    X9, Delete stress spaces; then P35, which holds the scratch config open.
    X7 recycles files, so a VM or a test account.
  - The install and update rows (E5-E7 and E10-E12, F-45 automatic install,
    Update install failure) need an installed build, so they go with Z7a and
    Z7c.

- [ ] **Z7. The dry run on clean machines (maintainer).** R12 (section D)
  is the checklist, with v0.3.0. It is the first release with an update
  feed, so the update to v0.3.1 is the check that matters most. Record the
  findings as R12 says.
  - Decided 2026-11-13 (maintainer): the feed is tested with v0.3.0
    itself, and a v0.3.0 install updating to v0.3.1 is its first real
    check. The updater reads `releases/latest/download/latest.json`
    (`UPDATE_ENDPOINT` constant in `plinth-update/src/lib.rs`), and
    GitHub's "latest" never names a pre-release, so on the stable channel no
    pre-release can update to another. "Get pre-release updates" reads the
    `update-prerelease` release's feed instead (C55, since retired).
  - [ ] **Z7a (intern; clean VMs). Install, run, uninstall.** On clean
    Windows 10 and 11 VMs, with v0.3.0, every R12 check except the update
    itself: the zip's contents, the extracted exe, the installer, the
    uninstall, and what SmartScreen shows. Add the rows E5-E7, E12, and
    Update install failure as far as they go without a newer release.
    Record the findings as R12 says.
  - [ ] **Z7c (intern; clean VM). The update.** Install v0.3.0 and keep
    the VM until v0.3.1 is out, then update to it. Also E10, E11, and F-45
    automatic install.

## B. Code health (any contributor)

A B task is a behavior-preserving refactor: the test count only grows, and no
user-visible change is expected. The exceptions are performance work: B32-B36,
B39-B43 (the lens-performance costs left by B33/B37), B44-B50 and B58 below.
Finished ones are in git history and, before 2026-11-09, in
`archive/TASKS-done.md`.

### The icon picker and other long lists (B44-B50)

The icon picker froze for seconds on opening and on every search keystroke
(found 2026-11-05). Measured in a release build, a glyph cost about 55 ms to
draw, because each one made a new Direct3D device. B44 (archived) keeps one
device context, and a glyph now costs about 0.33 ms. A picker page of about
100 cells is still about 35 ms, over the UI thread's budget
(`ENGINEERING.md` section 3, "Performance"). These tasks take the rest, in
order.

Rules for every task here:

1. **Measure before and after**, as `ENGINEERING.md` section 3,
   "Performance" says. To time pure code, write a throwaway `#[ignore]`
   test, run it with `-- --ignored --nocapture`, and delete it before you
   commit. The real
   Fluent set is `%TEMP%\plinth-dev\icons\fluent-r1.json` once a
   `dev.ps1` run has downloaded it; parse it with
   `serde_json::from_slice::<IconSet>`.
2. **Same results.** A faster path returns what the slow one did, in the same
   order; the existing tests are the spec, and none is deleted or loosened.
3. **The picker's Win32 code is `unsafe`.** B47 and B48 change
   `win32/icon_picker.rs` but no `unsafe` block's reasoning. Keep every
   `with_state` borrow as short as it is now (no Win32 call inside one), and
   keep each `// SAFETY:` comment true. A senior reviews B47 and B48.

- [ ] **B49. Measure the pickers on screen and decide (no code).**
  **[needs human]** After: B45-B48.
  - With `./scripts/dev.ps1 -Release -Verbosity 1`: open the icon picker,
    scroll to the end, search "a", "ar", "arrow", and clear. Then open New
    shortcut ▸ installed apps, search "mi" and clear. Record the times from
    each of B45's lines here, with the date and the machine (CPU, display
    scale).
  - If the icon picker's first page of draws, or any search, is over the
    budget, B50 is ready; if neither is, delete B50 with the numbers as the
    reason. Separately, if the app picker's fill is over the budget, add a
    seniors-only task for a virtual (`LVS_OWNERDATA`) app list, which must
    keep its check boxes working.

- [ ] **B50. Draw the picker's icons off the UI thread (platform; thread).**
  **Seniors only.** After: B49, and only if it says so.
  - Design, then bring it to the maintainer. The outline: cells show no image
    until theirs is drawn; `LVN_ODCACHEHINT` names the rows coming into view;
    a worker thread, which gets its own `Rasterizer` because B44's is
    per thread, draws them and posts each finished `Icon` to the picker
    window; the window adds it to the image list and redraws that row. A
    search or a set switch bumps a generation, and the worker drops work for
    an older one, as `icon_queue.rs` drops paths scrolled out of view. The
    window may close with work in flight: the worker must never post to a
    destroyed window's state (`ENGINEERING.md` section 6, "Window state",
    and "Never wait on something only you can complete").
  - Tests for the pure parts: the request queue and the generation rule.
  - **[needs human]** check: B48's, and a fast scroll from the top to the end
    of the grid never stalls.

### Tabbed lens performance (D33, D45)

- [ ] **B58. Reuse the visible page across input and painting (app, core).**
  Code inspection found a full-size reverse index in
  `FilterProjection::from_indices` even for a short page. No latency
  measurement accompanied the review.
  - [ ] **B58a. Measure repeated work (senior).** Trace `update_hover`
    through `surface_item_at`, `view_layout` and `space_page_info`. Include
    the page clamp, tab strip and scene in `refresh_space`. Use the ignored
    large-lens test in `app/lens.rs` as a fixture. Compare a fixed viewport
    with tabs off, fit pagination and group pagination, with and without a
    query. Vary the list from a small folder to 50,000 items. Separate a
    first build from repeated pointer moves and wheel events on one page.
    Record builds per event, allocation sizes and release timings against
    `ENGINEERING.md` section 3 in the commit body. If steady input already
    does bounded work within budget, retire B58b with that evidence.
  - [ ] **B58b. Share page calculations (senior).** After B58a confirms
    repeated full-list work or a budget miss. Follow
    `GroupingKey` in `app/view/cache.rs` for a reusable result. Reuse the
    projection for unchanged input and let callers needing only a count
    avoid building labels and indices. Test reuse and invalidation on
    item revision, query, grouping or fold, page, geometry, view and DPI
    changes. Forget deleted spaces. Compare visible ids, hit targets and
    keyboard order to the uncached calculation. Repeat B58a and record
    before and after numbers. Keep timing assertions out of CI.

## L. Adding items to spaces (ROADMAP F-50, F-53..F-55)

Everything except L1 has landed (L2-L7 archived). Every way of adding a
shortcut must end in `App::create_shortcuts` (`app/files/shortcuts.rs`, with
`ShortcutSource { Shell, File, Custom }`), which the menus reach through
`App::add_shortcuts` and drops through `App::add_to_space`; never add a
second shortcut writer. The drop side is `win32/drop_target.rs`
(`drag_kind`, `shell_items`, `log_formats`) and `win32/drop_plan.rs`
(`DragKind`, `DropPlan`, `drop_plan`).

- [ ] **L1. Record what each drag source offers.** **[needs human]**
  - Windows 11 observations (2026-12-16). Start → All apps and ordinary
    Explorer files worked. Calculator created a `.lnk`. Start Pinned and
    taskbar pins could not start a drag in this setup. The formats, allowed
    effects and cursors still need a logged run.
  - The log line has landed (`fix: log every drag a space sees (L1)`).
  - Findings so far (maintainer, 2026-10-14, before the log line): a Start
    app (Element) showed the "Move" cursor, so Start offered `MOVE`, and its
    `CF_HDROP` held the app's AppUserModelID
    (`com.squirrel.element-desktop.Element`), not a path; other Start apps
    showed no "Link" cursor, so the effects vary by item. L2 was amended for
    this and has landed.
  - Check (maintainer): with Plinth **not elevated** (UIPI silently blocks
    drops from Start or Explorer into an elevated window), run
    `./scripts/dev.ps1 -Verbosity 1` and drag onto a space: an app from
    Start's "Pinned" grid, one from "All apps", a Store app (for example
    Calculator), a taskbar-pinned app, and a plain file from Explorer. Record
    per source the allowed effects, the formats, the cursor, and the result,
    here (replace this bullet).
  - Done when: the findings are recorded.

## C. Features (ROADMAP M2, M3, M5-M7)

### Watch stored files (M2, F-105, D3)

- [ ] **C60a (junior, app). Select the stored items to refresh.**
  In `app/facts.rs` factor the selection in `fact_requests` so the startup
  path can still request every normal item and a caller can request just
  items owned by `ItemStore::contains`. Use the existing item ids and
  paths. Test a mixed space, another space sharing the same store, a
  sibling directory with a similar name, an empty space and a lens.
  Keep startup behavior unchanged. No IO in the selection.
- [ ] **C60b (senior, platform and app). Watch the managed directory.**
  After C60a. Trace `WatchKey` in `input.rs`, `App::desired_watches`,
  `sync_watches` and `win32/folder_watch/`. Give the managed directory
  its own watch identity. Only that identity may watch the exact store
  root, with no lens builder or subtree listing. Preserve the handle-based
  checks for lenses and junctions in `folder.rs`. Route settled changes
  through `Event::FolderChanged` to C60a's reads on the fact worker.
  Transport the original path with each id in `FactBatch` and reject
  stale results before any removal. Never treat an unavailable directory
  as proof of deletion.
  Test a missing directory created later, burst coalescing, retry and
  shutdown with the worker fixtures. Check a lens still cannot follow
  a junction into storage. No polling, file moves or adoption of new files.
- [ ] **C60c (senior, app). Reconcile a late store refresh.** After C60b.
  Exercise `apply_item_facts`, `remove_gone` and icon invalidation with
  delayed worker results. Verify C60b rejects results after rename,
  move or Undo. Keep unreadable
  items and prune only confirmed missing files. Test new shortcut targets,
  an open undo entry and a refresh during Settings preview. Assert repaint,
  tray and save effects. **[needs human]** In isolated storage change a
  test shortcut in Explorer and verify its icon and target refresh. Verify
  the same behavior with takeover off. Use only disposable test items.

### Assisted desktop organization (M7, F-103, D54, D56)

These tasks cover a single reviewed operation. Keep incoming rules (C29)
and shared-device cleanup separate. C61b–C61f wait for C61a.

- [ ] **C61a (maintainer, needs decision). Settle the cleanup scope.**
  **[needs decision]** Record in D54 which items count toward the offer,
  which can move, and how to handle an existing destination lens. Cover
  public, hidden, virtual, already grouped and redirected items. Decide
  the manual entry point and when to show the offer within welcome.
  Add concrete examples to the tasks below before handing them off.
- [ ] **C61b (junior, core). Produce a review plan.** After C61a and C29b.
  Reuse the matcher with supplied desktop entries and destination paths.
  Group proposed paths by destination and keep the original path for
  confirmation. Test pictures, documents, unmatched files, duplicates,
  exclusions and existing lenses. No disk access or side effects.
- [ ] **C61c (junior, platform). Resolve cleanup destinations.** After
  C61a. Follow `downloads_directory` and `known_folder` in
  `win32/desktop_items.rs`. Resolve known folders without creating them.
  Test redirected paths, unavailable destinations and a missing subfolder
  with supplied results. Never guess a path from the user's name.
  Exercise the public entry points in the tests without writing user files.
- [ ] **C61d (senior, app and platform). Build read-only review.** After
  C61b and C61c. Keep selection in the app and render it with the native
  dialog controls. Show source, full destination, file selection and
  optional lens per group. Test deselection, empty plans, close and Cancel.
  All leave the filesystem, layout and rules unchanged. Wire the manual
  entry as a preview with Close as its only action until C61e.
- [ ] **C61e (senior, app). Execute and undo confirmed selections.**
  After C61d and C27c. Add explicit confirmation to manual review.
  Use the snapshot path, no-replace moves and
  `app/undo/files.rs`. Stop before any change if the snapshot fails.
  Recheck sources and destinations, skip conflicts and report failures.
  Record successful moves and newly created lenses in one Undo entry.
  Test cancellation, a collision after preview, partial success, failure
  creating a lens and a blocked return path. Use scratch files only.
- [ ] **C61f (app, needs human). Connect welcome and manual cleanup.**
  After C61e. Reuse manual review from welcome. In `bootstrap.rs`
  use the missing-profile decision, independent of saved space count.
  Test first launch with 10 and 11 eligible items, decline by default,
  dismissal, restart, upgrade and manual use below the threshold.
  **[needs human]** Verify D54's mixed-file scenario in the M7 checklist
  on a disposable desktop. Add the reviewed workflow to the README.

- [ ] **C6. More item presets (F-48).** Design in `ROADMAP.md` D47. Scope decided
  by the maintainer, 2026-10-29 & 2026-12-07: sharing is C10's theme files, so
  C6 has no file format of its own.
  - Keep `Preset` inside `Theme` (so `SpaceLook` inherits it per space). Add
    built-in `Compact` and `Spacious` variants after `MatchExplorer` and
    `Custom` that supply icon/spacing/padding values and grey those fields
    (like `MatchExplorer`), seeding `Custom` from the active preset's values
    when switching to `Custom`. Keep `Preset` forward-compatible
    (`#[serde(default)]`).
  - It grows with the remaining Explorer item settings (hidden/protected files
    once F-22 exists).

### Draw a space on the desktop (ROADMAP F-69, D27)

A right-drag lasso on the desktop, then "New space here" or "New lens here…"
at the drawn rectangle. D27 holds the rules; read it first. Nothing here is
scheduled yet (ROADMAP M3 item 6), and C14-C16 wait for C13: D27 wants the
Explorer-desktop menu and icon-detection spike settled before any of the code
lands.

- **C13. Spike Explorer's desktop menu and icon read for the lasso (senior,
  design).** The hook architecture is settled in `ROADMAP.md` D27 (amended
  2026-12-07): when takeover is off and Quick-hide double-click (`F-10`) or
  desktop lasso (`F-69`) is enabled, one shared `WH_MOUSE_LL` hook on
  `win32/hook_thread.rs` observes desktop mouse input without swallowing or
  delaying events (auto-reinstalled if dropped). Spike and propose to the
  maintainer the remaining Explorer-side details:
  - *The menu.* Explorer's desktop menu shows Plinth's registry verbs
    (`desktop_verbs` in `app/visibility.rs`), which have fixed labels and no
    lens entry, and each re-launches Plinth with a flag (`--new-space`)
    that signals the running copy. Say how "New space here", "New lens
    here…", and "New space with these N items" reach that menu, or what
    stands in for them, how the rectangle gets from the hook to the copy
    that creates the space, and for how long after the drag it still counts.
  - *The icons inside.* Say how Plinth learns which of Explorer's icons
    the lasso held, for the count and for the move.
  - *Safety.* The hook must never swallow or delay a mouse event, and must
    do nothing while takeover is on (C15 covers that desktop).
  - Done when: the maintainer approves the Explorer menu + icon proposal, D27
    is amended with it, and C16 below is rewritten as ready tasks.

- [ ] **C14. The rectangle of a drawn space (pure; core).** After: C13.
  - Add one pure function beside `drop_space_origin` in
    `plinth-core/src/placement.rs`. It takes the drawn rectangle, the
    monitor's work area, `snap`, whether `fit_to_grid` is on, and the new
    space's `ViewMetrics` and chrome height, and returns the space's rect by
    D27's "The rectangle" rule.
  - A lasso can be drawn in any direction, so normalize the rectangle first.
    Snap with `snap_rect`; fit whole cells with `ViewMetrics::fit_rect`, and
    take the smallest size from `ViewMetrics::min_size`, both as a resize
    does (`app/pointer/`), so a drawn space and a resized one agree.
  - Tests: a lasso drawn up and to the left; one smaller than the minimum;
    one that crosses the work area's edge; `fit_to_grid` on and off; a view
    whose rows fill the width (Details), where only the height fits.
  - Done when: the gates pass with the new tests. No caller yet.

- [ ] **C15. The lasso on the taken-over desktop (app).** After: C13, C14.
  - A right-button drag from an empty spot of the layer starts the same
    `Drag::Marquee` a left drag does there (`app/pointer/mod.rs`,
    `Surface::Desktop`) and selects the loose icons it covers. A right
    press on an item, or a right click that never becomes a drag, behaves
    as today.
  - On release, `show_desktop_menu` (`app/menus.rs`) is given the drawn
    rectangle. Its first entries become "New space here" and "New lens
    here…", plus "New space with these N items" when the lasso selected
    loose icons; the rest of the menu, Explorer's part included, is
    unchanged. Each is a `MenuId` with its row in the menu tables, by the
    recipe for a menu entry.
  - "Here" skips `new_space_spot`: the rect comes from C14, on the monitor
    that holds most of the lasso, and goes to `open_new_space` or, for a
    lens, the `Command::CreateLens` that `create_lens` builds. "With these
    N items" then moves the selected loose icons in by the path a loose
    item dropped on a space takes (ROADMAP D7), inside the same undo entry.
  - Tests: the menu's entries with and without a lasso and with and without
    icons in it; undo of each new entry puts the desktop back, icons
    included.
  - `CHANGELOG.md` gets its line when C16 lands too (D27: both desktops).
  - **[needs human]** Add a section V row: with takeover on, right-drag on
    the desktop, in each direction and across a monitor edge, with the snap
    setting on and off; each entry; Ctrl+Z after each; a plain right click
    still shows the old menu and places a new space by D10.

- **C16. The lasso on Explorer's desktop (platform, app).** After: C13,
  C14. Still to design: C13 rewrites this entry as ready tasks. It ends
  F-69: the ROADMAP section 7 row, `CONTEXT.md`, and the `CHANGELOG.md` line
  for the whole feature land with its last task.

### Multi-monitor & display-topology resilience (ROADMAP M6, F-19, D38)

- [ ] **C26. Monitor assignment and display-topology resilience (core,
  platform, app).** Design in `ROADMAP.md` D38.
  - [ ] **C26b (junior, core).** Add pure monitor descriptor types
    (`MonitorId`, `MonitorInfo`), `#[serde(default)]` monitor-affinity and
    logical 96-DPI work-area-relative home-rect fields on `Space`,
    `Command::SetSpaceMonitor` and `Command::ApplyMonitorTopology` (by the
    `Command` recipe with `touched_by`), and pure topology-reconciliation math
    in `plinth-core/src/placement.rs` (clamp to work area, DPI rescale
    without cumulative rounding drift, park on disconnect in session state
    without overwriting home coordinates, restore on reconnect). Unit tests
    covering monitor add, remove, rearrange, primary swap, and mixed-DPI
    (100 % / 125 % / 150 %) round-trips.
  - [ ] **C26c (senior, platform).** After: C26b. Move monitor enumeration
    out of `win32/debug_info.rs` into a shared `win32/monitors.rs` carrying
    `QueryDisplayConfig` target/EDID IDs with `MONITORINFOEXW` device-name and
    geometry fallback. Listen for `WM_DISPLAYCHANGE` (and power-resume
    follow-up after `I9b`) in `win32/controller.rs`, debounced so multi-monitor
    wake bursts emit a single `Event::DisplayTopologyChanged`. Resize and
    re-anchor the takeover desktop layer (`virtual_desktop_rect()`) cleanly on
    topology changes.
  - [ ] **C26d (senior, app).** After: C26c. Handle
    `Event::DisplayTopologyChanged` in `App`: run the reconciliation
    command, re-apply window rects, DPI scaling (`relayout_all` /
    `restyle_all`), and shadows without polluting undo or overwriting saved
    home coordinates, resync the takeover layer when active, add a "Monitor"
    assignment control in Settings / space menu and a debug simulator
    action. Update `CONTEXT.md`, `README.md`, `ROADMAP.md` section 7, and
    `CHANGELOG.md`. **[needs human]** check: on a mixed-DPI multi-monitor
    setup (e.g. 100 % + 150 %), unplug/replug a monitor, change primary
    monitor, rearrange monitors in Display Settings, and sleep/wake with
    takeover off and on; spaces stay crisp, never drift or scatter, return
    to their home monitor on reconnect, and the takeover layer covers the
    exact virtual screen.

### Snapshots (ROADMAP M6, F-20, D39)

Prerequisite for Pages (`C28`) and bulk-operation safety (`C29`).

- [ ] **C27. Layout and store snapshots (core, config, app).** Design in
  `ROADMAP.md` D39.
  - [ ] **C27b (junior, core, config).** After: N3. Implement
    `.plinth-snapshot.toml` serialization (using `PackHeader` from `N3`,
    full layout, and managed-store manifest with no binary file copies),
    manifest diffing/validation, rolling retention (last 10 automatic
    snapshots), and untrusted-file clamping/size limits in `plinth-config`
    (following N-section pack safety rules), with round-trip and hostile-file
    tests.
  - [ ] **C27c (senior, app).** After: C27b. Wire export, import,
    non-destructive restore (never deleting or overwriting user files, and
    reporting any missing stored items), and automatic pre-bulk-op snapshot
    creation in `App`, tray/Settings entries, `CONTEXT.md`, `README.md`,
    `ROADMAP.md` section 7, and `CHANGELOG.md`. **[needs human]** check:
    export a snapshot, move/delete/create spaces, restore the snapshot, and
    verify layout and store manifest return cleanly with no lost or
    overwritten files.

### Pages / multi-page desktop layouts (ROADMAP M6, F-12, D40)

- [ ] **C28. Multi-page desktop layouts (core, config, app, platform).** Design
  in `ROADMAP.md` D40.
  - [ ] **C28b (junior, core, config).** After: C26b, C27b. Add per-monitor
    named `Page` / `PageId` model on `Desktop` and per-space `"Pin to all
    pages"` flag (`#[serde(default)]`, so existing configs load as one default
    page with zero visible change and stored items remain in the single shared
    store), plus `Command` variants (`CreatePage`, `RenamePage`, `DeletePage`,
    `SwitchPage`, `MoveSpaceToPage`, `SetSpacePinned`) following the `Command`
    recipe with `touched_by` and full unit tests.
  - [ ] **C28c (junior, app).** After: C28b. Wire tray and space menu page
    entries (menu recipe), `HOTKEY_BINDINGS` rows for next/previous page
    (global-hotkey recipe), and Settings page management; unit tests for
    switching, pinned spaces, undo, and deleting the active page.
  - [ ] **C28d (senior, platform, app).** After: C28c. Build the
    data-driven page switcher UI (following `win32/zoom_bar.rs` /
    `render/zoom_bar.rs` patterns), wire optional empty-desktop swipe/tilt
    input without conflicting with scrolling or marquee drags, perform instant
    or `D12` Fly/Fade animated per-monitor space visibility swaps, and update
    `CONTEXT.md`, `README.md`, `ROADMAP.md` section 7, and `CHANGELOG.md`.
    **[needs human]** check: create Work and Gaming pages on a multi-monitor
    setup, pin one space across pages, switch via switcher, hotkey, and
    gesture, move a space between pages, restart, and verify instant
    reversible switching with no file duplication.

### Event-driven auto-consolidate rules (ROADMAP M7, F-21, D41)

- [ ] **C29. Auto-consolidate rules for incoming desktop icons (core, config,
  app, platform).** Design in `ROADMAP.md` D41.
  - [ ] **C29b (junior, core, config).** Add pure `ConsolidateRule`,
    `RuleCondition` (extension, wildcard glob using `wildcard::matches` — no
    regex crate, creation/age), `RuleAction` (target space/lens, create new
    space, ignore), and `evaluate_rules(rules, entry, now) ->
    Option<RuleAction>` (first-match-wins) in `plinth-core`, plus
    `#[serde(default)]` `WindowSettings` storage with list caps, clamping, and
    hostile-config unit tests.
  - [ ] **C29c (junior, app).** After: C29b. Add the Settings Rules page
    (enable toggle, ordered rule list, add/edit/reorder/delete, "Run rules
    now" button) and pure target-resolution tests (e.g., a rule targeting a
    deleted space skips safely without error).
  - [ ] **C29d (senior, platform, app).** After: C29c, C27c. Extend
    `App::sync_watches` (`app/lens.rs`) so `WatchKey::Desktop` runs through
    the existing `ReadDirectoryChangesW` watcher (`win32/folder_watch/`)
    whenever rules are enabled, even with takeover off. Track a
    known-desktop baseline so startup does not sweep existing desktop icons
    unless "Run rules now" is clicked (which takes an automatic `F-20`
    snapshot first). Route newly arrived settled files by `D41`: move real
    files into a target lens's folder, move `.lnk` files into the store for a
    normal space, and create `.lnk` shortcuts for non-`.lnk` files targeting a
    normal space without deleting originals; skip `.tmp`/`.crdownload`/`.part`,
    locked files, and recently returned paths; record undo and show
    `SpaceScene::notice`. Update `CONTEXT.md`, `README.md`, `ROADMAP.md`
    section 7, and `CHANGELOG.md`. **[needs human]** check: with takeover off
    and with takeover on, create/save files matching extension, glob, and date
    rules on the desktop; each routes to its target lens or space within a
    moment, partial downloads wait until renamed/finished, dragging an item
    back out or deleting a space is not immediately undone by rules, and "Run
    rules now" creates a snapshot and consolidates existing matches safely.

### OneDrive status parity in lenses (ROADMAP M4, F-73, D49)

Follow-ups to C18 from the 2026-12-04 on-screen check, matching Explorer's
OneDrive status cues for shared items (`P56` and `C31` are built and awaiting
on-screen checks in section V).

- [ ] **C32. OneDrive Shared status icon in lenses (Deferred 2026-12-07,
  D49; core, platform, app, render).**
  - Deferred after the 2026-12-04 Windows 11 / OneDrive spike showed no
    documented Win32 Shell or Cloud Files API exposes OneDrive sharing state
    to unpackaged callers. Revisit when Windows or OneDrive exposes it; `C32b`
    and `C32c` stay paused until then:
  - [ ] **C32b (junior, core, app).** When resumed: add an orthogonal sharing
    field (`#[serde(default)]`) to `ItemFacts`, `FolderEntry`, `Item`, and
    `ItemVisual`, thread it through `LensBuilder` (`lens_build.rs`),
    `SpaceScene` (`scene/mod.rs`), status tooltips (`app/info_tip.rs`), and
    `sort.rs` / `grouping.rs`. Unit tests for serde backward compatibility,
    scene propagation, and tooltip formatting.
  - [ ] **C32c (senior, platform, render).** After: C32b. Implement the
    off-UI-thread sharing-status reader in `plinth-platform` (verifying
    zero placeholder hydration and recording 50,000-entry timing in the
    commit body), draw the Shared glyph beside the availability glyph in
    `render/d2d/item.rs` (Details Status column and non-Details views), and
    update `CONTEXT.md`, `README.md`, `ROADMAP.md` section 7, and
    `CHANGELOG.md`.
    - **[needs human]** check: in a OneDrive lens holding shared and unshared
      files and folders (across online-only, available, and always-available
      states) beside Explorer at 100 % and 150 %, light and dark, verify the
      Shared person icon appears beside the availability icon on shared items
      only, tooltips match Explorer, sharing/unsharing updates after refresh,
      and reading status downloads no placeholders.

### Parity with comparable tools' latest release (ROADMAP F-74..F-82)

Gaps found by a review on 2026-12-06, against comparable tools' release of
2026-11-18, plus graduated Section 8 features (`C46`–`C56`). Merging spaces
into one tabbed container (ROADMAP M6 item 6) is J9-J14.

- [ ] **C33. Select and move several spaces (ROADMAP F-74, D42; core, app).**
  Design in `ROADMAP.md` D42.
  - [ ] **C33b (junior, core, app).** Add `Command::MoveSpaces { ids, delta }`
    (refusing locked spaces, clamping the group's union rect to the work area,
    one undo entry) with `touched_by` and outcome tests; track multi-space
    selection (`Ctrl+click` on title bars everywhere, plus marquee enclosing
    whole spaces on the taken-over desktop only) and render a steady accent
    outline in `SpaceScene`.
  - [ ] **C33c (senior, app, platform).** After: C33b. Wire multi-space drag
    movement (sharing `F-35` snapping and `F-66` measuring guides) and apply
    space-menu Lock, Fold, and Delete across the whole selection. Update
    `CONTEXT.md`, `README.md`, `ROADMAP.md` section 7, and `CHANGELOG.md`.
    **[needs human]** check: Ctrl+click multiple space title bars (and marquee
    select on the taken-over desktop), drag them together, test snapping and
    work-area clamping, Lock/Fold/Delete the selection, and Ctrl+Z.

- [ ] **C34. Lens breadcrumbs (ROADMAP F-75, D43; app, platform).** Design in
  `ROADMAP.md` D43 (`C34a` is done).
  - [ ] **C34c (senior, platform, app).** Compute per-segment breadcrumb hit
    rects from the painter's DirectWrite cluster metrics (mapping truncated
    leading `…` to the lens root folder), show underline + hand cursor on
    hover, and jump to the clicked ancestor folder on click. Unit tests for
    segment mapping and truncation.
  - [ ] **C34d (senior, app, platform).** After: C34c. Make breadcrumb
    segments drop targets that move or copy dropped items into that ancestor
    folder via `Ui::transfer_files`. Update `CONTEXT.md`, `README.md`,
    `ROADMAP.md` section 7, and `CHANGELOG.md`. **[needs human]** check:
    browse 2–3 levels deep in a lens, hover and click breadcrumb segments
    and leading `…` at 100 % and 150 %, and drag a file onto an ancestor
    segment.

- [ ] **C36. Quick-hide and auto-hide (ROADMAP F-10, F-11, F-77, D35; core,
  config, app, platform).** Design in `ROADMAP.md` D35 and D27. Quick-hide
  from the tray and a hotkey (`C36c`) is built (on-screen check in section V).
  - [ ] **C36e (senior, platform, app).** Double-clicking an
    empty spot of the desktop toggles Quick-hide: the taken-over layer
    handles it, and with takeover off the shared `WH_MOUSE_LL` hook on
    `win32/hook_thread.rs` detects it without swallowing input (D27). Update
    `CONTEXT.md` and `README.md`. **[needs human]** check: double-click empty
    desktop with takeover off and on, and a double-click on an icon or a
    space still opens it.
  - [ ] **C36d (senior, app, platform).** Add optional
    auto-hide after idle (`F-11`) in `WindowSettings` and Settings, reusing
    Quick-hide's hide/reveal path with idle timer reset on desktop/space
    activity.

- [ ] **C39. Icon tint (ROADMAP F-80, D37; core, platform, render).** Design in
  `ROADMAP.md` D37.
  - [ ] **C39b (junior, core, app).** Add `IconTint` (`Off`, `Color`,
    `FromWallpaper` + strength) to `Theme` (inherited via `SpaceLook`),
    Settings controls, scene propagation, and serde clamping/round-trip tests.
  - [ ] **C39c (senior, platform, render).** After: C39b. Generate and
    cache tinted bitmaps for item icons only (leaving thumbnails, space title
    icons, and the desktop layer untinted) inside `IconCache` within its LRU
    bound so every render target draws identically (reusing `C38`'s shared
    wallpaper sampler in `win32/wallpaper.rs`). Update `CONTEXT.md`, `README.md`,
    `ROADMAP.md` section 7, and `CHANGELOG.md`. **[needs human]** check: test
    solid and wallpaper-derived icon tint at multiple strengths, confirming
    thumbnails and desktop layer stay untinted.

- [ ] **C40. Single-click to open (ROADMAP F-81, D44; config, platform, app).**
  Design in `ROADMAP.md` D44.
  - [ ] **C40b (junior, config, platform, app).** Add `OpenClickMode`
    (`Automatic`, `SingleClick`, `DoubleClick`) to `WindowSettings`, read
    Explorer's `"Single-click to open an item"` via `SHGetSetSettings` beside
    `win32/display_settings.rs`, wire Settings control, and unit-test
    resolution and config clamping.
  - [ ] **C40c (senior, app, render).** After: C40b. Implement hover-select
    after system hover delay, underlined hovered item labels, single-click
    launch (preserving drag-past-threshold, marquee, Ctrl/Shift selection, and
    rename), and desktop-layer parity. Update `CONTEXT.md`, `README.md`,
    `ROADMAP.md` section 7, and `CHANGELOG.md`. **[needs human]** check: test
    Automatic (toggling Explorer's Folder Options), Single-click, and
    Double-click on spaces and the desktop layer.

- [ ] **C41. ARM64 builds (ROADMAP F-82, D6; release, maintainer).** Design in
  `ROADMAP.md` D6.
  - [ ] **C41b (senior, config, update).** Update `plinth-update` and
    release feed metadata to support architecture-keyed feeds
    (`windows-x86_64`, `windows-aarch64`) and verify any x64 assumptions in
    watchdog and packaging scripts (`packaging/nsis/installer.nsi`).
  - [ ] **C41c (senior, ci, release).** After: C41b. Add
    `aarch64-pc-windows-msvc` to `rust-toolchain.toml`, add ARM64 cross-build
    checks in `.github/workflows/ci.yml`, and publish separate x64 and ARM64
    installers, portable zips, and feeds in `.github/workflows/release.yml`.
    Update `RELEASING.md`, `ROADMAP.md` section 7, and `CHANGELOG.md`.

### Graduated Section 8 ideas (ROADMAP F-87..F-97, D6, D32, D37, D40)

- [ ] **C46. Find anything global search pop-up (ROADMAP F-87; app, platform).**
  From idea Y1. Add a `HOTKEY_BINDINGS` row and a never-activated pop-up (like
  `zoom_bar.rs`) using `SearchIndex` across all spaces and lenses (`Enter`
  opens the chosen item; `Shift+Enter` scrolls its space to it and selects it).
  **[needs human]** check: invoke via hotkey over apps, filter across spaces
  and lenses, test `Enter` and `Shift+Enter`.

- [ ] **C47. What's new in a lens (ROADMAP F-88; app, render).** From idea Y3.
  Track newly arrived paths per lens in session state since last viewed, draw a
  fading new-item dot in `SpaceScene` / `render/d2d/`, and show `"N new"` on
  folded lens titles. **[needs human]** check: drop a file into a lens's
  folder while folded and unfolded.

- [ ] **C48. Step aside while presenting (ROADMAP F-89; platform, app).** From
  idea Y5. Add a `WindowSettings` toggle and check
  `SHQueryUserNotificationState` / full-screen state in `app/visibility.rs` to
  hide spaces with Startup Out and restore with Startup In when done.
  **[needs human]** check: start a full-screen presentation or game and verify
  spaces hide and return cleanly.

- [ ] **C49. Light and dark theme-file pairs (ROADMAP F-90; config, app).**
  After: C10c, N3. From idea Y6. Allow a scope to name light and dark theme
  files and switch automatically on `Event::SystemThemeChanged`.

- [ ] **C50. Tint from the wallpaper (ROADMAP F-91, D37; core, platform, app).**
  After: C38b. From idea Y7. Add a `"From the wallpaper"` space tint source
  reusing `C38`'s `IDesktopWallpaper` sampler to compute a softened average
  wallpaper color under each space. **[needs human]** check: move a space
  across contrasting wallpaper regions and verify tint adapts.

- [ ] **C51. Undo history submenu (ROADMAP F-92; app).** From idea Y9. Add an
  `"Undo ▸"` submenu in the tray and space menus listing recent labelled
  `UndoStack` entries so choosing one undoes back to it one step at a time
  (stopping on stale entries as undo does).

- [ ] **C52. Portable mode (ROADMAP F-93; config, app).** From idea Y10. When
  a `plinth.portable` marker sits beside the executable, store config,
  data/storage, and themes locally beside it and skip Run-key, desktop-verb,
  and registry writes.

- [ ] **C53. Spaces per Windows Virtual Desktop (ROADMAP F-94, D40; platform,
  app).** From idea Y11. First run a spike verifying `IVirtualDesktopManager`
  (`IsWindowOnCurrentVirtualDesktop`, `MoveWindowToDesktop`) works on
  Plinth's never-activated tool windows; if viable, wire per-space
  `"All virtual desktops vs. one"` independently of `F-12` Pages.

- [ ] **C54. Shake to tidy (ROADMAP F-96; app).** From idea Y13. Detect a
  title-bar drag shake gesture in `app/pointer/` with a pure test and trigger
  `arrange_space` as one undo entry. **[needs human]** check: shake a space
  by its title bar and undo with Ctrl+Z.

- [ ] **C56. Opt-in Win+Space for Peek (ROADMAP F-13, D32; config, platform,
  app).** From idea Y17. Add an off-by-default `"Use Win+Space for Peek"`
  toggle in Settings (with a note warning that it overrides Windows' input
  switcher) and catch `Win+Space` in `win32/keyboard.rs` when enabled.

### Workplace (ROADMAP M10)

Read M10 and `ROADMAP.md` D48 / D6 first. C43 and C44 wait for the tasks they
name.

- [ ] **C42. Policies (ROADMAP F-83, D48; config, platform, app, packaging).**
  Design in `ROADMAP.md` D48.
  - [ ] **C42b (junior, config, platform).** Add pure `Policy` overlay in
    `plinth-config` applied over `WindowSettings` after load without writing
    to user config, read `HKLM\SOFTWARE\Policies\Plinth` (winning over
    `HKCU`) in `plinth-platform`, reload on policy-change notifications, and
    enforce locked spaces at `Command`.
  - [ ] **C42c (senior, app, packaging).** After: C42b. Grey policy-locked
    Settings rows with `"Set by your organization"`, author ADMX and ADML
    templates in `packaging/policy/`, and add a guard test ensuring every read
    policy has an ADMX entry. Update `CONTEXT.md`, `ROADMAP.md` section 7, and
    `CHANGELOG.md`.

- [ ] **C43. Layout templates (ROADMAP F-84, D48; config, app).** After: C27b,
  N3, N5b, C42b. Design in `ROADMAP.md` D48.
  - [ ] **C43b (junior, config).** Add `.plinth-layout.toml` pack loading
    via `N3` sharing `C27`'s layout schema (without store manifest),
    known-folder token expansion (`{Documents}`, `{Downloads}`, `{OneDrive}`,
    `%USERPROFILE%`), `Locked`/`Flexible`/`Unlocked` modes, and untrusted-file
    / hostile-input tests.
  - [ ] **C43c (senior, app, platform).** After: C43b. Apply templates on
    first run / start / revision change, support UNC read-only paths with
    last-good cached fallback, enforce `Locked`/`Flexible`/`Unlocked` space
    rules, and wire `apply-layout` and `export-layout` verbs (`N5`). Update
    `CONTEXT.md`, `ROADMAP.md` section 7, and `CHANGELOG.md`.

- [ ] **C44. Shared-device cleanup (ROADMAP F-85, D48; core, app).** After:
  C29b, C27b, N5b, C42b. Design in `ROADMAP.md` D48.
  - [ ] **C44b (junior, core, config).** Add cleanup triggers (logon/start,
    item age > N days, `clean-desktop` verb), archive-folder / space /
    policy-gated Recycle Bin routing (never permanent delete), and dry-run
    report model with unit tests.
  - [ ] **C44c (senior, app).** After: C44b. Wire cleanup execution with
    automatic `C27` pre-run snapshot, single undo entry, per-file log lines,
    and `clean-desktop` verb (`N5`). Update `CONTEXT.md`, `ROADMAP.md` section
    7, and `CHANGELOG.md`.

- [ ] **C45. Managed install and the deployment guide (ROADMAP F-86, D6;
  packaging, docs).** Design in `ROADMAP.md` D6.
  - [ ] **C45b (senior, packaging, update).** Add a WiX MSI target via
    `cargo-packager` for machine-wide silent deployment alongside the per-user
    NSIS installer (preserving D6's install-root vs. user-data separation,
    all-users startup entry, silent switches/exit codes, and auto-disabling
    in-app self-update when the install root is read-only to standard users).
  - [ ] **C45c (junior, docs).** After: C45b, C42c, C43c, C44c. Write
    `docs/DEPLOYMENT.md` for administrators covering Intune Win32/MSI
    deployment, Group Policy/ADMX (`C42`), layout templates (`C43`), and
    shared-device cleanup (`C44`). Update `ROADMAP.md` section 7 and
    `CHANGELOG.md`.

## N. Packs and automation (extensions)

How people extend Plinth without forking it (review, 2026-11-03). There are
three tiers, safest first:

1. **Packs:** files of data the app loads, checks, and clamps. Themes (C10)
   are the first; icon sets already work this way (the recipe "an icon set"). Colour schemes
   (N4) and animation effects (T40) are next.
2. **Verbs:** commands a script hands to the running instance (R16, N5), for
   scripts, hotkey tools, and Explorer's "Send to".
3. **Code:** native code Plinth has to trust. In-process plugins are a
   non-goal (R16): a crashing plugin with takeover on breaks the user's desktop.
   New behaviour of this kind is built in, through the internal tables
   (`EFFECTS`, `VIEW_MODES`, and the `Paginate` J2 proposes).

The tasks below are ready to build from `ROADMAP.md` D46.

Rules for every N task:

1. **A pack is data.** It never holds code, scripts, shaders, a path Plinth
   runs, or a URL Plinth fetches. Images in packs wait for a decision.
2. **A pack file is untrusted.** Check its size before parsing, clamp every
   value, cap every string and list, ignore unknown keys, and load a newer
   `format` with a warning. An enum word this build does not know falls back
   to that field's default (P34). A value of the wrong type still fails the
   file, as N1's `wrong-type` reference pins (maintainer, 2026-11-04). Each
   kind gets a hostile-file test.
3. **Packs reach the network only through `plinth_update::fetch_signed`**,
   as icon sets do (the recipe "an icon set").
4. **A shared file must keep loading.** Once a format is shared, a renamed
   field breaks other people's files. N1's reference files must load forever,
   so never edit or delete one; add new ones when the format changes.
5. **A verb calls an existing `App` method.** It is never a second way to change
   the model. Use D46's existing `Verb` and `VERBS` in `input.rs`, parse
   through `Cli::verbs` and route through `App::on_verb`. For a settings
   change test both an open session and `apply_without_window`. Check
   that a fallback relaunch cannot repeat the action (D6).

- [ ] **N4. Colour schemes.** Approved option (a) in `ROADMAP.md` D46: a
  `ColorScheme` type in core holding only the colour fields (`tint`, `text`,
  `marquee_color`, `border_color`, `border_source`, and `use_accent`), with
  `Theme::colors()` and `Theme::with_colors(&ColorScheme)` turning
  `custom_colors` on when applied.
  - [ ] **N4a (junior, core).** `ColorScheme` with `#[serde(default)]`,
    `Theme::colors` and `with_colors`. Tests: a round trip through `Theme`, and
    applying a scheme leaves every other field unchanged.
  - [ ] **N4b (junior, config).** After N3. A `.plinth-colors.toml` kind
    through N3's loader, and reference files in N1's folder.
  - [ ] **N4c (app).** After C10c. "Save colours…" and "Load colours…" on the
    Colors page, built as C10c builds its buttons. Loading is a previewed edit
    that Cancel undoes. **[needs human]** check: save the colours of one space,
    load them on another with a different theme; only the colours change.
  - [ ] **N4d (junior, docs).** README: what a colour scheme is, and where the
    files go.

## G. Settings window polish (ROADMAP D26, F-68)

All three strands of D26 (fading highlight, cards, and long names) are built;
their remaining on-screen checks are in section V.

## T. Animations (ROADMAP D12, D13, F-33)

Read D12 first; it is the spec. T1 is a spike only a human can judge, and
T2-T11 do not wait for it: they animate today's windows, where the accent
blur steps on and off. T12 (done) moved spaces to composition, and T13
(done) made the blur follow every effect. One commit each, in order
(T1 can run alongside).

Two tables carry the design, so a new effect or kind is one row: the
effects (what each one uses) and the kinds (which effects and controls each
offers). The app turns them into a `Play` per window; the platform plays it
with pure frame math, one frame per display refresh
(`win32/frame_clock.rs`), and never calls back into the app per frame.
Paint code applies a frame without allocating; whatever an animation needs
(an offscreen bitmap, a mask) is made when it starts. The window side is
`win32/space_animation.rs`.

- [ ] **T1. Composition backdrop spike.** **[needs human]**
  - The example has landed (`feat: add the composition backdrop spike
    (T1)`); run it with `cargo run -p plinth-platform --example
    backdrop_spike`. It takes Ctrl+Alt+Shift+F, G, M, D, T, and Q, because
    a never-activated window gets no keys. Found while building it
    (Windows 11 build 26300): `CompositionMaskBrush` refuses a host
    backdrop brush as its source ("Unsupported source brush type"), so G
    sweeps with 80 strips of backdrop at graded opacities instead of a
    gradient mask. M sweeps the same edge the way T13 chose: an effect
    brush whose graph is D2D's AlphaMask, the backdrop its source and a
    linear gradient its mask. The compositor accepts that graph (no error
    at startup); whether it renders is part of the check below.
  - What it is: `crates/plinth-platform/examples/backdrop_spike.rs`, never shipped: a
    window styled as a space (`WS_POPUP`, `WS_EX_TOOLWINDOW |
    WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP`, `MA_NOACTIVATE`), with
    `DWMWA_USE_HOSTBACKDROPBRUSH` and a `Windows.UI.Composition` tree
    through `ICompositorDesktopInterop::CreateDesktopWindowTarget`: a
    sprite filled by `Compositor::CreateHostBackdropBrush`, a translucent
    tint sprite above it, and a 12 px rounded clip. Keys: F animates the
    root's opacity to 0 and back over 1 s; G masks the backdrop with an
    animated linear gradient (`CompositionMaskBrush`); D masks it with a
    noise surface drawn by Direct2D, its threshold stepped by a timer; T
    toggles topmost. Add the `windows` features it needs to
    `plinth-platform` only; `cargo deny check all` must still pass.
  - Findings so far (2026-10-18, maintainer, Windows 11 build 26300): the
    blur shows at once on a window that is never activated; the rounded
    clip is smooth; the window stays after Win+D; idle CPU reads 0.00 %.
    With "Transparency effects" off, the blur stays; so with the switch
    off at startup, spaces keep the accent blur (decided in D12, built in
    T12). The demos "never fully disappeared" and Dissolve "got stuck
    pixelated": the spike held the gone state for one frame only, and
    left the backdrop split into cells after Dissolve, whose seams look
    tiled (one more mark against strips and cells). Both are fixed (a hold
    at gone, and the strips come back after each demo), and the doc
    comment now says the tint stays in G, M, and D.
  - Still to check (maintainer): with the fixed spike, F, G, M, and D take
    the blur itself fully away and back, leaving the background sharp
    under the tint; M's edge is smooth, with no bands; Dissolve's cells
    show seams even at full. Energy Saver on, a 150 % monitor, and
    Windows 10. Beside an Acrylic space: how close are the two materials,
    and do they differ with "Transparency effects" off? Idle GPU.
  - Done when: the findings are recorded here (replace this bullet). If
    the blur does not render on a never-activated window on Windows 11,
    record that in D12, delete T12-T14, and delete the example.

T20-T21 add the effects D12 plans (amended 2026-10-18). They animate
today's windows and do not wait for T1 or T12. Each one adds an effect the
same way:

1. `plinth-core/src/animation.rs`: an `Effect` variant with a `///`
   doc, and an `EFFECTS` row naming its key and options. The key is saved
   in the config, so it is never renamed. With `Direction`, Automatic is
   the top unless the row adds `.auto_edge(...)`. A kind lists it only
   where the task says (`KINDS`; Startup and Delete offer `Offers::Every`,
   so they get it with no edit). The compiler then points at the core
   test's `every_effect`.
2. `plinth-app/src/settings/tables.rs`: a row in `EFFECT_LABELS` (grow
   the array's length by one).
3. `plinth-platform/src/render/transition.rs`: the effect's arm in the
   frame `match` (the compiler asks for it), next to the effect it builds
   on. Pure frame math goes in its own `render/<effect>.rs` when it is
   more than a few lines, as `render/burn.rs` is. If it draws the
   contents a new way, that is a `Content` variant, drawn in the
   painter's `match` on it (`render/d2d/`); if it draws beyond the
   space's window, an `Overlay` variant in `win32/overlay.rs`. Both
   `match`es ask for every case; `overlay::kind_for` asks every effect.
4. Tests beside the pure math. Then add the effect to the T8 row in
   section V ("Each Startup effect") rather than adding a new row, unless
   the task asks for its own check.

- [ ] **T22. Own-blur spike (platform).** **[needs human]**: does a blur
  Plinth draws itself look and run well enough to replace Windows'? A
  throwaway example, never shipped, as T1's is; the answer may amend D12's
  "The blur" (asked 2026-10-18, maintainer, after T13).
  - The example has landed (`feat: add the own-blur spike (T22)`); run it with
    `cargo run -p plinth-platform --example own_blur_spike`. It takes
    Ctrl+Alt+Shift+F, G, D, L, R, T, and Q, and dragging moves it without
    activating.
  - Why: Windows' blur is a host backdrop DWM samples, so its pixels are
    never ours; T13 controls only where it shows. Spaces sit at the bottom
    of the z-order, so what is behind one is mostly the wallpaper. Drawn
    by the painter, the blur would be ordinary pixels: every effect, any
    corner radius, and Windows 10 the same, at almost no idle cost.
  - What it is: `crates/plinth-platform/examples/own_blur_spike/`, a
    window styled as a space beside a real Acrylic space. It reads the
    wallpaper and its placement for its monitor (`IDesktopWallpaper`:
    `GetWallpaper`, `GetPosition`, `GetBackgroundColor`), blurs it with
    Direct2D's Gaussian blur, adds a tint, luminosity, and noise as acrylic
    does, and draws the part under the window; it redraws when moved and
    on `WM_SETTINGCHANGE` with `SPI_SETDESKWALLPAPER`. Hotkeys as in T1.
  - Not covered on purpose: anything else behind a space (desktop icons,
    another space, windows under `--on-top`) is not in its blur; capturing
    the screen instead (Windows.Graphics.Capture) costs too much and lags.
  - Check (maintainer): beside the Acrylic space, at 100 % and 150 %, how
    close the two look in light and dark; a fit, fill, stretch, tile,
    span, and solid-color wallpaper, a slideshow, and Spotlight; two
    monitors with different wallpapers; dragging it shows no lag or seam;
    idle CPU and GPU.
  - Done when: the findings are recorded here, and a decision in D12
    either keeps Windows' blur (delete the example) or plans the move
    (new tasks, then delete this one).

### Groundwork, a contact sheet, and smoke (T41-T48)

Planned 2026-11-05. Burn's upgrade (T25-T33 below) waits on groundwork that
was built on `feat/color-picker-redesign`, 330 commits behind `main`, and
never ported. The same branch built two kinds of smoke, Burn's plume and a
Smoke effect of its own, and left both tuned only for the debug window;
`main` has neither, and D12 does not list them. T41 ported the groundwork, and
T42's contact sheet lets anyone, an agent included, judge a frame without a
screen. How smoke comes back was decided on 2026-11-05 (T43, archived; D12
amended): Burn's plume is part of Burn, always on, and Smoke is its own
effect, shown only in the debug window until its look is approved.

Rules for these, on top of section T's:

1. **Port, do not copy.** The branch predates the z-order fixes in
   `main`'s `flame_overlay.rs` (`place_above_owner`, `insert_after`, both
   2026-10-22) and the overlay extension point in `win32/overlay.rs`. Read
   the branch's code with `git show
   origin/feat/color-picker-redesign:<path>`, keep `main`'s design wherever
   the two differ, and bring over only what the task names. Never merge or
   cherry-pick the branch.
2. **Look before the human check.** Each task that changes a look runs the
   Burn contact sheet (`cargo test -p plinth-platform burn_sheet --
   --ignored`) before and after, and the commit body says what changed in the
   pictures. The **[needs human]** check still decides.

- [ ] **T45. Smoke, the effect (core, app, platform).** **Seniors only.**
  **[needs human]** After: T44. Design in `ROADMAP.md` D12: add
  `debug_only: bool` on `EffectSpec` so experimental effects stay out of the
  settings window's Effect lists while the debug window still offers them.
  Then port the branch's Smoke as `effect(Effect::Smoke, "smoke", &[Detail])`,
  by section T's recipe, with an `Overlay` variant on T41b's `LayeredOverlay`.
  Port the branch's later fixes too (`b86c153`, `1e80a85`, `7729dc1`,
  `11bcc83`): the plumes as tinted columns, smoke that outruns its front,
  the contents riding the current, and the hand-back without a frame's gap.
  Its check is the branch's T22 row, rewritten for `main`.

### Burn, upgraded (D12, amended 2026-10-22)

T24-T33 make Burn read as fire rather than an orange wipe: it takes its
time and kindles, spreads unevenly, smoulders, throws turbulent flames and
ash, and looks the same at every DPI. One commit each, in order.

- **When to start.** T41, T27-T31, T44, and T46-T48 have landed (T32 and T33 remain). T25-T33 build on
  the groundwork ported from `feat/color-picker-redesign` (as of `c1ad0f3`). Where a
  task below names the branch's types, read `main`'s:
  `EffectOverlay` and `Art::Burn` are `FlameOverlay` (the burn's state, in
  `win32/flame_overlay.rs`), and `Margins` is what `flames::margins` returns.
- **Who.** Tiers follow section P's "Who takes what": **(junior)** is pure
  pixel or model code whose design the task states, proven mostly by its
  tests, with no `unsafe`, thread, hook, or user file. **(junior, senior
  review)** is the same, with an algorithm, a budget, or a port that a
  senior reads before it lands. Calls the tasks add in `win32/` use safe
  functions that are already there; one that needs `unsafe` is a stop and
  ask (rule 4).
- **Units.** "px" means pixels at 96 DPI. From T26 on, multiply every px
  constant by the window's scale (`dpi as f32 / 96.0`).
- **Reversible.** Every frame stays a pure function of the progress, the
  seed, and the clock. The clock only drives flicker and never moves the
  front, so reversing mid-burn still retraces the same edge.
- **On-screen checks.** Each task marked **[needs human]** appends its
  check to the Burn row in section V (`T17, T18 (D12)`) and adds its id
  to that row's first column, instead of adding a new row.
- **Burn's smoke.** If Burn's smoke (`render/burn_smoke.rs`) has landed,
  keep the overlay's drawing order: smoke, then flames, then ash.

- [ ] **T32. Flames on the GPU on Windows 11 (platform).** **[needs human]**
  Step 1 click-through spike approved (`ROADMAP.md` D12); paired with a senior
  reviewer. It comes after T29-T31, whose CPU look is the reference.
  - Why: the CPU shades every overlay pixel each 15 ms tick (about 4.7 MB
    for a 1200 × 900 space) and then calls `UpdateLayeredWindow`. It
    cannot afford bloom.
  - **Step 1, spike.** Make the overlay with `WS_EX_LAYERED |
    WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP` and a composition
    target (copy the tree setup from `win32/composition.rs`). Clicks must
    pass through it: run `scripts/zorder.ps1` over a burning space. If
    they do not, record that in D12 and delete this task and T33.
  - **Step 2, draw on the GPU.** On the composition path, `Art::Burn` draws
    into a composition drawing surface with Direct2D instead of
    `flames::paint`. Each tongue is a teardrop path, filled with a
    seeded 256 × 256 noise bitmap (made once per play) through a bitmap
    brush that scrolls up at `RISE_PX_PER_S`. The heat ramp is applied
    by `CLSID_D2D1TableTransfer`, and flames blend with
    `D2D1_PRIMITIVE_BLEND_ADD`.
  - **Step 3, bloom.** The flame layer is drawn a second time, under itself,
    through `CLSID_D2D1GaussianBlur` (standard deviation 6 × scale) at
    60 % opacity.
  - **Step 4, fallback.** Windows 10 and the accent path keep today's CPU
    overlay. Both paths share `flames::tongues`, so the layout tests
    cover both.

- [ ] **T33. Heat haze (platform).** **[needs human]** After T32, and only
  on composition spaces, because their painter draws through an
  `ID2D1DeviceContext` (`SurfaceCanvas`). The plain `ID2D1HwndRenderTarget`
  has no effects, so other spaces play without haze; the maintainer
  accepted a look that differs by path (2026-10-29). The painter draws
  the space's contents through `CLSID_D2D1DisplacementMap`. The map is a
  scrolling noise bitmap, strongest `HAZE_PX` (20) above the burning edge
  and gone beyond 60 px. The scale is 4 × scale px, so the paper
  shimmers above the fire.

### Effects as data

Most effects only set a few fields of a `TransitionFrame` from how far along
they are (review, 2026-11-03), so they can be written as data (`ROADMAP.md`
D12): Roll moves the rect toward the rolled one, Fade sets the opacity, Gradient
sweeps the mask, and Fly moves the rect toward an edge. As data, built-ins
shrink to rows, and a user effect becomes a pack (section N). Effects that
draw their own art stay native code: Dissolve's noise, CRT, Burn, Bounce's
physics, and the planned Scroll, Magic lamp, and Black hole. `Recipe` is
decided (`T34` retired): a pure `Recipe` in `plinth-core/src/animation.rs`
with serde (`rect: RectMotion { Rest, Roll, Fly }`, `opacity: Ramp`,
`mask: MaskMotion { None, Gradient { feather } }`, `pixelate: Option<Ramp>`),
reusing the existing `Curve` type on `Ramp { from, to, start, end, curve }` and
passing `Detail` and `Direction` parameters so `EffectSpec` gains
`recipe: Option<Recipe>`. `T35`–`T39` move the built-ins one at a time with no
visible change; `T40` opens it to users.

- [ ] **T35-T39. Move one built-in effect to a recipe each.** **(junior)**
  First add `Recipe` as decided in `ROADMAP.md` D12 (`Recipe`, `RectMotion`,
  `MaskMotion`, `Ramp` reusing `Curve`, `Detail`/`Direction` parameters, and
  `EffectSpec::recipe`). Then move one built-in effect per commit in this
  order: **T35** Fade, **T36** Roll, **T37** Fly, **T38** Gradient, **T39**
  Pixelate.
  - First copy the effect's current arm into the test module as
    `reference_frame`. Then give the row its recipe, and delete the arm.
  - Test: the recipe's frame equals the reference at progress 0, 0.1, … 1, both
    ways (in and out), for every `Direction` the effect uses, at two detail
    levels where it uses `Detail`. Compare floats within 1e-4.
  - The look must not change, so these add no section V row. If the test cannot
    pass without changing the recipe type, stop and ask.
  - Commit as `refactor: play <effect> from a recipe (T3n)`.

- [ ] **T40. Effects from files.** After N3 and T35-T39; design in
  `ROADMAP.md` D12. A `.plinth-effect.toml` pack holds a `PackHeader` and a
  `Recipe`:
  - stored by file name in a kind's settings, falling back to `Fade` with a
    warning if missing;
  - excluded from Fold unless Roll-compatible (`Offers` limit);
  - ships with 1–2 example effect files.
  - Split into implementation tasks if desired, or implement directly. **[needs
    human]** check, with the last part: a hand-written effect plays in, plays
    out, and reverses mid-play.

- [ ] **T49. Items glide on sort, Arrange, or lens change (ROADMAP F-95;
  platform, app, render).** **Seniors only.** After section T's groundwork;
  from idea Y12. Transition between two `PreparedScene`s keyed by item id
  using pure frame math so the app still pushes one scene (deleted items
  crumple away). **[needs human]** check: sort, Arrange, and refresh a lens
  and verify items glide smoothly between cells without flicker.

## J. Tabs in spaces (ROADMAP F-49, D45)

Every task is done: per-space pages (J1-J6) and tab groups with filter tabs
(J8-J16). `ROADMAP.md` D45 is the spec, `CONTEXT.md` describes the
behavior, and section V holds the on-screen checks.

## K. Split the large files (readability)

`ENGINEERING.md` asks for files under about 800 lines of non-test code. When one
grows past it, add a K task naming what stays in `mod.rs` and what moves where
(the archived K tasks are the model). Each K task is a **pure move**: no
renames, no logic changes, no signature changes beyond visibility. The limit is
enforced by `crates/plinth-app/tests/guards/file_size.rs`; its `ALLOWED` table lists
every file still over it, with the reason it is tolerated, and its K task once
one is written.

Rules for every K task:

- Turn `foo.rs` into `foo/mod.rs` plus new files declared with `mod name;`.
  Keep public paths the same (re-export from `mod.rs`), so no caller outside
  the module changes.
- Widen visibility only as far as needed (`pub(super)` for items siblings
  share; children already see their parent's private items).
- Move each test with the function it tests, into a `#[cfg(test)] mod tests`
  at the bottom of its new file, bodies unchanged.
- Give each new file a one-line `//!` header.
- Commit as `refactor: split <file> (Kn)`. If a function does not clearly
  belong to one group, leave it in `mod.rs`.
- Delete the split file's entry from `ALLOWED` in
  `crates/plinth-app/tests/guards/file_size.rs`; that test fails on a stale one.
- Done when: fmt, clippy, and tests pass with the same test count;
  `git diff --stat` shows mostly moved lines; and the file map above names
  the new files.

K10-K16 split the files `ALLOWED` listed as "none yet" (line counts are non-test
lines, measured 2026-11-03). Each lands alone, in any order, but read the
"Collides with" line first: a task there edits the same functions, so take one
at a time and rebase the other. Function names, not line numbers, say what
moves.


## Q. Move the why next to the code (shrink `CONTEXT.md` section 6)

`CONTEXT.md` section 6 explains many Win32 quirks in prose far from the code
they justify. `ENGINEERING.md` section 4 (rules 5 and 8) wants that why in a
comment beside the code, and section 7 wants no doc to restate the code. Each
Q task moves one subsection. Take any order; one task per commit, as
`docs: move <subsection>'s why into the code (Qn)`.

Rules for every Q task:

1. Read the subsection one paragraph or bullet at a time. Put each sentence
   in exactly one of three buckets:
   - **(a) Restates the code**: a field list, a variant list, or what a
     function does that its name or `///` doc already says. Open the code
     and check that it really says it. If it does, delete the sentence. If
     it does not, add the missing words to the item's `///` doc first, then
     delete the sentence.
   - **(b) Explains one function or constant**: why it is written an unusual
     way, a Windows behavior it works around, a bug it fixed, or a Microsoft
     Learn link. Move it into a `//` comment (or the `///` doc) on that item,
     reworded to fit, with its link and date. Then delete the sentence.
   - **(c) Spans several files**: how parts fit together, an ordering or
     re-entrancy rule, or a decision. Keep it, shortened if you can.
2. If you are not sure which bucket a sentence is in, keep it (bucket c).
   Never delete a fact you could not find in the code.
3. Change comments only; no code changes. Every edited `unsafe` block keeps
   its `// SAFETY:` comment.
4. Keep the subsection's heading, because other docs cite it. If nothing is
   left under it, write one line naming the files it covers.
5. The commit body lists each bucket-(b) move as "`<file>`: `<item>`".
6. Done when: the gates pass, the subsection is at most half its length
   before, and `rg -n "<a distinctive phrase from each moved sentence>"
   crates` finds it in the code.

## P. Pay down what we found while working

The **Found while working** list, triaged on 2026-11-02 against the code,
P28-P39 from the code review of 2026-11-04, P40-P45 from SonarCloud's
analysis of the same day, and P47-P48 from the list's triage on 2026-11-05.
The 2026-12-13 review of `36b7ca8` added P57–P64, and the follow-up review
added P65. “Reproduced” means a
scratch test demonstrated the behavior. For a finding from inspection,
first pin it with a test. Keep each regression test with its fix. Use
temporary files, simulated shell outcomes and local test doubles. A task
that needs a new extension point follows rule 4.
"How to work a task" applies. Each
task says whether it changes behavior; a bug fix that does gets a section V
row (rule 8).

Who takes what:

- **Juniors and interns:** the change is local and the task states the design.
  A unit test or the compiler proves most of it. It touches no `unsafe` code,
  thread, hook, or user file. If the code does not match the task, stop and
  ask (rule 4); that is the expected move, not a failure.
- **Seniors only:** the change can lose a file, stall the UI, or break key
  input, or design is left to do. A senior may amend the design a task
  proposes, and records the change in the commit body.

A large task is split where a part can land alone, as C10 is: `P10a`, `P10b`,
each its own commit. Retire each part as it lands (rule 7), and its parent with
the last one. A junior task that has to step over the line above says why and names a
senior to review it. A part marked **[needs decision]** waits for the maintainer,
and the parts after it wait too.

### Juniors and interns

Most severe first (ranked 2026-11-04), so start at the top. Take the first task
you can start: one marked "After" waits for the task it names, and a **[needs
human]** step waits for a person. Each lands alone unless it says "After". A new
task goes into its tier, not at the end.

#### High

A user can lose their layout, an attacker could reach every install, or the next release waits on it.

#### Medium

A rare loss of a user's file, memory that only grows, a broken install's shell entries, or groundwork a senior's fix needs.

#### Low

Logs, tooling, readability, docs, and checks that may close a task.

- [ ] **P65. Tighten local tests in `plinth-update` (tests).**
  `fetch_signed_needs_a_key` in `crates/plinth-update/src/lib.rs` is
  currently a silent no-op now that `UPDATE_PUBKEY` is populated
  (`if !is_configured()` never runs). Replace or refactor it to test an
  empty-key helper directly, add pure path-matching tests for `is_installed`
  (extracting a small helper taking `local_app_data` and `exe_path`), and test
  `get_capped` / `fetch_signed` failure paths (HTTP error status, oversized
  `Content-Length`, body exceeding `MAX_ASSET_BYTES`, non-UTF-8 `.sig`, and bad
  signature) against a local loopback listener without touching the real
  network or GitHub. Keep transport thin and keep real feed and install
  checks in Z7 and V.

- [ ] **P12a. See whether a swallowed Alt shows anything (no code).**
  - Windows 11 (2026-12-16). Alt+Enter briefly opened Properties behind
    the space. Alt+Left and Alt+Up navigated correctly in a lens. Check
    the focus cues separately and retest the dialog after the owner fix.
  **[needs human]** The first step of P12. With an item selected, press
  Alt+Enter, Alt+Left, and Alt+Up, and watch for focus cues or any change on the
  desktop, on Windows 11 and on Windows 10. If nothing shows on either, delete P12
  in a commit saying so. Otherwise record what shows under P12.

- [ ] **P26a. See whether content still trails its edge (no code).**
  - Windows 11 (2026-12-16). No trailing edge or missing title reported
    during ordinary use. The startup placeholder belongs to the separate
    Startup icons check. The controlled checks at both scales remain.
  **[needs human]** The first step of P26. On a space with a title and items,
  play Roll, Fly, and Bounce from the debug window at 100 % and 150 %. Watch the
  edge for content lagging or a frame with no title. If nothing shows, delete P26
  in a commit saying so. Otherwise record which effect shows it under P26.

### Seniors only

Each part lands alone. Paths starting with `app/` or `settings/` are
relative to `crates/plinth-app/src/`.

- [ ] **P52. Stay responsive when a lens's network share drops (fix;
  thread).** Found 2026-11-15 (maintainer, Z5a's W25 sitting).
  - Seen: with a lens on `\\MINAS-MORGUL\Share` and Plinth running, the
    maintainer disconnected the share: the whole app became mostly
    unresponsive and had to be killed (`dev.ps1` reported exit code -1).
    Starting with the share already unreachable is fine: W25's row passed.
  - The `-Verbosity 1` log: the watch worker's 5-second "folder is still
    unavailable" retry for another lens ran like clockwork until
    17:57:25Z, then the log went silent until the kill. Before that,
    "opened item path=\\MINAS-MORGUL\Share" twice (17:56:53Z, 17:57:05Z),
    while the share was still up. Nothing names the call that blocked.
  - A later run started with the share already down: every few 5-second
    retries landed about 2.7 s late (for example 18:02:37.9Z, then
    18:02:45.6Z), so opening a dead UNC path blocks the watch worker for
    seconds each time (`ERROR_BAD_NETPATH`, 0x80070035). Anything waiting
    on that worker waits with it.
  - First, find where it is stuck: reproduce (a lens on a share, Open folder
    on it once, then disconnect the share or its server), and read every
    thread's stack with `TOOLS.md` section 4's `cdb -pv` recipe (ask before
    installing WinDbg). Candidates to rule in or out: a shell call on a UNC
    path on the UI thread (the title's folder icon, `ShellExecuteExW`
    behind "opened item", `item_facts`), the watch worker blocked in
    `CancelIoEx` or `GetOverlappedResult` on the share's handle while the
    UI thread waits for it, and the icon worker.
  - Capture the interactive hang and a delayed exit separately. Check
    `remove_gone` and drag-out path reads on the UI thread. The join in
    `FolderWatch::stop` can delay shutdown. Establish from the stacks
    which wait, if any, explains each symptom before changing the worker.
  - Then move the blocking call off the UI thread, or stop waiting on it,
    by `ENGINEERING.md` section 6 ("Never wait on something only you can
    complete"). If the fix needs a new thread or a design change, bring the
    stacks and a proposal to the maintainer first.
  - **[needs human]** check: with a lens on a share, disconnect it while
    Plinth runs: every other space keeps responding, the lens shows its
    unavailable state within the retry period, and reconnecting lists it
    again. Exit still ends the process at once while the share is down.

- [ ] **P60. Keep previews out of ordinary saves (app, D11, D47, D50).**
  Reproduced. Staging an import with takeover on, calling `write_config`
  and reloading the file enabled takeover before confirmation. Separately,
  a Never hide menu edit copied a Privacy preview into the Cancel baseline.
  - [ ] **P60b. Merge a committed edit at field scope.** After P60a.
    Trace `resnapshot_settings` and `Session::resnapshot` through menu
    actions, rename and undo. Carry the committed change through the
    existing command path. Use the committed value as the starting point
    for Undo. Refresh just the affected settings in the baseline and
    displayed draft, including two options sharing one view. Keep other
    previews out of saved space state and undo history. Cover spaces
    created, moved or deleted while the window is open. A stale snapshot
    must never bring back a deleted space.
    Test Privacy preview plus Never hide from the menu in both orders,
    a same-option conflict, Undo/Redo, ordinary save, Cancel and reload.
    **[needs human]** Extend C36c with both switches on the same space.
    Cancel keeps the menu change alone and Undo reverses it. Add the
    field-level merge pattern to the settings recipe when it lands.
  - [ ] **P60c. Exercise one complete edit without a window (tests).**
    After P60b. Use the real settings row, command, session and config
    store in a scratch folder, with P59's substitutes for fallible work.
    Drive a per-space edit through preview, a competing menu change,
    failure, retry, Apply and reload. In a second case Cancel, then Undo
    the menu edit. Respect D11's stale-entry checks after a later Apply.
    Assert the saved model, undo target and ordered effects. Include a
    verb while Settings is open and the same verb without a window.
    Reuse production decisions. A second implementation inside a test
    would only verify the test. Record any remaining concrete UI
    dependency for R20.

- [ ] **P64. Reconcile automatic updates with current preferences (app, D6).**
  Inspection found the ready package has no channel and the idle timer
  checks only the install switch. Keep transport in `plinth-update`.
  - [ ] **P64a. Test update transitions without installing (refactor).**
    In `app/update.rs` separate decisions from worker, timer, prompt and
    installer calls. Use plain inputs for idle time, presentation, open
    tasks and worker outcomes. Assert the effects for manual vs automatic
    checks, skipped versions, portable builds, failed downloads, waiting,
    restart and installer failure. Include a late result. No real network
    or installer is needed. Preserve behavior in this step.
  - [ ] **P64b. Invalidate old automatic work on Apply.** After P64a and
    P60a. Use committed preferences at check, download completion and
    idle install. Associate work with its originating request so an old
    completion cannot consume a newer result, even after switching back.
    Drop obsolete automatic packages and clear the old tray offer and
    idle poll. Recheck the new channel when allowed, even if the old
    channel was checked recently. Keep manual actions distinct.
    Test a channel switch during each phase, either opt-in switched off,
    re-enabling, preview, Cancel and failed Apply. **[needs human]**
    Extend C55 on a disposable install. Switch back to stable with a
    pre-release waiting. No stale offer or automatic install follows.

- [ ] **P12. Mask a swallowed Alt combination, if it matters (fix; key hook).**
  Swallowing Alt+Enter, Alt+Left, or Alt+Up leaves the foreground window a lone
  Alt tap (`handle_watched`, `win32/keyboard.rs`). The original note worried
  about a menu showing. `handle_watched` only swallows while the desktop shell
  has the foreground, so an app's menu cannot show; keyboard cues on the desktop
  are all that is left.
  - After: P12a, which reproduces it and may delete this task.
  - If it shows: after a swallowed key with `mods.alt`, `SendInput` a down and up
    of an unassigned virtual key (0xE8, as AutoHotkey's `A_MenuMaskKey` does).
    Keep the choice in a pure function with a test.
  - `hook_proc` sees that injected key too and has no `LLKHF_INJECTED` check.
    Confirm it passes through `watched_key`, `typeahead_char`, and
    `handle_editing` unconsumed, and that the hook stays within its time limit.
    `ENGINEERING.md`'s Keys table gets a line.
  - **[needs human]** check: the three combinations show no cue, Alt+Tab and
    Alt+F4 still work, and a rename still cancels on Alt.

- [ ] **P16. Measure labels.** List still uses a fixed 200 px and an ellipsis.
  The design is ROADMAP D25.
  - [ ] **P16e.** After: P16a, P16b, P16d. List's cell width follows the longest
    label: where it is stored, and when it is measured again. A `SyncLens` is the
    likely trigger, and no scene or wheel notch may measure.
    - Explorer measurement from P16d (2026-12-16, Windows 11 build
      26300.10253, 96 DPI, 16 px icons, UI Automation). Item bounds for
      11, 27, 47 and 67 character names were 129, 325, 545 and 765 px wide.
      The longer samples used repeated W characters. At 87, 127 and 187
      characters the width held at 791 px with a 10 px gap to the next
      column. Narrowing the window from 1432 to 1000 px left the limit
      unchanged. Treat this as a measurement for that display and font.
    - Each column grew or shrank independently after add, rename or removal.
      Columns to its right moved immediately. A new file was appended
      before refresh sorted it.

- [ ] **P17. Keyboard support for the Shortcuts preview (accessibility, M7).**
  The Items page's preview (`win32/settings_window/preview.rs`) is not a Tab
  stop, and its X and + are mouse-only. Take it with M7 item 4, not before.
  - [ ] **P17a (senior).** `WS_TABSTOP` on the field: `IsDialogMessage`
    (`runtime/mod.rs`) then gives it Tab. `WM_GETDLGCODE` asks for the arrow keys and
    Enter and leaves Tab and Esc to the dialog, so Esc still cancels. Add a focused
    target to `PreviewView`, and draw a focus rectangle only while the window has
    focus (`WM_SETFOCUS`, `WM_KILLFOCUS`).
  - [ ] **P17b (junior).** After: P17a. Move the target with a pure function on
    `PreviewLayout`, with tests, called from the arrow keys. Scroll it into view.
  - [ ] **P17c (senior).** After: P17b. Delete raises what the X's click raises, and
    Enter on the + what its click raises, through `on_click`'s events. So a lens's
    Recycle Bin question still shows. Remember the window may be gone after a dispatch
    (`ENGINEERING.md` section 6, Re-entrancy). Delete the "no keyboard support"
    sentence from the file's header.
  - **[needs human]** check, with P17c: Tab in and out; arrows, Delete, and Enter, on
    a space and a lens, at 100 % and 150 %, light and dark.

- [ ] **P48. A keyboard path to the settings header's icon and rename
  (accessibility, M7).** The header's icon and name (`settings_window/header.rs`,
  S11, S12) open the icon picker and the inline rename only on a double-click
  (`STN_DBLCLK`), so neither can be reached from the keyboard. Take it with M7
  item 4 and P17, not before.
  - Proposed, which a senior may amend: both statics get `WS_TABSTOP`, so
    `IsDialogMessage` gives them Tab, and they draw a focus rectangle only while
    focused, as P17a's field does. Enter or Space on the icon opens the picker;
    Enter or F2 on the name starts the rename. Each raises the event its
    double-click raises, so the app gains no second path.
  - Both statics live only on a space's pages; a shared scope has no header
    to reach. Remember the window may be gone after a dispatch (`ENGINEERING.md`
    section 6, Re-entrancy).
  - **[needs human]** check: Tab reaches the icon and then the name, light and
    dark, at 100 % and 150 %; Enter opens each; Esc cancels the rename and leaves
    the focus on the name.

- [ ] **P18. Make the on-screen harness explain a wallpaper capture (scripts).**
  `scripts/onscreen/smoke.ps1`, run by an agent on the maintainer's machine on
  2026-10-31, read the wallpaper instead of the backdrop and the space, though
  both windows reported visible at their rects. O2 and O3 passed on the same
  machine on 2026-10-27, so a state or an update changed, not necessarily the
  code. `shadows.ps1 -Pixels` depends on the same capture. It did not happen
  again the same day: five runs of `smoke.ps1`, in the agent's shell and in a
  child `pwsh`, and `shadows.ps1 -Pixels` all read the right pixels (session 1,
  the console, with `Default` as the input desktop). The cause is unknown.
  - Unproven suspects, to rule out in order:
    1. The windows are cloaked (`DwmGetWindowAttribute`, `DWMWA_CLOAKED`). A
       cloaked window reports visible with a rect but is not composed, which
       fits the symptom. Another virtual desktop would do this.
    2. The session: locked (`IsWorkstationLocked` exists), disconnected, or not
       the active console.
    3. A Windows update changed what `GetDC(NULL)` with `BitBlt` and `CAPTUREBLT`
       returns.
    4. `Show-Backdrop` creates its window on PowerShell's thread, which pumps no
       messages. This does not explain the space, though.
    5. The input desktop, or a display asleep at that moment.
  - P18a and P18b have landed. This task is what is left after them: if
    a capture fails again, read what P18b prints, and run it from the maintainer's
    own terminal as well as an agent's, to split the environment from the code. Until
    then there is nothing to do.
  - Never run this while the maintainer has a build running: `Start-Plinth`
    calls `dev.ps1`, which stops one.
  - Stop and ask before reaching for `Windows.Graphics.Capture`, as `smoke.ps1`
    says.
  - Done when: the cause is written down here with what would fix it, or the
    maintainer closes it because it has not come back.

- [ ] **P26. Stop content trailing a resizing animation's edge (fix).** After: P26a,
  which may delete this task. A composition surface of a new size reaches the screen
  a composition or two after `SetWindowPos` (`apply`, `win32/space_animation.rs`), so
  while Roll, Fly, or Bounce changes the window's size its content can trail its edge.
  Before Bounce was slowed, the first frame past the screen's edge showed a title-less
  box for one frame (captured 2026-10-31). Moving a whole-size window under a region
  would avoid it, but a window that leaves its monitor can get `WM_DPICHANGED`, which
  the app answers by reflowing the model. So that answer must tell an animation's
  move from a real one. Design first, and bring it to the maintainer.

- [ ] **P38. Write the config off the UI thread (perf; thread).** `App::save`
  serializes and writes the whole config on the UI thread 700 ms after the last
  change, and `write_atomic` waits for `sync_all`. That is quick on a local SSD. Many
  companies redirect roaming AppData to a network share, though. There, each save can
  stall the spaces for a second or more. The hooks have their own thread
  (`win32/hook_thread.rs`), so keys pressed meanwhile are kept, but the spaces
  still freeze.
  - Measure first: log each save's duration at `debug`, and `warn` above 250 ms. If
    no report or measurement shows a slow save, record that here and stop.
    - Measured 2026-12-06 (release build, local SSD, 6 spaces / 102 items,
      27,286 bytes across 10 saves): min 1.75 ms, median 2.09 ms, max 2.46 ms.
      Save-duration logging (`debug` on every save, `warn` > 250 ms) is wired
      in `app/persist.rs`; keeping the background-writer design below on standby
      only if network-redirected AppData reports show > 250 ms saves.
  - If it is needed: serialize on the UI thread, which is cheap, and hand the text to
    one writer thread that keeps only the newest. `flush_save_on_close` waits for it,
    bounded (`ENGINEERING.md` section 6), so the last save still lands before exit.
    A failed write comes back as an event, so `save`'s one alert still shows.
  - Tests: the newest-wins hand-off, as a pure type.

- [ ] **P53. Settings shows another scope's pages after a scope click (fix;
  settings window).** Found 2026-11-15 (maintainer), seen once.
  - Seen: with a lens's pages showing, a single click on Global (now All spaces) in the
    scopes pane selected Global, but the categories pane and the page kept
    the lens's categories and settings. A click in the categories pane then
    showed Global's pages correctly.
  - The path: `on_scope_changed` (`win32/settings_window/nav.rs`) reads
    `LB_GETCURSEL` and posts `SettingsEvent::ScopeChanged`; the app's
    `SettingsSession::select_scope` (`settings/session.rs`) switches and
    answers with a new form. Look for what can drop or overtake that answer:
    a selection change the window makes itself while `updating`, a
    `ScopeChanged` that arrives while an earlier form is being built, a
    click that lands between `LBN_SELCHANGE` and the form, or a scope index
    that no longer matches the list after a space was added or deleted
    (this sitting created and deleted lenses while Settings was open).
  - Reproduce first: switch between a lens, a space, and All spaces quickly,
    with and without spaces added or deleted while Settings is open, with
    `--debug` logging the "settings: switched page" lines. If it will not
    reproduce, write down what was tried here and ask the maintainer.
  - **[needs human]** check: the same clicks always show the clicked
    scope's categories and page at once.

- [ ] **P55. A right-click on the taskbar sometimes opens the desktop menu
  (fix; z-order).** Found 2026-11-15 (maintainer), takeover on, Windows 11,
  two monitors at 100 %.
  - Seen: now and then, a right-click on the main monitor's taskbar opened
    the taken-over desktop's menu (New space, New lens…, Plinth
    settings…, Hide spaces, then Explorer's desktop menu) instead of the
    taskbar's. No pattern noticed. The log shows nothing, because opening
    the desktop menu logs no line.
  - Read: the desktop layer window spans the whole virtual screen,
    taskbar rectangles included (`scripts/zorder.ps1` on 2026-11-15:
    `PlinthSpace` at (0,-673)-(3640,1247), just above `Progman`, both
    `Shell_TrayWnd` and `Shell_SecondaryTrayWnd` topmost above it, and a
    click at each taskbar's center reaching the taskbar). So the layer
    takes a taskbar click only while the taskbar is not above it: the
    taskbar dropping its topmost place for a moment, or something raising
    the layer. The 5-second taskbar repair (the "Taskbar repair" row in
    section V) never logged in that session.
  - A second way in, read from the code (2026-11-23, senior review):
    `on_button_down` (`win32/space_window/mouse.rs`) calls `SetCapture` on
    every press, right ones too, and `on_button_up` releases it only once
    no button is down. For a window without the foreground, Windows sends a
    captured window input over another thread's window only while a button
    is down. So a capture the layer kept from a press whose release it never
    saw takes the next right press anywhere, the taskbar's included; the
    layer spans the screen, so the point finds no item and opens the desktop
    menu, and that release frees the capture. `scripts/zorder.ps1`'s hit
    test ignores capture. What leaves a capture behind is not known yet.
  - Reproduce (maintainer): with `-Verbosity 1`, right-click the taskbar
    until the desktop menu shows (or the foreign-press line logs), and run
    `scripts/zorder.ps1` right after. `win32/press_trace.rs` logs two `debug`
    lines, and `on_button_down` now releases the capture and drops a press
    over another process's window after logging it. "opening the desktop menu"
    names the window under the point, the taskbar holding it and whether that
    taskbar is above the layer, and the window just above the layer. "a press
    reached a surface from over another program's window" says the press came
    through the capture, and `held_capture` whether the surface still held one
    from an earlier press.
  - [ ] **P55c. If the layer was above the taskbar.** After: the
    reproduction, and only if its lines show a taskbar below the layer.
    Find what raised the layer from the window logged above it, and stop
    it. If that is not clear, refuse to open the desktop menu at a point
    inside a taskbar's rectangle (`taskbar_under` in
    `win32/press_trace.rs`). If it
    needs a design choice, bring the evidence to the maintainer. If the
    lines show capture instead and P55b fixed it, delete this part and move
    P55's check to section V.
  - P55's check below goes with whichever part lands last.
  - **[needs human]** check: with takeover on, right-click the taskbar on
    every monitor many times, including right after Win+D, a full-screen
    app, and a space or desktop menu closing: the taskbar's own menu shows
    every time, and a right-click on empty desktop still opens Plinth's.

## D. Reserved (strong model or maintainer; do not start)

Each needs design work first. Ids are `R`-numbered so they do not collide with
the ROADMAP decision ids (`D1`-`D9`).

- **R7. On-screen verification pass** (maintainer). The list is section V.
- **R10. Code signing (maintainer, ROADMAP M8 item 3, D6).** `CODE_SIGNING_POLICY.md`
  and the secret-gated two-stage SignPath steps in `release.yml` are in place.
  Remaining maintainer steps: apply to SignPath Foundation (an OSI license,
  which Apache-2.0 is, and a public repository and build) referencing
  `CODE_SIGNING_POLICY.md`; create the `binaries` and `installer` artifact
  configurations in SignPath; add `SIGNPATH_API_TOKEN` and
  `SIGNPATH_ORGANIZATION_ID` as Actions secrets (and optional slug variables if
  needed, per `RELEASING.md`); and verify a signed release on a clean machine.
  The update feed does not wait for this (D6, amended 2026-10-31), so until it
  lands unsigned updates trigger SmartScreen on every version.
- **R11. Windows 11 top-level context menu (ROADMAP M8 item 4).** Needs R10;
  M2 may make it unnecessary.
- **R12. Release dry run on clean machines (maintainer).** Do it before the
  next release, following `RELEASING.md` with a pre-release version (for
  example `0.3.0-alpha.1`). Check:
  - the zip contains `plinth-watchdog.exe` beside `plinth.exe` (E12);
  - the workflow publishes a pre-release with the zip, the `.sha256`, and
    `plinth_<version>_x64-setup.exe`;
  - on clean Windows 10 and 11 VMs: the extracted exe runs, shows its icon,
    and lists the version under Properties > Details; the installer installs
    into `%LocalAppData%\Plinth.App` with no admin prompt and creates a
    Start-menu shortcut;
  - uninstalling removes the install root, the Run value, and the desktop
    verb, and leaves the storage folder and the config (E7);
  - install one full release and publish the next: the manual tray check
    offers it and the update restarts into it with the same spaces
    (E10/E11). A pre-release cannot stand in for either, since the feed
    never names one (Z7);
  - what SmartScreen shows.

  Record the findings in `CONTEXT.md` section 10.
- **R13. winget (maintainer, ROADMAP M8 item 8).** After the first stable
  version with the installer: submit the first manifest to
  `microsoft/winget-pkgs` by hand (`wingetcreate new`, package identifier
  `generalchad.Plinth`), then add a `release.yml` job for non-pre-release
  tags that updates it (`wingetcreate update --submit` or the
  `winget-releaser` action) with a fine-grained PAT as an Actions secret.
- **R16. Scripting verbs as an out-of-process extension point (F-59).**
  D46 settled the transport and N5 built it. Before expanding the protocol
  for another caller such as Explorer's "Send to" (F-56), review that
  caller against the existing session and privilege limits, compatibility
  with older launches and the single app dispatch path in section N.
  Keep native plugins out of the shell-integrated process.
- **R18. Translation design (F-60, ROADMAP M9).** The format and where
  catalogs live are decided (ROADMAP D20: Fluent, embedded, and a test that
  every key the code uses has English text). Settle:
  - how the platform's own strings (color picker, installed-apps picker,
    custom shortcut dialog, right-drop menu, info tip) reach it without the
    platform holding catalogs;
  - the fallback chain (region, language, English) and plural rules;
  - how the settings window fits longer labels (measure or wrap; start from
    the layout constants in `settings_window/build.rs`, and from its `DT_CALCRECT`
    call, since D25's measuring is for what Direct2D draws).

  Then split M9 items 2-5 into one-commit tasks here. A field's label is
  in its row (R14).
- **R19. A space window handle instead of `unsafe fn` contracts.** About
  twenty functions in `win32/space_animation.rs` and
  `win32/space_window/` are `unsafe fn` only for "`window` is a live
  space window of this thread, and no state borrow is held", each call
  repeating `// SAFETY: the caller's contract.` Design a handle that only
  the runtime makes for a live space window, whose methods are safe.
  Settle: how the borrow rule is kept (a guard, or `with_state` private to
  the handle), how the desktop layer and a dying window fit, what
  `WM_NCDESTROY` invalidates, and how the handle stays on its thread.
  Then split it into one-commit tasks by module here. It touches
  `window_state.rs` and every window module, so plan it after K8.

- **R20. Test the app without Win32 (design, `ENGINEERING.md` section 3).**
  Pure UI data and math currently live with Win32 in `plinth-platform`.
  The app's tests compile Windows bindings even for pure decisions.
  Mocking Win32 APIs inside `plinth-platform` is explicitly out of scope;
  the goal is separating the pure UI/math layer below Win32 while keeping real
  Windows verification in O10 and V.
  Use the file recovery, registrar and writer tests in P58–P60 to
  evaluate which boundaries help. Bring the following to the maintainer
  before adding a crate, dependency or extension point.
  - Trace one Settings action and one pointer event from input to
    effects. Include direct shell calls outside `Ui`. Use `app/effect.rs`
    for ordered work. For operations returning a result, compare a small
    callback or capability-specific trait against the existing pattern.
    Avoid duplicating the full native API in a mock.
  - Sketch the dependency graph for moving pure UI data and math below
    the Windows implementation. Show where app decisions will live so
    their tests can actually build without Win32. Preserve the direction
    of dependencies and the platform's ownership of native handles (R19).
  - Demonstrate the section 4 roadmap scenario with an existing setting.
    Show how to verify the proposed pure test target's dependencies, run
    its tests alone, and keep real Windows checks for runtime dispatch,
    input and rendering. Compare behavior and test coverage with the
    starting revision. Prioritize uncovered transitions over a percentage.
  - Record the approved design in `ROADMAP.md` and split it into
    one-commit tasks. Keep pure moves separate from behavior changes.
    At each step preserve the public paths used by callers and run the
    gates. Use the section K recipe when a file needs splitting.

## O. On-screen checks a script can do

Much of section V needs no eyes. Windows reports which window sits where,
its styles, and what a click reaches (`scripts/zorder.ps1` already does),
and a screen capture over a plain backdrop turns "a soft shadow" into
numbers. `scripts/onscreen/OnScreen.psm1` is that harness, and `smoke.ps1`
and `shadows.ps1 [-Pixels]` are the checks built on it (O1-O3, archived).
Add a task here to script another row. A row a script covers is cut from
section V by the V rules; what a script cannot judge (taste, Windows 10, a
DPI this machine lacks) stays there.

The harness is PowerShell with C# P/Invoke, like `zorder.ps1`, so no
`unsafe` or Win32 code lands outside `plinth-platform` (`ENGINEERING.md`
section 3). It only reads: it changes a scratch config and its own
backdrop window, never a Windows setting. A check whose branch this
machine's settings do not select (Transparency effects on or off, a 150 %
monitor) is reported as **not covered**, never passed.

- [ ] **O11 (measurement). Attribute idle wake-ups.** Start with
  `scripts/onscreen/idle.ps1` and its instructions. Use a quiet machine
  without a running dev build. Record OS, build, sample length, CPU,
  switches per second and busiest thread names and ids. Repeat to check
  variance. Compare with the 2026-11-23 baseline of 0.0478% CPU and
  28.17 switches/s against a 5/s target. Use thread stacks to distinguish
  app timers and workers from system activity. Record findings and an
  evidence-based follow-up task before changing code or thresholds.
- [ ] **O12 (verification, needs human). Check the fresh desktop.**
  **[needs human]** Run section V's Welcome, Fresh appearance and Takeover
  default rows on clean Windows 10 and 11 x64 VMs, then test an upgrade
  with takeover disabled. Use the installed build for the Run entry.
  Record version, DPI, pass or failure by row and uncovered branches.
  Follow section V for partial passes. File a focused reproduction for
  any duplicate or missing icons, lost taskbar clicks or failed restoration.

- [ ] **O10. Keep a short Windows regression pass for R19 and R20.**
  Map existing `window_state.rs` tests and the smoke and shadow scripts
  to the checks below. Add only missing observable assertions to the
  existing harness and document its use in `TOOLS.md`. Use scratch
  windows and leave other processes and display settings alone.
  - Cover nested dispatch and destruction with test windows. Exercise
    a hide reversed during animation and verify the space and shadow
    finish visible, accept input and close without leftover windows.
  - **[needs human]** Keep visual continuity during reversal, a move
    between different DPIs, and recovery after an Explorer restart in
    section V where the harness lacks evidence. Use a disposable VM for
    the restart. Check that takeover leaves icons recoverable on exit.
    Report the Windows version, scale and uncovered branches.

## V. Human test compendium

Desired human checks for built, unit-tested work. They do not block
implementation: a task lands, its check joins this list, and work continues.
The R7 pass works through the list when a person has the screen; a release
still waits for the rows it covers. Check with a scratch `--config`
(`./scripts/dev.ps1`), with `--on-top` over a high-contrast window for
anything visual, in light and dark mode where it matters. Delete a row when
it passes (say so in the commit); when only part passes, cut that part from
the row and append it, dated, to the last section of
`archive/ROADMAP-progress-log.md`; when it fails, replace it with a task or a
**Found while working** line. The task text for each id is in
`archive/TASKS-done.md`.

**Windows 11 observations before the current fixes (2026-12-16).** The
desktop used 100 % scaling and the laptop 150 %. The second portrait
monitor was untested. The reports did not distinguish machines for each check.

- Desktop takeover restored Explorer icons on exit. No duplicate icons,
  layering problems or blocked taskbar clicks were reported. Right-clicks
  opened the menu at the pointer. The desktop menu showed black icon
  backgrounds in both themes and duplicate commands. File menus looked fine.
- Win+D and the taskbar button caused a slight flicker in spaces. Two
  consecutive Win+D presses never restored open windows with Plinth running.
  Closing Plinth restored normal behavior. Hovering caused no flicker.
- In the scrolled Downloads lens, title and status bars, column headers,
  and the first and last visible rows opened the expected menus. Navigation,
  title paths, live file sizes, icons and sorting worked without reported
  freezes, stale entries or duplicates. Double-click folding worked and
  appeared to preserve size. Compact bars and hover opening were untested.

**Lens sessions (Windows 11, 100 %, Transparency effects on, scratch config,
on the lens recipe's hand-made lens over a throwaway folder).** The first
session's rows are done (2026-11-15, Z5a). W27, W35, W39, W42-W44, and B37
are the second; a row that needs a setup this machine lacks (Windows 10,
150 %, transparency off) is recorded as not covered and left for a machine
that has it.

| Id | What to check |
|----|---------------|
| Settings search (D26) | **[needs human]** At 100 % and 150 % in both themes, press Ctrl+F and try “hover”, “compact”, “export” and a lens setting. Use arrows and Enter or click a result. Check that the correct page opens and the field is in view, including a disabled inherited field. Esc in search clears the query and keeps pending edits. |
| Startup icons | **[needs human]** Start with ordinary shortcuts, a Downloads lens and a slow lens. Check the first animated frame for generic icons, startup responsiveness, tab visibility and early Hide or Exit. |
| Show Desktop restoration | **[needs human]** With two ordinary windows open press Win+D twice without clicking. Repeat with the taskbar button. Check the first transition for flicker, the second for restoration, and Alt+Enter for immediate placement above the space. Test with takeover on and off, including opening Settings during Show Desktop. After an Explorer restart verify the spaces stay below ordinary apps. |
| Restack breaker | **[needs human]** With a build that has the breaker and a borderless fullscreen game in front (Crimson Desert showed constant flicker in 0.4.2), press Win+D and leave the desktop up. If spaces start flickering, check that it stops within about five seconds and that one notification names the game without taking focus. During a game's Do Not Disturb it waits in the notification center. Check that spaces settle at the next window switch after 30 seconds and that a second trip in the same session shows no notification. Check that startup with many spaces and repeated show/hide never trip it. |
| Desktop menu transparency | **[needs human]** With takeover on in light and dark, compare the backgrounds and dark details of desktop menu icons with Explorer's classic menu. Check item menus and submenus too. |
| Combined desktop menu (F-14, F-52) | **[needs human]** With the installed build and takeover on, right-click the desktop with spaces visible and then hidden. Check that New space, Plinth settings and Hide or Show spaces appear once each, work, and leave Explorer's submenus usable. With takeover off, confirm Explorer still offers Plinth's registered commands. |
| Drawn shadows (part script) (D15) | Windows 11 with "Transparency effects" on, at 100 % and 150 % (O2 and O3 ran at 125 %), over Acrylic and Blur as well as Solid: the shadow reads as a soft shadow, not a box. With "Transparency effects" off, Solid at 16 px shows a drawn shadow while 4 and 8 px keep DWM's own; Windows 10 casts one at every radius. On a machine with a desktop host, `--placement desktop-*` casts none (O2 could not cover that here). Roll, Fly, Bounce, and CRT move and crop the shadow with the space; Fade, Dissolve, Gradient, Pixelate, and Burn fade it out to nothing with no ghost box left. Settings > Appearance: "Show shadow" greys "Shadow size" and "Shadow opacity"; Size (2–48 px) and Opacity (0–100 %) preview live and Cancel restores. `--debug` → Windows: "Outline every shadow window" draws a 1 px magenta box around each one, "Hide every shadow" hides them for the session, the "Shadow settings" box edits and saves the three settings (reflected in an open Settings window, kept on Cancel), and the Windows table lists each `PlinthShadow` below its space. The structure and the pixels (one per space, z-order, rect, ex-styles, click-through, Clear/desktop/layer, show_shadow off, a per-space size, half the setting beside and three quarters below, both falloffs to 0, the drop band, the corner, opacity 0, and the Solid cut-out) passed O2 and O3 on 2026-10-27 at 125 % on the composition path (`archive/ROADMAP-progress-log.md`). |
| Animation refactor | The 2026-10-19 animation and painter refactors change no pixels, so check that everything looks as before, at 100 % and 150 %, on Acrylic and Solid: every effect on hide, show, Delete, and Fold, and Gradient, Roll, and Fly from each edge (Automatic: Roll and Gradient from the top, Fly to the nearest edge); Pixelate, Dissolve, and Burn at detail 1 and 10; the debug window's preview on one space and on all, pressed twice mid-way, its Kind box named Startup, Delete, Fold, and slow motion; exit plays every space out in reverse reading order. Items, labels, check boxes, the focus rectangle, the rename box, the lock glyph, and the settings highlight sit where they did; the drag image, the debug badge on the window icon, and the zoom pop-up look as before. |
| G1-G3 (part script) (D26) | With `--on-top` at 100 % and 150 %: open Settings on a space, then click other spaces in the scopes pane. Each outline fades in quickly, holds about a second, and fades out, with no flash and no outline left behind. Click a second space mid-fade: the first fades out while the second fades in. Fold and unfold a space while it is highlighted, and hide all spaces mid-fade; nothing sticks. With Windows' "Animation effects" off, it switches as before. With no highlight showing, idle CPU is as before. |
| G4, G5 (D26) | In light and dark at 100 % and 150 %, on every page of every scope: each heading's fields sit on one rounded card with hairlines between rows. Labels, check boxes, sliders and their marks, swatches, text boxes, and drop-downs show the card's color behind them, with no body-colored boxes. Notes under a field are grey and sit close under it. Disabled rows still grey out. Switching dark mode while the window is open repaints the cards. Tab order is as before. |
| Lens size (D29) | At 100 % and 150 %, on an icon-view lens on a throwaway folder: add and delete files in Explorer, past a full view and down to none, browse into a subfolder and back, press F5, and restart: the lens never changes size, its items flow to its width, and it scrolls. A new lens opens at the New spaces page's size. Fit to contents is unavailable. Turn on "Resize to fit when contents change" on its Folder page: nothing moves until a file is added, then it grows, and it shrinks when one is deleted. Cancel puts the choice back. With it on for New lenses, a new lens sizes to its folder. |
| Settings regroup (D26) | **[needs human]** In light and dark at 100 % and 150 %, check that Plinth has the app settings and All spaces has shared space and lens behavior. Navigate with mouse and keyboard, check the header, banner, tab order, scrolling and Delete space. On an appearance page try Customize, Copy from All spaces, Restore default look and Cancel. Check the accent dot, spacing, padding and unchanged app color mode. |
| Behavior overrides (D12, D36) | **[needs human]** Change All spaces → Folding to Hover with Compact when folded. Check a following space, lens and tab group. Customize one space’s animations and another’s folding. Verify independent Apply, Cancel, restart and Follow All spaces, including an older profile with explicit folding choices. Check shared startup order and delay. |
| Text size (space paint) | At 100 %, 125 %, and 150 %, in light and dark: item labels in a space under Match Explorer's display are as large as Explorer's desktop labels beside them, and so are Small icons, Details, Tiles, and Content beside the same folder in Explorer; titles, the status bar, and the Back and lock glyphs fit their bars. One- and two-line labels are not cut off, the highlight hugs them, and renaming an item and a title lines up with the text. At 100 % nothing changed. Drag a space between monitors of different scale: its text resizes with its icons, and the drag image matches. With takeover on, the layer's labels match Explorer's. Icon size and Label size still change only their own. |
| Check box size and position (F-41) | With Explorer's item check boxes on, at 100 %, 125 %, and 150 %: select an item in a space, and point at an unselected one, beside the same folder in Explorer: the check box is as large as Explorer's, ticked or not, in every view and at any icon size (Settings' icon size, Ctrl+wheel). An unticked box's border is a crisp 1 px line and the box is as large as a ticked one. It sits where an Explorer window's does: in the icon views, in the highlight's top-left corner at any icon size; in the other views, as far from the highlight's left edge, centered in the row, and in Details as close to the icon. Clicking the box still toggles it, in every view and with Details scrolled sideways. With takeover on, the layer's check boxes are as large as the desktop's own (takeover off) and on the icon's corner as they are, at every desktop icon size. Dragged to a monitor of another scale, a space's check boxes resize with its text. |
| Settings tidying (D26) | In light and dark, at 100 % and 150 %: cards have the same room above their first row as below their last; greyed check boxes and buttons have grey text and do not jump when they are enabled; the corner slider's marks (None, Windows 11, Round, Max) and the badge slider's are whole; a hotkey already in use shows its error under its own field. |
| Page switching | In dark and light, at 100 % and 150 %: click through every page of every scope, by mouse and with the arrow keys. Each page appears in one step, with no blank frame or flash of the window body and no card drawn before its controls; a page taller than the window still starts at its top. With `--debug`, the console shows a "settings: switched page" line per switch; note its elapsed_us before and after this change if you can. Open a space's Items page, switch away before its icons load, then back: the icons are there. Edit a field, switch pages, then Cancel and OK: both still work, and Settings reopens on the last page. |
| S12 (part script) (D16, D26) | On a space's page, at 100 % and 150 %, in light and dark: double-click the name: an edit opens over it with the name selected. Type, then Enter: the top line, the scopes pane, and the space on the desktop show the new name, and the window stays open. Esc in the edit keeps the old name and the window open, and neither key presses OK or Cancel. Click elsewhere in the window, or press OK, while editing: the typed name is kept. Clearing a lens's name puts its default title back. Double-click the icon, once with the edit closed and once with it open: the picker opens over the settings window each time, an open edit stays open behind it and has the focus again afterwards, and a choice shows at once on the top line, in the scopes pane, and on the desktop. While the picker is open, typing goes only to the picker, and after it closes other apps get their keys (nothing stays captured). A single click on the icon does nothing; the cursor over it is a hand and its tooltip says "Double-click to change the icon. Takes effect right away.", dark in dark mode. A space with no icon: double-click the +, pick one, and it replaces the +. With an icon set still downloading, the picker opens once it arrives, while the page shows. Cancel afterwards keeps both changes, and Ctrl+Z undoes the rename. All spaces' top line does not edit and has no icon. The edit holds only the name, not the page after it. |
| S11 (D16, D26) | In light and dark, at 100 % and 150 %: a space with an icon shows it in the scopes pane in place of its kind's symbol (decided 2026-11-05: the icon replaces the symbol), and on its page's top line left of its name, aligned with the text. A space without an icon keeps its kind's symbol in the scopes pane, laid out as before, and shows an outlined + on the top line. The top-line icon takes no click yet (S12). All spaces' top line has no icon. Change a space's icon from the desktop while Settings is open: both places follow; an icon set that finishes downloading while Settings is open fills in. Switch dark mode: the icons redraw in the new text color. |
| C22 (D16) | With the icon set downloaded, at 100 % and 150 %, light and dark: spaces titled "Email & Communication", "Artcraft", "Web Browsing", and "Stuff", each with no icon. The “Suggest icons” button in Settings > All spaces > Space icons asks once, naming three spaces; the first three get a mail, paint brush, and globe icon, and "Stuff" stays bare. Ctrl+Z takes all three away in one step ("Undo Suggest icons"), and redo puts them back. A space with its own icon keeps it, and a lens without one keeps its folder's icon. A space titled "Playing Cards" keeps its playing-cards icon, not a play icon. With "Icon downloads" set to "Never" the button is greyed; with "Ask first" and no cached set, clicking it asks before downloading, then suggests. |
| C17 (D3) | Delete a space holding two dropped shortcuts and one Shift-dropped file, from the space menu and from the settings header. The prompt names both choices, with "Move to the desktop" the default; Enter moves them to the desktop as before; "Delete them" puts the two shortcuts in the Recycle Bin and leaves the Shift-dropped file where it is; Ctrl+Z brings the space back with both shortcuts, and Ctrl+Y deletes it again; Cancel and Esc change nothing; a lens and an empty space ask as before. With a shortcut held open so it cannot be recycled, "Delete them" keeps the space. `--debug`'s "Delete all spaces" still asks once and leaves nothing to undo. |
| Rail groups | At 100 % and 150 % in light and dark, verify Plinth has no group titles and other scopes open with all groups expanded. Click a title twice to collapse and reopen its group. The caret should follow without changing the page. Collapse the active group and check that its selected row clears. Switch scopes and check that Appearance stays collapsed. Up and Down should skip titles and expand a collapsed group when entering it. Reopen Settings and check that groups start expanded. |
| Dark scroll bars | In dark mode, at 100 % and 150 %: every scroll bar is dark, with no white track. Settings: a page taller than the window (G10), the scopes pane with enough spaces to scroll, and the open list of a font family drop-down. Debug window: the section pane, the section list, a long readout (Model or Diagnostics), the console, and an open family list. The installed-apps picker's list and the icon picker's set drop-down. Switch to light mode with each window open: every bar turns light again. The debug readouts' borders still look right in both modes. |
| Debug table headers | With `--debug`, at 100 % and 150 %, in dark mode: the column headers of the console and the Spaces table are dark with light titles, the strip right of the last column too, and a title still highlights under the pointer and resizes by its divider. Switch to light mode while the window is open: every header turns light with dark titles, with no stale dark background or text; switch back and they turn dark again. Open the window in light mode, then switch to dark: same result. |
| G10 (part script) (D26) | At 100 % and 150 %, in light and dark, on Theme & colors, Icons & labels, and Animations (at 150 % on a 1080p screen they are taller than the window): a scrollbar shows while the page does not fit; dragging it, its arrows, the wheel, and PageUp/PageDown/Home/End (with a check box or button focused) reach every group; the cards and hairlines scroll with the controls, with no card or seam left behind; switching pages starts the next page at the top; a short page has no scrollbar; the OK/Cancel/Apply bar is always on screen. **[needs human]** Hover over a closed drop-down without clicking. Each wheel notch selects one item and the page stays put. Over a slider the page scrolls and the slider stays put. An open list scrolls itself. With a drop-down, a text box, or a slider focused, PageUp/PageDown/Home/End still work that control as before. |
| G13 (D26) | On a settings page taller than the window (Theme & colors, Icons & labels, or Animations at 150 % on a 1080p screen), in light and dark: Tab and Shift+Tab through every control: each one scrolls into view with a small margin as it is reached, the cards and hairlines scroll with it, and the wheel, the scroll bar, and PageUp/PageDown/Home/End still work. |
| Font pages (F-68) | At 100 % and 150 %, in light and dark: All spaces lists Fonts under Look; a space does not. The page has a card per role with Family, Size, and Weight, and scrolls (G10) where the screen is short. Give Space title another family, size, and weight; every space's title bar follows at once, and so do Item label, Details (Details, Tiles, Content), Placeholder, and Zoom. Cancel puts every change back; OK or Apply keeps it, and a restart still shows it (the config gains a `[typography.<role>]` table only for changed roles). "Reset to defaults" resets every card. A config with a `[typography.body]` table from 0.3.0 loads, and Settings and the dialogs use the default font. Hand-edit a config to a size of 12.5 and a family that is not installed: both drop-downs show those values, and picking another entry shows the right one. With `--debug`, apply a session font in the Debug box, then change the same role in Settings: the Debug override stays in force until "Reset to saved fonts". |
| G11, G12 (F-68) | With `--debug`, the Typography section lists every role. **[needs human]** Hover over a closed drop-down and wheel one notch each way. Its selection steps once per notch and the page stays put. The wheel scrolls the page outside controls and scrolls an open list itself. Change Body to another family and size: nothing changes until "Apply fonts", which lights up and the status line says there are unapplied changes. Press it: the Debug window takes the new font in place, still on Typography at the same scroll, with no flicker of a closed window; reopen Settings and a picker, and each follows. Arrow through an open family list: nothing applies until Apply fonts. Give Space title another family and apply: every space's title bar follows at once, and so do item labels, Details cells, and placeholders when their roles change; the label-size setting still scales item labels. Choose a size at either end of the list; text stays inside its row and window. "Reset to saved fonts" returns every role to the saved fonts, and the status line says so. Switch Language to the pseudo one: both sample lines gain accents and brackets, and Settings and the Debug window still lay out. |
| B44 (part script) | Release build, scratch config, with the icon set downloaded: F2 on a space and click its icon. The picker opens within about half a second with its first page of icons drawn; scrolling to the end of the grid and back stays smooth; a search draws its results within a moment of each key (the remaining per-key cost is B47 and B48). With five or more spaces that have icons, Settings opens with their icons in the scopes pane and header at once. At 150 % the icons are sharp, and after Windows switches between dark and light they redraw in the new color. |
| B47 | Open the icon picker: type "arrow", one letter at a time, then delete it: the grid follows each key; switch sets if there are two. |
| B48 | Open the icon picker, search "arrow", clear it, and search "arrow" again: the second time the icons are there at once; every cell shows its own icon, never another's, after switching sets and searching. With `./scripts/dev.ps1 -Release -Verbosity 1`, search "a", clear it, search "a" again, and close: the second "a" adds nothing to the "icon picker: drew icons" count. |
| S9, S10 (part script) (D16) | On the desktop at 100 % and 150 %: outside a rename, the icon shows no hand and a click does what the title bar does. F2 on a space, then hover the icon: hand and hover fill. A click opens the picker in front, with the rename still showing behind it. Search "pho", pick an icon, then OK: the icon changes at once, and you can type more of the name and press Enter. Esc in the picker changes nothing. "Automatic" and "No icon" work; a space without an icon shows the placeholder. Clicking in the picker never ends the rename. With downloads declined, the picker opens with the note and its two buttons. |
| Flames follow | With Startup and Delete set to Burn at 1000 ms (or `--debug` at ¼×), change a space's rect while it burns: move or resize it in Settings and Apply mid-hide, and change the display layout mid-show. The flames stay on the space's burning edge at its new place, never left where it was; a resized space's flames stand on its new edge. No flame window is left after the burn ends. |
| Frame clock | On a 60 Hz and a 144 Hz display, and on a space moved to a second monitor with another refresh: Roll, Fade, Fly, Bounce, CRT, and Burn on hide and show at 1000 ms are smooth, with no hitch or jump; `--debug` at ⅒× speed is smooth too; hiding during the startup stagger, and the hotkey twice mid-animation, behave as before. With no animation running, Task Manager shows no "frame clock" thread busy and idle CPU is as before. Lock the session mid-animation: it finishes, and the app stays responsive after unlocking. |
| No DWM shadow (part script) | Windows 11 with "Transparency effects" on, Acrylic, Blur, and Solid at 4 px and 8 px corners, at 100 % and 150 %: a space at rest has smooth rounded corners with no shadow; Fade, Dissolve, Gradient, Pixelate, and Burn on hide, show, and Delete leave no ghost box or outline at any point, and nothing pops off at the end; Roll rolls to a 1 px line with nothing left around it; CRT and Fly look as before. With "Transparency effects" off, spaces keep DWM's corners as before. |
| Flames under apps (part script) | Without `--on-top`, with a space partly covered by an app window (an editor, a browser): Burn on hide, show, and Delete draws its flames over the space but under that app, never over it, including where the flames rise past the space's top edge; an uncovered space's flames still show in full. Switching to another app mid-burn keeps the flames under it. |
| Window icons (part script) | At 100 % and 150 %, with the taskbar shown and auto-hidden: the settings window's taskbar button and Alt+Tab entry show the Plinth icon, sharp, and its title bar the small one; `--debug`'s window shows the same icon with a white bug on an amber disc in the bottom-right corner, in all three places, also on the first start of `./scripts/dev.ps1 -Settings --debug`, when both open during startup. Move the debug window to a monitor with another DPI: the icon still shows. The tray icon looks as before. |
| Border settings (part script) | Settings > All spaces > Border & shadow: "Border thickness" from 1 to 8 px thickens the border evenly on every side, at 100 % and 150 %, on Acrylic with Windows corners and on Clear at 16 px; the slider greys out with "Show window border" off. The border is white in dark mode and black in light mode, also with custom text colors. "Border color" set to Windows accent colors it with the accent; set to Custom, it starts from the border on screen and "Custom border color" changes it live. "Border opacity" works with all three, and Cancel undoes every change. "Use Windows accent color for the selection" leaves the border alone. A customized space keeps its own border while All spaces changes. Old configs load with a 1 px border, as before. |
| Painted border (part script) | With "Show window border" on, at 100 % and 150 %, on Acrylic, Blur, Solid, and Clear, with Square, Small, and Windows corners: the border sits on the window's edge and follows its rounded corners with no gap or cut-off corner, as close to DWM's old border as you can tell. Fade, Dissolve, Burn, and Pixelate on Startup and Delete: the border fades, dissolves, burns, and pixelates with the space and no outline is left. With the border off, none shows. Windows 10: a square border. The zoom pop-up looks as before. |
| Blank space at startup | With Startup set to Roll, "One after another", and `--debug`, start Plinth ten times: the debug window opens first, then the spaces roll in one after another, as they do without `--debug`, and every space shows its title, tint, and items, with none left blank (blur only) until hovered. The same with Startup set to None. Restart right after signing in and after a display or GPU driver change too: with `--debug` at Debug level, a "direct2d target lost" line is followed by a full repaint of that window. |
| F-61 extras (part script) | With `--debug`: the Spaces table follows moves, folds, locks, and renames within a second; "Clear the icon cache" redraws every icon without gaps; "Save now" writes the file at once; Input → "Log events" logs one line per click, key, wheel, and drop and none for pointer moves; Input → State follows a selection and a hover; each "Mark the log" adds the next numbered line; Simulate → "Windows Animation effects changed" re-reads the switch. |
| X20 (part script) (F-61) | Debug → Simulate: "Windows theme changed" repaints the spaces and the settings window; "Explorer restarted" re-adds the tray icon and, with takeover on, re-hides Explorer's icons; with the config read-only, moving a space shows B29's one "could not save" box, and after Exit the file is writable again; "Crash now" with takeover on ends Plinth and the watchdog brings Explorer's icons back within a few seconds, and a debug build's console shows the panic line. |
| X19 (part script) (F-61) | Debug → Takeover, with takeover on: the toggle off brings Explorer's icons back at once and they stay back past the 5-second health timer; on hides them and draws the layer; Re-sync picks up a file added to the Desktop folder; State shows the watchdog running while takeover is on; the saved config's `take_over_desktop` is unchanged afterwards. |
| X18 (F-61) | Debug → Animations: every effect, played on a space at ¼×, leaves and comes back in place; pressing Play again mid-way turns it around; hiding the spaces from the tray mid-preview keeps them hidden; the other spaces and the model do not change. |
| Play on all spaces (F-61) | Debug → Animations → "Play on all spaces" plays the chosen kind on every space at once at the chosen speed, each leaving and coming back in place; pressing it again mid-way turns them all around; with the spaces hidden from the tray, nothing shows. |
| X16 (F-61) | Debug → System: switching Windows between dark and light, changing the accent, and turning off transparency each show within a second; selecting an item turns on Watch selection; a rename turns on Editing; Hotkeys says which bindings registered. |
| X14 (part script) (F-61) | Debug → Windows: "Keep spaces above other windows" lifts the spaces above Notepad and off drops them back to the desktop; the Windows table lists every space, the tray's controller window, and the debug and settings windows in z-order, and follows a space moved to another monitor; the Monitors table matches Windows' display settings. |
| X12 (F-61) | Debug → Diagnostics: the Build, Model, Resources, and Updates values look right and Resources ticks once a second; creating and deleting spaces moves the counts; "Copy diagnostics" pastes into Notepad as a readable report. |
| X10 (part script) (F-61) | Debug → Config: the Configuration and Storage readouts match `--config` ("scratch", or "real" without it); "Write the configuration to the log" shows every space in the console; both Open buttons open the folder in Explorer. |
| X9 (v0.3) (part script) (F-61) | Debug → Spaces: Unfold, Unlock, Refresh, and Prune each do what they say on folded, locked, and stale spaces; a 1000-item stress space opens and scrolls smoothly, and "Delete all spaces" removes it. |
| Delete stress spaces (v0.3) (part script) (D14) | Debug → Spaces: make a 50 and a 200 stress space and rename a third; Delete stress spaces asks "Delete 2 stress spaces?" with 250 items, then removes those two with their shortcuts in the Recycle Bin and none on the desktop; the renamed one stays; the button greys once none are left. |
| X8 (v0.3) (part script) (F-61) | Debug → Spaces → "Create test spaces" opens four spaces in a row beside the existing ones, titled Test: Apps, Tools, Places, and Web; every shortcut opens what it names (the Tools ones show the test text); a second press makes four more without overlapping; then "Delete all spaces" removes them and leaves nothing on the desktop. |
| X7 (v0.3) (part script) (F-61) | With three spaces holding dropped `.lnk` files and shortcuts to dropped plain files, Debug → Spaces → "Delete all spaces" asks once with the right counts and the scratch config's path; Cancel changes nothing; OK plays each space's Delete animation; the stored shortcuts are in the Recycle Bin, every dropped plain file is where it was, and nothing new is on the desktop. Started without `--config`, the question shows the real-configuration warning (press Cancel). |
| X5 (part script) (F-61) | With `--debug`, the rail lists "Windows" with a "Show spaces" check box that hides and shows the spaces and follows the tray's Hide/Show within a second; closing the window and choosing the tray's "Debug…" brings it back with the earlier log; without `--debug` the tray has no "Debug…"; the window themes dark and light, resizes (the console grows), and stops at its minimum size; Tab moves between controls. |
| X4 (F-61) | With `--debug`, the window opens with the console already holding the startup lines; moving a space adds lines live; Level Trace shows trace lines and Info stops new debug ones; Filter, Pause and resume, Auto-scroll, Clear, Copy (paste into Notepad), and "Save log…" work; a `-Release` build shows the log with no console window; without `--debug` nothing opens and stderr logs as before. |
| C2 (F-29) | With "Use Windows accent" on, the selection takes the accent (and the border, with "Border color" set to Windows accent), and they follow it live when it changes in Windows Settings, also with "Automatically pick an accent color from my background" and a wallpaper slideshow; switching wallpapers with an unchanged accent causes no flicker. |
| C3 (F-30) | Switching "Settings and menus" between Dark and Light repaints the open settings window and the next popup menu. The selection bar and marked dots, and the color picker's selection ring, take the Windows accent (a lighter shade in dark mode, a darker one in light mode, readable in both) and follow an accent change in Windows Settings while the window is open. |
| C4 (part script) (F-34) | "Start Plinth when you sign in" adds and removes the `Run` value, and Plinth starts at sign-in. |
| C5 (F-48) | The "Item preset" dropdown shows both entries; "Custom" enables the icon size and spacing fields under it and the icon size takes effect; "Match Explorer's display" greys them. |
| C7, P59a (part script) (F-18) | Each hotkey fires once bound; a conflicting binding is reported beside its field and the window stays open; clearing a binding stops it. With two bindings set, change the first to free keys and the second to keys another app holds, then Apply: only the second field reports, and both old shortcuts still work (Cancel keeps them; correcting the second and Apply again takes both). Swap two bindings' keys and Apply: each shortcut now runs the other action. Give a binding the keys another binding keeps: the field you changed names the other action, and nothing changes. |
| C8 (script) (F-17) | A space created from the space menu, the tray, and the hotkey uses the configured title, size, lock state, icon, and view (set the New spaces page's Show as to List with the status bar on); a locked new space keeps its size and scrolls. |
| E1, E2 (part script) | `plinth.exe` shows the icon in Explorer's small, medium, and extra-large views and the version under Properties > Details; the tray, settings title bar, and Shift+right-click desktop verb show the icon at 100 % and 150 %. Run with `./scripts/dev.ps1 -RealConfig` so the desktop verb is the installed build's. |
| E5-E7, E10-E12 (v0.3) (part script) | Covered by the R12 dry run (installer, uninstall, the watchdog in the zip, update from one release to the next). |
| F-45 automatic install (v0.3) (part script) | Installed build with a feed: turn on both update toggles; after a check finds a newer release, the tray shows "Restart to update to X"; 10 minutes without input (no full-screen app) installs silently and Plinth comes back with the same spaces, with takeover on the desktop icons are never left blank; the tray entry installs at once with a progress window; a portable copy greys the install toggle. |
| Update install failure (v0.3) (part script) | Installed build with a feed and a newer release: in PowerShell set `$env:TEMP` and `$env:TMP` to a missing drive (`Z:\none`), start `%LocalAppData%\Plinth.App\plinth.exe --hidden`, then "Check for updates…" → "Update and restart": Plinth quits, comes back hidden on the old version with the same spaces, and a "Plinth was not updated" box in front of other windows names the error. With takeover on, the desktop icons are never left blank. |
| F1-F5 (v0.3) (part script) | F2 with no item selected renames the space title, with one selected the file; Alt+Enter opens Properties, or Settings with nothing selected; Enter opens the item; Esc clears the selection and still closes an open menu; Shift+Delete bypasses the Recycle Bin. With takeover on, Delete and Shift+Delete on one and on several selected loose desktop icons do the same, and the icons leave the layer at once. |
| F9 (script) | With "Snap resized spaces to whole columns and rows" off, a resize keeps the dragged size (still snapped to `snap`). |
| F14 (part script) (F-51) | The color picker opens from a Colors-page swatch and a space's color menu; on Windows 11 22H2+ it is acrylic, else opaque, rounded and bordered in both modes; the square, hue, and opacity sliders drag smoothly; a swatch click selects and a double-click applies; typing `#3B82F6`, `rgb(59, 130, 246)`, or `217°, 91%, 60%` switches the radio button and the color, invalid text shows a red message and is dropped on leaving the box; Ctrl+V pastes, the copy button and Ctrl+C copy; the eyedropper samples any screen pixel live, a click keeps it and Esc or a right click cancels; Current goes back; the title strip drags it; it is sharp at 100 % and 150 % and after moving to another monitor; recent colors survive a restart and a settings Cancel; Apply, Cancel, the X, Enter, and Esc behave and the settings window does not hang. |
| G1, G3 (part script) | On the desktop shell: typing selects by prefix and the buffer expires; Home/End/PageUp/PageDown scroll; arrows move the selection, Shift extends, Ctrl moves only the dotted focus rectangle and scrolls it into view. |
| G5a (v0.3) (part script) | Right-drag an item out of a space onto the desktop and into an Explorer folder: the drag shows the same translucent icon image a left drag does (not the shell's large opaque one), also for a multi-item selection and from the taken-over desktop; the shell's Move / Copy / Create shortcut menu appears and each choice works; a right click without moving still opens the item menu. |
| G5b (v0.3) (part script) | Right-drag a file and a `.lnk` from Explorer onto a normal space: Plinth's Move here / Create shortcuts here / Cancel menu appears; "Move here" moves the `.lnk` in and makes a shortcut to the file, which stays; Cancel leaves both alone. Onto a lens: Move here / Copy here / Create shortcuts here / Show here without moving (greyed) / Cancel, and each enabled entry does what it says in the lens's folder. |
| G5c (v0.3) (part script) | Right-drag a file and a `.lnk` from Explorer onto a space and choose "Create shortcuts here": the space gets a working shortcut to the file and a copy of the `.lnk`, and both originals stay; the same on the taken-over desktop opens a new space holding them. |
| Right-drop greying (v0.3) | Right-drag a file onto a normal space from a source that offers only copy (a file on a read-only share): "Move here" is greyed and "Create shortcuts here" works; onto a lens, "Copy here" and "Create shortcuts here" work. From Explorer every entry is enabled but a lens's "Show here without moving". |
| C21a (part script) (D3) | Drag a plain file, a folder, a `.lnk`, and a mixed set of them from Explorer onto a normal space. The cursor shows a link over the space for a plain file and a move for `.lnk` files only. Each plain file and folder gets a working shortcut, named as Explorer names it, and stays where it was; each `.lnk` moves in; one Ctrl+Z takes the lot back. Shift and Alt keep every original. A file from a lens dropped on a normal space gets a shortcut and stays in the lens. An item dragged between two normal spaces moves, with and without Shift. A `.lnk` dragged from a USB stick is copied in and stays on the stick. From any source at hand besides Explorer (7-Zip, Total Commander, a browser's downloads), no source file is ever deleted. |
| H5, H4 (part script) (F-46) | Panes, hairlines, dimmed rows, and keyboard movement in both modes; a space is greyed until customized, then edits apply to it alone and Cancel restores; the switch off and on restores custom values; a menu edit with the window open survives Cancel; an old config with per-space `icon_size`/`tint` opens customized; the highlight outline is visible on Clear and Solid, and on Acrylic with Windows corners (border on and off, 100 % and 150 %) its corners are round, following the window's |
| I8 (v0.3) (script) | With takeover on, creating, renaming, and deleting a desktop file updates the layer within about 150 ms; so does editing one in place whose icon is its content (save a new picture over a desktop `.png`, or re-point a desktop shortcut to another app), with no restart. |
| New space placement (script) (D10) | With a few spaces in a row at the top of a monitor, New space from the space menu, the tray, the desktop menu, and the hotkey each opens to the right of the row, its top in line, with the same gutter as the others; with the row full to the screen edge it goes to the next row or under all of them; it never covers another space; on a second monitor it opens on the monitor of the click or the pointer; on an empty monitor it opens near the top-left corner; on a 150 % monitor the gutter looks the same. |
| Desktop menu (v0.3) (part script) (F-14) | With takeover on, right-click an empty spot of the desktop: New space, Plinth settings…, and Hide/Show spaces sit above Explorer's desktop menu; each Plinth entry works; View, Sort by, Refresh, New › Text Document, Paste, Display settings, and Personalize work, and the layer shows the result; the Menu key and Shift+F10 with nothing selected open the same menu; a right-click on a loose icon still shows its item menu, and on a space the space menu. Run elevated once too: the menu still shows New, Display settings, and Personalize below the Plinth entries, with masked icons and no separator dangling under Hide spaces; with `-Verbosity 1` any fallback logs a warning naming the step that failed. |
| C9 (part script) (F-52) | With the app running (not elevated; `./scripts/dev.ps1 -RealConfig` so the entries are real), right-click an empty spot of the desktop: "New space" and "Plinth Settings" sit above Explorer's entries. "New space" opens a space on the pointer's monitor; "Plinth Settings" opens the running instance's window instead of starting a second copy. With the spaces hidden, "Show Plinth spaces" appears, and hiding/showing updates the menu. After a clean exit all three are gone. |
| Takeover default (D8, F-01) | **[needs human]** On a clean Windows profile, launch with no config. Check that desktop items appear once, the taskbar takes clicks and exiting restores Explorer. Clear Take over the desktop on Settings > Plinth > Desktop integration and Apply. Verify Explorer takes over immediately and stays in control after relaunch. Check an upgrade with the setting already off. |
| Welcome (D56, F-104) | **[needs human]** On clean Windows 10 and 11 profiles check light and dark at 100% and 150%. Both options start unchecked. Enter keeps icons in place, once each. Escape and close discard checks. Try each opt-in separately and verify the Run entry and update setting. With a redirected Downloads folder, create the starter layout and check Apps is empty, Downloads is live, and no files move. Delete both spaces, relaunch and verify no welcome or spaces return. Check a saved DeskSpace profile skips setup. |
| Fresh appearance (D56) | **[needs human]** On the starter layout and a new space check room for drops, compact folding with Roll, Fade on show, hide and delete, no motion with Windows animation disabled, and a scroll bar revealed by hover or focus in an overflowing lens. Compare a saved profile before and after upgrade. |
| P31 (part script) | With the installed Plinth running, run `./scripts/dev.ps1` and exit it. The desktop menu still shows the installed build's entries, and they still work. |
| P36 (v0.3) (part script) (one instance) | Start Plinth, hide its spaces, and start it again from the Start menu: the spaces show and no second tray icon appears; Task Manager lists one Plinth process. With the installed build running, `./scripts/dev.ps1` still starts beside it, and each one's Show spaces reaches only its own spaces. Installing an update over a running instance still relaunches it (with R12). |
| Menu at the click (v0.3) (part script) | With takeover on and "Auto arrange" off, right-click an empty spot far from other icons: Paste (after copying a file) and New › Text Document each put the new icon at the click, not in the next free slot; a space's item menu commands (Open, Properties, Delete) work as before. If Explorer ignores the point, record it here. |
| New on the desktop (v0.3) (part script) | With takeover on, right-click an empty spot of the desktop: New › Folder, and New › Text Document with extensions shown and hidden, each make the item and open Plinth's rename box on it, with "New folder" (or the base name) selected; typing a name and Enter names it; Esc keeps "New folder"; a second New › Folder gives "New folder (2)" its own box. Paste and View › Refresh open no box. With takeover off (`--layer` only), Explorer's own box shows, as before. |
| Layer rename (v0.3) (part script) | With takeover on, a loose desktop icon renames like a space item: F2, a slow second click, and "Rename" on its right-click menu each open the rename box on the icon (the base name selected when extensions show); Enter renames the file, which stays selected and in place; Esc and a click elsewhere behave as in a space; Ctrl+Z in Explorer undoes it. |
| Layer presses (part script) | With takeover on, top-level and with `--placement desktop-*`: Ctrl+click and Shift+click on loose desktop icons add to the selection; a plain click on empty layer space clears it; a click on another app keeps it; a click on the layer during a rename commits the rename. |
| Taskbar repair | With takeover on, use the PC normally with `--debug` open for a while (full-screen video, games, Win+D, switching monitors). If the log ever says "a taskbar was under the desktop layer; sank the layer below it", the taskbar takes clicks again within 5 seconds and the spaces still take clicks and drops; record the logged foreground window in `CONTEXT.md` section 10. "sinking the layer did not help" means the repair failed: replace this row with a task for one layer per monitor. |
| Hosted layer order (script) | With `--placement desktop-*` and takeover off, turn takeover on from Settings: the loose desktop icons appear and every hosted space stays visible above them and takes clicks; the same after a restart with takeover on. |
| L2 (v0.3) (part script) (F-50) | Not elevated, `./scripts/dev.ps1 -Verbosity 1`: a Start "Pinned" app, an "All apps" app, a Store app, and a taskbar app each land in a space as a working shortcut and stay in Start; Alt-dragging an Explorer file makes a shortcut and leaves the file; dropping a `.lnk` with Alt copies it; a plain drag of a file also makes a shortcut and leaves it, while a plain drag of a `.lnk` moves it in. |
| L5 (v0.3) (part script) (F-54) | Copy a file and a folder in Explorer; "New shortcut ▸ Paste shortcut" in a space (and from the Items page's + tile) makes two shortcuts and the originals stay; with nothing on the clipboard the entry is grey. |
| L6 (v0.3) (part script) (F-55) | "Add files…" on a space lists the standard Open dialog on the Desktop; picking a file and a `.lnk` gives that space a shortcut to the file and a copy of the `.lnk`, and both originals stay where they were; on a lens, the picked files move into its folder; Cancel adds nothing. |
| C21b (part script) (D3) | Copy a file, a folder, and a `.lnk` in Explorer and paste them into a normal space: each file and the folder gets a working shortcut, the `.lnk` is copied, every original stays, and the three are selected; the Undo entry reads "Paste 3 items" and takes them all back. Cut the same three and paste: the same, the cut ghosting clears, and the originals still stay. Cut an item in one space and paste it into another: it moves. Copy an item in a space and paste it into another: a copy of its shortcut appears there and the item stays. Paste onto a lens still moves (cut) or copies the files into its folder. |
| C25c (part script) (D34) | Until C25d draws them, a masked name shows as a bar of blocks and icons stay sharp. In light and dark: a space's menu has Privacy after Lock position, with Privacy mode and Hide from screen capture, each checked to match the space and undone by Ctrl+Z. Turn on Privacy mode: the space's names, Details cells, and group headers mask, and the title stays. Point at it: it shows at once; move off: it masks again after about half a second, and not while its menu or an item's menu is open. After arrow keys in it, it stays shown when the pointer leaves, while an item stays selected and until the next click anywhere; a rename in it keeps it shown while it is open. No item info tip shows over a masked space. The tray's Privacy mode, a hotkey bound in Settings > Hotkeys, and Settings > All spaces > Privacy > "Privacy mode for all spaces" mask every space and lens at once, never the taken-over desktop's icons; Cancel leaves that switch as it is, and it is off after a restart. A space's View page has a Privacy card with both switches; Cancel puts them back. |
| Drag and drop (v0.3) (part script) (F-36, F-37) | The move, copy, and link cursors (link over a normal space for a plain file); no `- Copy` left on the desktop after a drag out; the drag image over Explorer and over spaces; the in-space ghost. |
| Selection (part script) (F-41, F-42) | A space click focuses the desktop and clears its selection; check boxes in both Explorer modes; rubber-band and Ctrl+A. |
| Clipboard and rename (v0.3) (part script) (F-38, F-02) | Cut, copy, and paste, with cut ghosting and its clearing when another app takes the clipboard; F2 item rename. |
| Display (F-25, F-43) | Compressed/encrypted label colors; info tips; jumbo icons; per-monitor DPI on a mixed-DPI setup. |
| Mouse modifiers (part script) | Ctrl+click and Shift+click in a space toggle and extend the selection without first using the settings window or a menu. (Ctrl and Shift now come from the mouse message, not `GetKeyState`.) |
| F13 (part script) (F-25) | Under the default preset, Ctrl+wheel stops at 16 and 256 px; under Custom it changes the spaces (and, with takeover, the layer's icons) but not Explorer's; a space with its own Custom look keeps its size either way. |
| F-57 zoom pop-up | Still to check: the look in light mode and on the Blur, Solid, and Clear backdrops (Clear shows as Acrylic); the scale at 150 %, where the percentage should read 100 % at "Medium icons". |
| F15 (script) | Still to check: the icon-size slider and the Match Explorer preset leave every space's size alone; "Fit to contents" then fits a normal space to its items; Cancel after a slider preview leaves a never-resized space growing with new items again; moving a space to a monitor with another DPI still scales it (title bar included). |
| B28c (script) | Lock, fold, sort, and "Fit to contents" (space menu and the settings button) each repaint the space at once and survive a restart. |
| B29 (script) | Make the scratch config read-only (`attrib +r`) and move a space: one "Plinth could not save" box appears; a second move shows none. Clear the attribute and move again: the file is saved. Closing Plinth while it is read-only shows no box. |
| B30 (part script) | Overlap two spaces with different icon sizes, then sort or arrange the lower one: its icons land on its own grid. |
| Desktop drop (v0.3) (part script) (D7) | With takeover on, drag onto an empty spot of the desktop: a Start "Pinned" app, a Store app, an Explorer file and a `.lnk` (plain, Shift, Alt, and a right drag), a loose desktop file, and an item out of a space. Each shows a move/copy/link cursor, not "no", and opens a new space at the drop point holding it: a shortcut to the file, which stays where it was (a loose desktop file stays on the layer), the `.lnk` itself on a plain drop, and the item itself. Drop next to a space and near the taskbar: the new space keeps a gutter from both and never overlaps. Right drag, then Cancel: no space is left behind. |
| Spaces above the layer (v0.3) (part script) | With takeover on, press Win+D twice, switch tasks a few times, and hide and show the spaces: each space still takes clicks, the wheel, and a drag from Explorer or Start (no "no" cursor). |
| R3 | Nothing should change: shortcut arrows and other overlays look as before at every icon size; hover, click, double-click, wheel, and right-click in a space and on the desktop layer; the tray icon's click and menu; the settings window's controls and dark-mode colors; the color picker's swatches, sliders, hover, OK, Cancel, and Custom toggle. |
| B23 (part script) | Key routing should not change: the F1-F5 and G1, G3 rows pass with the same keys, and Ctrl+Plus, Ctrl+Minus, and Ctrl+0 still zoom. |
| B13 | The settings window, the custom shortcut dialog, and the installed-apps picker look as before at 100 % and 150 % in light and dark mode: every control keeps its size, font, place, colors, and tab order. |
| B14 | Every settings page looks as before at 100 % and 150 % in light and dark mode: each field kind (heading, note, choice, toggle, slider with and without marks, color, text, button, space preview) keeps its size, label, spacing, and control position. |
| B26 | The settings window opens, switches scopes and pages, and previews as before; the rail, scopes, header, page controls, and command bar stay in place at 100 % and 150 %. |
| R17 (part script) | Nothing should change: the F13 and F-57 rows pass (Ctrl+wheel, the zoom keys, and the pop-up's buttons, under both presets; the pop-up hides about 2 s after the last zoom, not while hovered), and so does B28c's row. |
| T4 (D12) | On All spaces > Animations the cards fit and the "Windows settings…" button's caption fits; Detail shows a plain number. Then the rest: nothing clipped at 100 % and 150 %; each effect greys the options it does not use, Delete's "Same as startup" greys its options, "All at once" greys the delay; with Windows' "Animation effects" turned off while the window is open, every control greys and the note says why; the button opens the page with that switch (Windows 11 and 10); Cancel undoes an edit. |
| T6 | Nothing should change: spaces on every backdrop, the desktop layer, and a desktop-hosted space (`--placement desktop-*`) paint as before, title, items, border, highlight, and scroll thumb included (the paint path was split so animations can draw through a layer). |
| T8 (D12) | Each Startup effect, on hiding and showing (Roll, Fade, Pixelate, Gradient, Dissolve, Fly, CRT, Burn, Bounce), from the tray, the space menu, and the hotkey, on Acrylic, Blur, Solid, and Clear spaces at 100 % and 150 %: smooth, no flash of old content when a show starts, and the blur steps on at the start of a show and off at the end of a hide; the hotkey pressed twice quickly turns it around without a jump; Fly leaves by the nearest edge and never shows on a second monitor; a file dragged onto a hiding space is refused; with Windows' "Animation effects" off, hiding and showing are instant; a desktop-hosted space (`--placement desktop-*`) still hides and shows; checked at ¼× too (`--debug`, Animations → Speed), and with "Animate even when Windows' Animation effects is off" on, hiding and showing animate while Windows' switch is off (X17). |
| CRT flash (D12) | A CRT show from the tray, the space menu, the hotkey, and at startup, on Acrylic, Blur, Solid, and Clear spaces at 100 % and 150 % in light and dark: the bright line crosses the space, the raster opens with the picture showing through a fading light, and as it finishes filling the whole space flashes white for a moment before it settles into the picture; a hide flashes the same way before the raster collapses to a line and a dot. At 250 ms the flash reads as a flash, not a long white hold; at ¼× (`--debug`, Animations → Speed) the line, the opening, the flash, and the collapse each read clearly, and the shadow moves with the window throughout. Pressing the hotkey twice turns it around without a jump, no white is left at rest, and with Windows' "Animation effects" off it is instant. |
| T19 (D12) | Bounce on Startup (show, a new space, startup) and Delete from each edge, on Acrylic and Solid at 100 % and 150 %: at 250 ms it plays for about half a second, drops in already moving, lands three times with two clearly shrinking rebounds, and settles exactly in place; it never shows on a second monitor or over the taskbar. Fly and Bounce: nothing flashes where the space was as it leaves, no outlined box shows as it crosses an edge, and the shadow is back once the whole space is on screen. |
| T9 (D12) | Fold and unfold from the space menu and a title double-click on each backdrop: the body rolls up into the title bar with its items in place, and rolls down showing them; a second double-click mid-way turns it around; Fold set to None folds at once; moving a space right after folding it is not fought by the roll; hiding a space mid-fold hides it folded (or unfolded) and shows it the same way. |
| T10 (D12) | Each Startup effect on a new space from the space menu, the tray, the hotkey, and a drop on the taken-over desktop: the space appears with it and no empty frame or early blur shows first; at startup with several spaces, "One after another" brings them in reading order at the set delay and "All at once" together; "Start with spaces hidden" shows nothing until shown; Fly from each edge and on a second monitor; hiding during the startup stagger hides every space, waiting ones included. |
| T11 (D12) | Each Delete effect, and "Same as startup", deleting from the space menu and from the settings header: the space plays it, then is gone, and clicks or drops on it while it plays do nothing; deleting a space that is still flying in (a drop on the taken-over desktop that adds nothing does this) turns it around; quitting mid-animation leaves no window behind; with the spaces hidden, a delete is instant. |
| T15 (part script) (D12) | Settings > All spaces > Animations lists Startup, Delete, and Fold; a config last saved with the Hide and show page keeps that page's effect as Startup's; Startup's effect plays on hiding, showing, a new space, and startup (staggered only at startup). |
| T16 (D13) | Exit from the tray and from a space menu with several spaces: they leave one after another in reverse reading order (all together with "All at once"), then Plinth closes, within about 2 s; with takeover on, Explorer's icons come back only after the spaces have left; a second Exit mid-way closes at once; with the spaces hidden, Exit closes at once; signing out of Windows is not held up. |
| Debug animation settings (part script) (D14) | With `--debug`, Animations shows one "Animation settings" box below the preview controls, in light and dark mode, at 100 % and 150 %; choosing Startup, Delete, or Fold in Kind shows that kind's values at once, with the rows it or its effect does not use greyed (as on its settings page), and the window stays on Animations; scrolling the section leaves no stale pixels; every choice takes effect on the next play (Play on the space; Fold plays its effect out and back) and is in the config file at once; with the settings window open, its Animations pages show the change, and Cancel there keeps it. |
| Flat material (part script) | Fade, Pixelate, Gradient, Dissolve, and Burn on hide, show, and delete (and in the debug preview) on Acrylic, Blur, and Solid spaces with a border, with Windows' "Transparency effects" off and on: no outline stays around the fading space, and it comes back once a show ends; with the switch off, no dark box either, the dark fill coming back only once a show ends; with it on, see the T13 row; Roll, Fly, and CRT look as before. |
| T12 (part script) (D12) | Windows 11 with "Transparency effects" on: the log says "spaces use composition"; the R3 list passes unchanged with each backdrop (Acrylic and Blur blurred, Clear and Solid not), at 100 % and 150 %, corners and border as before, and the T8 row still passes, the blur stepping on and off as today. With the switch off at startup, the log names it and spaces look as before T12. Windows 10, `--placement desktop-*`, and `--click-through` change nothing. Idle CPU and GPU no higher than before. |
| T13 (D12) | Windows 11 confirmed 2026-10-18 (maintainer). Still to check: on Windows 10 the blur still steps; idle GPU no higher than before. |
| T17, T18, T24, T25, T26, T28, T29, T30, T31, T44, T46, T47, T48, B54 (part script) (D12) | Burn on Startup (hide, show, a new space, startup, exit) and on Delete, on each backdrop at 100 % and 150 %: the space burns from the bottom up along a ragged edge that glows, chars, and scorches ahead of itself, like paper; flames lick up from the edge and past the top and sides of the frame with no box or blur around them, and never show over another application (cover the space with a window and they stay behind it), while with `--on-top` they follow the space above other windows; Detail changes how ragged the edge is; reversing mid-burn (the hotkey twice) un-burns it; no flame window is left behind after it ends, after a delete, or after quitting mid-burn; a desktop-hosted space burns without flames; Burn at 250 ms plays for about half a second, catching slowly and then racing to the end; un-burning starts fast and settles; every other effect looks and times as before; no flame pixel is left behind where a tongue was; at exit, two spaces of the same size burn along different edges; one space burns differently each time it is hidden; reversing mid-burn still un-burns along the same edge. After Burn's paint was trimmed to the cells each frame reaches (2026-11-15): a burn still looks as it did, with its char, scorch, and flame band whole and no seam across the space. After Burn's cells, margins, and flames learned to scale with the display (2026-11-16): on a 150 % and a 200 % monitor, a burn looks as it does at 100 %, only bigger, with the edge as ragged relative to the space and the flames as tall relative to the title bar. After Burn switched to the coarse Dijkstra fire-spread field (2026-11-18): the bottom catches unevenly; the fire runs up in fingers; on a large space, a hole or two opens in the middle and joins the main front; the glowing edge is a similarly thin line on small and large spaces; Detail still coarsens it; startup and exit with many spaces do not stutter. After flames gained seeded sizes, upward turbulence, and additive light (2026-11-18): the flames lick and break up at the tips; neighbours differ in size; where flames cross they glow brighter; no regular comb of tongues; still no box around them. After the glowing edge, embers in the char, and paper firelight started flickering with the clock (2026-11-18): the edge shimmers; embers wink in the char and die out toward the scorch; warm light on the paper just ahead of the edge flickers with the flames; at rest after a show, no tint is left on the space. After tumbling ash flakes started lifting off the burning edge (2026-11-18): black flakes, some with glowing rims, tumble up off the burning edge and fade; reversing mid-burn sinks them back in; no flake is left on screen after the burn ends. After rising smoke plumes were added behind the flames (2026-11-18): a soft plume rises from behind the flames and leans as it climbs, warm at the bottom and gray at the top; it reads on a light and a dark wallpaper; there is no box, no tint over the space, and nothing left after the burn ends or reverses. After the flames gained a soft CPU halo (2026-11-18): the flames have a soft halo that warms the paper beside them; no hard edge where the glow stops. After cooling, flaring spark streaks replaced the square embers (2026-11-18): sparks streak up, cooling from yellow to red as they fade; no squares. After the char edge gained a subtle gradient highlight and shadow so it lifts (2026-11-18): the char's edge has a faint light rim on the paper side, as if it curls; at rest nothing is left. After the frame clock started waiting for every window to finish a round of frames (2026-11-18, on Windows 11 with Transparency effects on, where spaces draw through composition): with three or more large spaces, hide all with Burn and show them again: every space burns away (and back) under its flames, and none freezes partway with its flames rising over it; one space still burns as smoothly as before; other effects on many spaces at once, the settings highlight's fade, and the settings window's title scroll still move smoothly. |
| U3 (v0.3) (part script) (D11) | Space menu and tray menu list Undo and Redo at the top, greyed when empty and named for the top action ("Undo Move space", "Redo Move space"); moving, resizing, reordering, sorting, fitting, locking, folding, renaming, creating, and deleting an empty space each undo and redo from both menus. |
| U4 (v0.3) (script) (D11) | Ctrl+Z after a space move puts it back, Ctrl+Y moves it again; with no space current, Ctrl+Z on the desktop still undoes an Explorer rename. |
| U5 (v0.3) (part script) (D11) | Drop a `.lnk` into a space and undo (it is back where it was); drop a plain file and undo (the shortcut goes, the file never moved); delete a space with stored files, undo, then redo; rename an item and undo. |
| U6 (v0.3) (script) (D11) | Recycle a file in Explorer, restore it through a test harness or `--verbose` log, and confirm it is back under its old name. |
| U7 (v0.3) (part script) (D11) | Delete two items and undo (both return to the space); paste a copy, undo (it goes to the Recycle Bin), then redo; empty the Recycle Bin between a delete and its undo: the undo says it can't and changes nothing. Shift+Delete leaves Undo as it was. |
| W44 (v0.3) (part script) (D11) | Change a space's view (View menu, Ctrl+Shift+1..8, the status bar's buttons), sort a lens, toggle its hidden files, change its folder, and create a lens: each is one Undo entry named for it ("Undo Change view", "Undo Sort lens", "Undo Change lens view", "Undo Change folder", "Undo New lens"), Ctrl+Z and Ctrl+Y restore and reapply it from the menus too, and a lens brought back lists its folder again. A file added to or deleted from a lens's folder leaves "Undo Sort lens" working, unless the lens grew or shrank to fit it (its rect changed, so the entry is stale as for any space). |
| W8 (v0.3) (D17) | In light and dark mode, at 100 % and 150 %, on Windows 11 and 10: every scopes row shows its kind's glyph (Plinth, All spaces, a space, a lens), the labels line up, and the selection covers the glyph. |
| W9 (v0.3) (D17) | Lenses on Downloads, Documents, and a plain folder show each folder's own icon left of the title; rename the folder away and the generic folder icon shows; F2's rename box starts after the icon; the same folded, at 100 % and 150 %, on every backdrop; a normal space's title bar is unchanged. |
| W11 (v0.3) (part script) (D17) | On a lens in the user's profile: each "Title shows" entry retitles it at once, and Cancel puts the title back; Change folder… retitles it under Folder name and keeps a custom title; F2 on the title, then the Folder page shows Custom. |
| W12 (v0.3) (part script) (D17) | Each View ▸ entry resizes only that space, on a normal space and a lens. "Custom icon size" gives back the look's size. Ctrl+wheel does not move a space with a fixed size. The view survives a restart. Beside Explorer on the same folder, at 100 % and 150 %: Medium, Large, and Extra large columns are as wide as Explorer's, so three Extra large columns fit where Explorer's do, and an Extra large icon is no bigger at 150 % than at 100 %. With one label line, with two, and with Label size at its largest, no label is cut off and no row overlaps the next. |
| W13 (v0.3) (script) (D17) | After clicking a space, Ctrl+Shift+1, 2, and 3 change it to Extra large, Large, and Medium icons; Ctrl+Shift+4 through 8 change nothing yet; with Explorer in front, Explorer's own Ctrl+Shift+1 still works. |
| W15 (v0.3) (part script) (D17) | Turning Sort by ▸ Keep sorted on sorts the space at once. With it on, a dropped file lands in order and a renamed item moves to its place; a drag inside does not rearrange, while a drag out still moves the file. Turned off, the space rearranges freely again and keeps the order it had. On a lens the entry is checked and greyed, and its order holds. |
| W16 (v0.3) (part script) (D17) | Small icons on a space and on a lens, at 100 % and 150 %: 16 px icons with one label line beside them, rows wrapping and scrolling down; click, Ctrl and Shift click, the marquee, the arrow keys, and type-to-select all hit the inline cells; F2's box sits over the label; drag out works, and a drag to rearrange reorders a normal space (not one kept sorted). Back in Medium icons, the hand arrangement is as it was. |
| W17 (v0.3) (part script) (D17) | List on a space and on a lens, at 100 % and 150 %: 16 px icons with one label line beside them, columns filling top to bottom and running left to right, the wheel scrolling sideways, Home/End/PageUp/PageDown and the arrow keys moving along the columns, and the scroll indicator along the bottom; click, Ctrl and Shift click, the marquee, and type-to-select hit the inline cells; F2's box sits over the label; drag out works, and a drag to rearrange reorders a normal space (not one kept sorted). Check the W16 row again in List. |
| W18 (v0.3) (D17) | A folder in Details beside the same folder in Explorer's Details: the same columns (Name, Date modified, Type, Size), values, alignment, date, and size format; Name takes the width left over; header clicks sort and reverse and the arrow follows; the header stays put while rows scroll; hover and selection fill the row and F2's box sits in Name; 100 % and 150 %; light and dark. |
| W19 (v0.3) (part script) (D17) | A new lens has the status bar and a new space does not; View ▸ Status bar toggles it; the counts follow a click, Ctrl+A, and the marquee, and the size shows for files only; both buttons switch the view and show which is on, and their tips read as Explorer's; folded, the bar is gone; every backdrop at 100 % and 150 %, light and dark. |
| W21 (v0.3) (D17) | Tiles beside Explorer's Tiles on the same folder, at 100 % and 150 %, in light and dark: 48 px icons with name, type, and size beside them, tiles wrapping into rows and scrolling down; click, Ctrl and Shift click, the marquee, the arrow keys, type-to-select, F2 over the name, and drag out. |
| W22 (v0.3) (D17) | Content beside Explorer's Content on the same folder, at 100 % and 150 %, in light and dark: one row per item with the icon and name at the left, "Date modified: …" and "Size: …" at the right, and Explorer's separator between rows; click, Ctrl and Shift click, the marquee, the arrow keys, type-to-select, F2 over the name, and drag out. |
| W23 (v0.3) (script) (D17) | All spaces' New lenses page sits after New spaces. Change each default (View, Status bar, Sort by, Order, Folders first, Show hidden files, Title shows) and "New lens…" uses it; an existing lens keeps its own settings. |
| W42 (v0.3) (part script) (F-64) | In a Downloads lens, double-click a folder, then one inside it (and once with Enter): each shows in place, the selection clears, the list starts at the top, and the title reads `Downloads › A › B`. Narrow the lens until the title is too long: it is cut from the left (`… › B`). Drop, paste, New shortcut, and Delete there all act on `B`; Open folder opens `B`. A `.lnk` to a folder still opens Explorer. Delete `B` in Explorer while it is shown: "Folder not available" with `B`'s path. A junction to the storage folder inside the lens shows unavailable when browsed into. Change folder…, its undo, and a restart each return to the lens's own folder. F2 on the browsed lens's title edits the lens's own nickname, so its box shows `Downloads`, not the bar's `Downloads › A › B`: confirm that reads clearly. |
| W43 (v0.3) (part script) (F-64) | In a lens browsed two levels down, at 100 % and 150 %: the Back button sits left of the folder icon and goes up one level per click (a double-click goes up two, and never folds the space); Backspace, Alt+Left, Alt+Up, and the mouse's back button over the lens do the same. A click on the button makes that lens current, so Backspace then continues up it; a press on its top-left corner resizes instead. At the lens's own folder the button is gone, Backspace reaches the desktop as before, and Alt+Left does not move the selection. Backspace in a rename edits the text and does not go back. Compare the button's size and place with Explorer's (provisional 24 px, 4 px inset); it has no hover highlight yet. |
| W35 (v0.3) (part script) (F-22) | On a Downloads lens's Folder page, type `*.pdf` in Show only: only PDFs and the folders remain, as you type. Add `*.tmp` to Hide: they go. Type `; ` and extra spaces mid-list: the text stays as typed, the caret does not jump. A filter that matches nothing shows "No items match the filter". Cancel puts the lens back; Apply keeps it over a restart. Typing on a 50,000-file lens never stalls the spaces; the list follows about a quarter of a second behind (B37), and half a second with many patterns: note whether that lag reads as slow. |
| W45 (v0.3) (part script) (F-67) | At 150 % (the rest passed at 100 % on 2026-11-15): make a lens on a scratch folder and rename the folder in Explorer: the "Folder moved:" notice and the path read clearly on Acrylic, Blur, Solid, and Clear, and the title follows. |
| C23 (F-67) | Rename a lens's folder on Acrylic, Blur, Solid, and Clear at 100 % and 150 %, light and dark: "Folder moved:" and the path show as plain text along the bottom for about 3 s and then go, with no box. On a lens full enough that items sit under it, judge whether the text over the labels still reads. |
| W47 (v0.3) (script) (D17) | Sort a space by Date, descending, with View ▸ Status bar on, then press Ctrl+Shift+6 and Ctrl+Shift+2, pick View ▸ List, and click the status bar's Details button: Sort by ▸ still shows Date and Descending, Keep sorted is as it was, and the status bar stays. |
| W27 (v0.3) (F-07) | Hover a lens's title bar: after the usual delay a tip shows the folder the lens displays (a browsed subfolder's path, matching the title's `Root › Sub`), and it leaves with the pointer. An unavailable lens's tip reads "Folder not available" and the path. A normal space's title shows no tip. Hover the title until the tip shows, then F2: the tip goes and the edit is uncovered; moving within the title during the rename shows none. |
| W39 (v0.3) (script) (F-09) | On a space in Large icons, Ctrl+wheel down walks Medium icons, Small icons, List, Details, Tiles, Content and stops; wheel up walks back and stops at Extra large icons; no zoom pop-up shows for a step. Ctrl+Plus and Ctrl+Minus step the same way, Ctrl+0 returns to "Custom icon size", and each step is one Undo entry ("Undo Change view"). A space on "Custom icon size" zooms as before (the F13 row still passes). |
| W28 (v0.3) (part script) (F-07) | On a normal space and a lens: View ▸ "File name extensions" checks what the space shows now and choosing it flips Show and Hide; the View page offers Automatic, Show, and Hide, and Cancel restores. Under Automatic, Match Explorer follows Explorer's own setting (checked and unchecked, with the preset switched while the window is open), Custom hides. F2 on an item selects only the name part while extensions show. |
| W30 (v0.3) (script) (F-63) | On a normal space and a lens in Details, at 100 % and 150 %: right-click the header. Each column you check or uncheck shows or goes at once, its cells line up under its header, and Name is on and grey. A column brought back lands last. The choice survives a restart, and Ctrl+Z puts it back ("Undo Choose columns"). Right-clicking the header leaves the selection alone, including with rows scrolled under it. Hide the sorted column: the items keep their order and no arrow shows. |
| W48 (v0.3) (script) (D17) | Fill a normal space, then in Small icons, Tiles, Details, Content, and List, at 100 % and 150 %, choose Fit to contents from the menu and from the View page: the space hugs its items with no scroll bar and no clipped last row (List keeps its height and takes the width; the rest keep their width), with the status bar on and off. With more items than fit, it stops at the work area and scrolls. Ctrl+Z restores the size. Add items and Fit again: it is still offered. |
| W31 (v0.3) (part script) (F-63) | On a space and a lens in Details, at 100 % and 150 %: over a header divider the pointer is the resize cursor. Drag a column's right divider: it follows the pointer, the rows follow, the columns may pass the edge, and on release Name takes the rest and the columns shift flush: judge that shift. The divider right of Name resizes the next column with no shift. Esc during a drag puts the width back and leaves the selection. A divider press does not sort; a click elsewhere on a header still does. Smooth on a 50,000-file lens, and a listing arriving mid-drag (copy files into the folder) does not end it. One Ctrl+Z restores the width, and it survives a restart. Compare the grab distance with Explorer's (provisional 4 px each way). Widen a column until the columns pass the edge: on release Name drops to its smallest width and the rest scroll sideways (kept on purpose, P15f, 2026-11-18). |
| W32 (v0.3) (part script) (F-63) | On a space and a lens in Details, at 100 % and 150 %: drag a header past the other columns: an insertion mark shows between headers, readable on Acrylic, Blur, Solid, and Clear, and the columns do not move until release. Esc removes the mark and changes nothing. Name shows no mark and stays first, and nothing lands before it. A click without a drag sorts, now on release rather than on press: note whether that feels slower. One Ctrl+Z restores the order, and it survives a restart. Cell text follows its column. |
| W33 (v0.3) (part script) (D18) | Measure against Explorer's Compact view (Folder Options > View > Decrease space between items) at 100 % and 150 %, with Plinth's row sizes in `COMPACT_CELLS` provisional (`view_layout.rs`) and `NORMAL_CELLS` never measured either: Small icons, List, Details and its header, Tiles, Content. Correct the constants and record the measurement. Text and icons must not clip in a compact row. View ▸ "Compact view" and the View page's toggle agree, Cancel restores, it survives a restart, and the icon views do not change. |
| W37, W38 (v0.3) (part script) (F-65) | Group by ▸ beside Sort by ▸ and the View page agree, Cancel restores, and the Lenses page's choice reaches the next new lens. Compare the group names, order, and header with Explorer on the same folder, at 100 % and 150 %, in every view; a grouped List stacks downward. Week start is Sunday: check another locale. The rule runs along the row's bottom rather than from the text as Explorer's does: judge it. A click on a header folds and opens it. Ctrl+A after folding, then Delete: the question counts only visible items; the marquee and arrows skip folded items. Dragging to rearrange is refused and an icon view's hand arrangement returns on ungrouping. A 50,000-file lens grouped by Type scrolls and hovers with no hitch. |
| Space icons (part script) (D16, S7) | Make the cache by hand first (S3's `trim fluent <upstream icons.json> %TEMP%\plinth-dev\icons`). With a scratch config, set `icon = "fluent:games"` on one space and `icon = "automatic"` on spaces titled "Games", "Photos", and "Stuff": the first three show their icon left of the title in the title's color, and follow a dark/light switch; "Stuff" and spaces without the key show none and look as before. Renaming a space keeps its icon and the box starts after it; hovering or clicking the icon does what the title bar does. Check at 100 % and 150 %, on Acrylic, Blur, Solid, and Clear, and with a lock. With the cache deleted, nothing shows and nothing fails. |
| Space icons and consent (D16, S8) | **[needs human]** With no signing key, verify no question or download. In a configured build with an empty scratch cache, try both welcome choices. Neither asks. Run `--verb new-space` with Automatic icons and keep typing in another app. No prompt takes focus. Open a space menu or use the tray. The question identifies the set, author and license. Enter, close and Esc each save Never. Return to Ask first and check the picker and Suggest icons. Explicit Download fetches once and a restart uses the cache. Changing consent before opening the menu cancels the pending question. |
| S5 (part script) (F-62) | Once `PLINTH_MINISIGN_KEY` and `UPDATE_PUBKEY` are set, run "Publish icon set" for `fluent`: the release is a pre-release named `icons-fluent-r1`, with the `.json` and `.sig`, and the repository's "Latest" badge still points at the app. A second run fails at the check for an existing release. Then a keyed build's new space asks once, downloads, and shows its title icon. |
| B37 (part script) | With a `dev.ps1` scratch config, a lens on a folder of 50,000 files, ungrouped and grouped by Type: copy files into the folder, change Sort by, toggle Show hidden files, and type in Show only. Other spaces keep responding and the lens never hitches; its list follows a moment later. The selection survives a refresh, and an item renamed with F2 stays selected once the listing arrives. Sort by, then Cancel in Settings, returns the old order. A locked lens places its items instead of stacking them. Change folder…, a browse, and Exit during a big refresh leave no stray list and do not hang. |
| B33 (part script) | A lens on a folder of a few thousand images scrolls without stalls, and its icons fill in. Generic icons show first and each becomes its own, on a lens, a normal space, and the takeover layer, with shortcut arrows and sync badges still drawn. A file rewritten in place keeps its old icon until the new one loads, with no generic flash. A lens on a slow or unplugged network folder leaves every other space responsive, and its title shows the generic folder before the folder's own icon. Note whether the generic flash at startup looks wrong beside a Startup animation. Two lenses on one folder both fill in. |
| B41 (part script) | With a 50,000-file lens in a scratch config, open Settings and select the lens's Items page: the page appears without a stall, its first page of icons fills in a moment later, and scrolling past that page shows the generic folder and file icons. The X and + tiles still work. |
| F-40 on Windows 10 (D18) | On a Windows 10 desktop, right-click an empty spot → View: confirm it offers only Large, Medium, and Small icons, ignoring Auto arrange icons, Align icons to grid, and Show desktop icons; then choose Small icons and confirm the labels sit below the icons. Windows 11 passed 2026-10-31; this row closes the Windows 10 half of W41. |
| C11 (part script) (D22) | On a space and a lens, at 100 % and 150 %, with "Snap resized spaces to whole columns and rows" on: in the icon views a resize still lands on whole icon cells; in Small icons, List, and Tiles it lands on those views' own cells; in Details and Content only the height fits whole rows, the width follows the 16 px "Snap to grid" step, and the header is not clipped. With the status bar on, the last row is whole. The resize starts after a short dead zone (about half a row) in every view. Turn the setting off: the dragged size stays, snapped only to "Snap to grid". |
| C12 (script) (D23) | Right-click an item in a space: "Fit to contents" sits above Explorer's own entries and is greyed on a locked space and on one that already fits. Choose it on a resized normal icon-view space: the space fits its items, stays inside the work area (it scrolls if they do not fit), and Ctrl+Z reads "Undo Fit to contents". A desktop item's menu has no Fit entry. |
| P2 (info tip) | Hover an item until its tip shows, then press F2: the tip goes and the rename box is uncovered, on a space and on a loose desktop icon with takeover on. |
| P6 (script) (grouped fit) | Group a normal space by Type in Details and in List, choose Fit to contents: no scroll and no clipped row. Fold a group and fit again: it shrinks. |
| P7 (part script) (resize minimum) | Shrink a Details, a Content, and a Tiles space from the bottom and the top, at 100 % and 150 %, with the status bar on and off: each stops at one whole row, and the header is not clipped. |
| P8 (label size) | Set the label size to 160 % and look at Small icons, List, Details, Tiles, and Content, normal and compact: no clipped text, at 100 % and 150 %. |
| N5c (D46) | With the real config (the desktop entries are written only without `--config`): the desktop's "New space" and, while hidden, "Show Plinth spaces" reach the running instance; a shortcut to `plinth.exe --show` does too; and a PowerShell `Start-Process plinth.exe '--verb','new-space' -Wait -PassThru` adds a space and returns exit code 0. With none running, `--show` starts with the spaces shown even when "Start hidden" is on, and `--new-space` starts with one more space. The hand-off itself passed on a scratch config (`archive/ROADMAP-progress-log.md`, 2026-12-11). |
| N5d hide (D46) | With the real config and the spaces shown: `plinth --verb hide` hides them with the hide animation, the tray menu then offers Show spaces, and the desktop's right-click menu offers Show Plinth spaces. Quit Plinth, then `plinth --verb hide` starts it with the spaces hidden even when Start hidden is off. Hiding and showing through a running instance, and starting hidden, passed on a scratch config (`archive/ROADMAP-progress-log.md`, 2026-12-11). |
| N5d settings (D46) | With the real config and Plinth running: the desktop's right-click "Plinth Settings" opens Settings in front, and with Settings already open behind another window, `plinth --verb settings` brings it forward. Quit Plinth, then `plinth --settings` starts it with Settings open. `--settings` through a running instance passed on a scratch config (`archive/ROADMAP-progress-log.md`, 2026-12-11). |
| N5d apply-theme (D46) | With a scratch `--config` that every command passes too, and Plinth running: `plinth --verb apply-theme <file>` with one of the `themes` folder's files restyles every space that follows All spaces at once, leaves a space with its own look as it was, keeps Settings' Light/Dark, and the look stays after a restart. With Settings open on a space's page, the same command shows the theme on All spaces in the window, and Cancel puts the old look back. With none running, it starts Plinth with the theme applied. Applying and saving through a running instance passed on a scratch config (`archive/ROADMAP-progress-log.md`, 2026-12-12). |
| P23 (script) (new space on start) | With Plinth not running, `plinth --config <scratch> --new-space` starts with one more space than the config holds. With it running, the same command adds one space and starts no second process. |
| P25 (v0.3) (script) (space cap) | Drop items on a space until it reaches the bottom of the monitor: it stops and scrolls. Ctrl+Z puts it back. |
| P15d (part script) (Details indicator) | Over a Details space with every column on, at 100 % and 150 %: a thin bar shows along the bottom, and slides right as you scroll sideways. Widen the space until the columns fit: it goes. With enough items to scroll vertically, both bars show without touching, and with few items only the bottom one does. Other views show no bottom bar unless they scroll that way. |
| P15c (part script) (Details sideways) | Shift+wheel over a Details space with every column on, at 100 % and 150 %: the columns scroll sideways and the header stays with them. |
| P15f (Details sideways) | Over a Details space with every column on and check boxes shown, at 100 % and 150 %, in light and dark: Shift+wheel sideways. Each row's check box, icon, and name move with the Name header, and the other cells with theirs; no name squeezes or vanishes while its header still shows. The selection and hover highlight still span the row. Rows and header labels stop at the space's padding on both sides, with nothing drawn under the border. Scrolled, click a row's check box: it toggles; click where the box was before scrolling: it does not. Scrolled, press F2 or use Rename: the columns scroll back to the start and the rename box opens over the name. A drag image of a scrolled row looks as the row does. |
| P15e (part script) (Details sideways) | On a mouse with a tilt wheel, over a Details space with every column on at 100 % and 150 %: tilting right scrolls the columns right and tilting left scrolls them left, with the header following. In other views the tilt does nothing. |
| P22 (part script) | Open "From installed apps…" from a space's Items page and from the custom shortcut dialog: it lists apps with icons. Close it, wait for the background refresh (with `--debug`, "cached the installed apps"), and open it again: the apps and icons still show, with no failure or stall. Do it twice in a row. |
| P32 (hook thread) | With `./scripts/dev.ps1 --debug`: select an item on a space, press "Block the UI thread 2 s" in the debug window, and type a few keys and move the pointer during the block: the pointer does not stutter. When the block ends, click the item and press F2: the rename opens (before the fix, keys on spaces stayed dead until every space was left). Esc, then Delete on a throwaway item, the arrows, Ctrl+C, and typing to select all work. Repeat the block during a rename and go on typing after it. Then the plain paths, on a space and a lens: every key of `ENGINEERING.md`'s Keys table; a rename typed with Caps Lock on and off and with Shift; a second keyboard layout, switched to with the desktop in the foreground, gives its own letters in a rename and in type-to-select; Esc, the arrows, and Enter in a popup menu go to the menu; Ctrl+C in another app is not taken; a click outside every space clears the selection and a click on a popup menu does not. The debug window's Hooks readout shows the flags as before, with "Outside clicks: on" while an item is selected and off a moment after the selection clears. Exit still ends the process at once. |
| P21 | In a debug build with `--debug` open, preview Bounce repeatedly on a space: the animation stays smooth (no hitch once a second), and the debug panel updates again once it stops. |
| P10 (v0.3) (part script) | U5's and U7's rows still pass: undo and redo of deletes, pastes, moves, and renames behave as before. The rollback itself is test-carried, because the gap between the check and the failing step is too short to hit by hand. |
| C10c (part script) (F-58) | With a scratch config, customize a space's look, then Theme & colors > "Save theme…" and name the file (with or without the suffix). Load it on All spaces and on another space, once through "Load theme…" and once from the Theme list after closing and reopening Settings: the look, icon spacing, and padding change, and the Dark/Light setting does not. A load on a space that follows All spaces customizes it. Cancel puts the old look back; Apply keeps it over a restart. With no theme files the Themes list is disabled and says so; a broken or oversized file is reported and changes nothing; saving over an existing theme asks before replacing it. |
| P35 (v0.3) (part script) (unreadable config) | Run `./scripts/dev.ps1` once, make a space, and exit. Hold the scratch config open from PowerShell (`$h = [IO.File]::Open($path, 'Open', 'Read', 'None')`) and run it again: after about a second a "Plinth did not start" box opens in front of other windows, names the file, says it was left unchanged, and reads well; OK ends the process with no tray icon or space shown. Close the handle (`$h.Close()`) and run again: every space is there, and no `.bak` was made. |
| P37 (v0.3) (part script) (no replace on a move) | Every move into and out of storage now goes through `MoveFileExW`, so check the plain paths still work. Drop a `.lnk` from the desktop onto a space: it leaves the desktop and opens from the space. Drop a second `.lnk` with the same name from another folder: the space lists both, and both open their own targets. Delete the space while the desktop already has a file of that name: the stored shortcut comes back as "name (2)" and the desktop's own file is untouched. Ctrl+Z, then Ctrl+Y: each shortcut goes back to where it was, then returns. Drop a `.lnk` from a USB stick or a network share: a copy lands in the space and the original stays. With `-Verbosity 1`, no "could not move" line appears for any of these. |
| P49 (v0.3) (part script) (space paint) | Windows 11 with Transparency effects on, three spaces with different items, `--on-top`: click an item in each space in turn, then fold and unfold one. Each click shows the selection and check box on the item clicked, in that space only; no space ever shows another's title or items, an older picture of itself, or only its blur. Repeat after changing a font in Settings > Fonts and pressing Apply. |
| P50 (v0.3) (part script) (cross-space selection) | Ctrl+click two items in one space, then Ctrl+click one in another: only that one shows selected. Press Delete on a throwaway scratch config: only that file goes to the Recycle Bin, and the first space's two stay. Repeat with Shift+click, and with Explorer's check boxes on in independent mode (tick two in one space, click in another, Delete): the first space's ticks are gone and its files stay. |
| P46 (v0.3) (shell windows in front) | With a lens on a throwaway folder and Explorer maximized over the spaces, drop a clashing file onto the lens: "Replace or Skip Files" shows in front of Explorer within a moment, and Replace and Skip both work. The same for a long copy's progress window (a few GB, or onto a slow drive), a move's error window (a file another program holds open), and a rename to a name already taken. With `--on-top` and the spaces above everything, the window still shows in front of them. A quick delete, rename, or small copy shows no window at all, as before. A copy started from Explorer itself meanwhile keeps its own window where it was. Repeat the clashing drop on Windows 10: the window's class name was read on Windows 11 only. |
| Item highlight (D28) | Beside Explorer's desktop and an Explorer window on the same folder, at 100 % and 150 %, under Match Explorer, Custom, and the fixed icon views (Medium, Large, Extra large): hovering or selecting an item in an icon view draws a highlight the size of Explorer's around its icon and the lines its own label takes, shorter around a one-line name than around one that wraps, with the icon centered in it and the focus rectangle following it. Rows sit close together with a 1 px gap between two-line highlights (or the Custom spacing under Custom), and no label is clipped at 1 or 2 lines or at 160 % label size. Clicking the strip under a one-line name in a two-line row still selects that item; the check box takes clicks; the drag image hugs the item the same way. With takeover on, loose desktop icons stay where Explorer put them and their highlights hug each item. Small icons, List, Details, Tiles, and Content highlights look as before. |
| C19 (platform; render) | Beside Explorer's desktop and an Explorer window on the same folder, at 100 % and 150 %, light and dark, with takeover on as well: F2 on a short name ("Firefox"), a two-line name, and a name wider than its label, in Medium, Large, and Extra large icons under both Match Explorer and Custom. In each, the box spans the label's width with the name centered in it, a wrapped name grows it downward over the items below, and its left, right, top, and bottom edges and border match Explorer's; the commit that closes this row records Explorer's measured edges (against the icon and the text, the border, and the colors) and whether ours is 1 px taller. The caret, the selection, mouse selection in the box, and Esc and Enter behave as before, and the title bar's rename box hugs its text with an even margin on each side. Then compare Explorer's box in Small icons, List, Details, Tiles, and Content at both scales: ours still hugs the name in those views, so note any where Explorer's spans the label instead, as a fix task. |
| P13d (item facts) | With `./scripts/dev.ps1 -Release -Verbosity 1` on a scratch config with a few hundred items in normal spaces, some on a slow disk or a network share: the spaces appear, take clicks, and scroll with no stall while the facts are read, and the log shows one "read a space's items again" line per space, after "startup: icon worker idle". Edit a file a space lists while Plinth is closed: after the start, Details shows its new size and date, and a space sorted by Size with Keep sorted on has moved it to its new place. An item saved before Date created was recorded sorts by its real date under Sort by ▸ Date created. Right after the start, move a space and press Ctrl+Z: the move is undone, with no "can't undo" message. A lens behaves as before. Checked without a screen on 2026-11-16: a start rewrote a scratch config's two wrong sizes and dates with the files' own, and the next start wrote nothing. |
| New shortcuts (no replace) | A shortcut is now written under a temporary name and renamed, so check each way of making one still works, on a normal space and on a lens over a throwaway folder: New shortcut ▸ From installed apps… (a desktop app and a Store app), Custom shortcut… to a program and to a web address, Paste shortcut, a Start-menu app dragged onto the space, and a `.lnk` dragged with Alt held. Each shortcut appears once under its own name, shows its app's icon, and opens its target; a second one of the same name is "name (2)"; Ctrl+Z removes it. In the lens's folder in Explorer, no file starting `~plinth-` is left, and the lens never lists one, even for a moment. |
| Offline items (D3) | On a scratch config: Shift-drop a file from a USB stick, and one from a network share, onto a normal space, and drop a file from the desktop onto it. Exit, unplug the stick, disconnect the share, delete the stored file from the store folder in Explorer, and start again. The spaces appear at once, with no stall; the two offline items stay, with a generic icon, and the deleted file's item disappears a moment after the space shows, with the space re-fitting as it does after a delete. Plug the stick back in and restart: its item has its icon again. With the stick out, delete another item of that space from its menu: the offline items still stay. Double-click an offline item: Windows reports that it cannot find it, and nothing else happens. Checked without a screen on 2026-11-16: a start on a scratch config kept an item on an unmounted drive letter, removed one whose file was deleted, and refreshed the third. |
| P51 (composition flush) | Windows 11 with Transparency effects on: spaces still draw as before, and a `-v` log shows no new "space paint failed" or Direct2D errors over a session of clicks, folds, animations, and settings changes. |
| Mica theme switch | **[needs human]** On Windows 11 with Transparency effects on and two visible spaces following All spaces, start on Acrylic and switch to Adwaita Dark, then Paper Light. Both spaces should show the new backdrop immediately, without a stale or blank frame. |
| P18b (script) | Run `./scripts/onscreen/smoke.ps1` and `./scripts/onscreen/shadows.ps1 -Pixels` from an unsandboxed `pwsh` session: each prints the `Capture state:` line (session id, console/non-console, lock state, input desktop, and each window's cloak) and passes the uncloaked check; with the space moved to another virtual desktop, the check fails and names `shell (0x2)`. |
| O7 (script) | From an unsandboxed `pwsh` session (`SendInput` gets `ERROR_ACCESS_DENIED` inside the agent sandbox), start Plinth with `Start-Plinth`: `Invoke-PlinthClick -At ... -Button Right` opens the space's `#32768` popup menu, `Invoke-PlinthClick -At ... -DragTo ...` moves the space's window rect and saved `plinth.toml` position, and `Get-PlinthTrayRect` returns the tray icon's screen rect when visible. |
| O6 (script) | From an unsandboxed `pwsh` session (`SendInput` gets `ERROR_ACCESS_DENIED` inside the agent sandbox), start Plinth with `Start-Plinth`, click the space with `Invoke-PlinthClick`, run `Send-PlinthKey -Chord 'Ctrl+Shift+1'` (W12) and `Send-PlinthKey -Chord 'Ctrl+Z'` (U4): both the space's window rect and saved `plinth.toml` show the view/size change and its undo. |
| P45 (color picker) | Open the color picker from Settings > Theme & colors, drag in the field, type a hex value, use the arrows and Esc, and sample from the screen with a right-click: all behave as before. |
| P16c (D25) | In Details on a normal space and a 50,000-file lens, at 100 % and 150 %: right-click the header and choose "Size all columns to fit": every shown column sizes to fit its header and values with no clipping and no stall, and one Ctrl+Z ("Undo Size all columns to fit") puts the widths back. |
| G9 (D26) | In Settings' scopes pane with one long-named and one short-named space, at 100 % and 150 %, light and dark: hovering the long-named row shows its full name in a tooltip, hovering the short-named row shows nothing, and moving between rows updates the tip. |
| T20 (D12) | Scroll on Fold (menu and title double-click), Startup, and Delete, from each edge, on every backdrop at 100 % and 150 %: the body curls into a round, shaded roll that grows as it winds; the items stay legible on the roll; reversing mid-way unrolls from where it is; folded, only the title bar is left. |
| Lens path box | On a lens's Folder page at 100 % and 150 %, in light and dark: a long path shows in a read-only box that scrolls horizontally and can be copied, and moving or deleting the folder shows "Folder not available" on its own note line underneath without cutting the path. |
| Win+D and Peek protection (D8) | With Takeover on and with Takeover off, while normal app windows (side-by-side and maximized) are open: press Win+D (first and second press) and click the taskbar's Show Desktop corner, hover the corner / press Win+, (Aero Peek), click/drag/open an item inside a space while Show Desktop is active, press Win+M, and restart Explorer (`taskkill /f /im explorer.exe` then `explorer.exe`). Verify spaces show zero flicker across both Win+D presses, spaces, shadows, and the Takeover layer stay visible and interactive on the desktop throughout, do not turn into glass outlines during Peek, keep taskbars clickable, let restored or newly opened app windows cover them normally after the second Win+D, and leave Remote Desktop / fullscreen apps unaffected. |
| Centered update and prompt dialogs | With Settings closed and with Settings minimized, trigger "Check for updates…" from the tray icon on both primary and secondary/scaled-DPI monitors: the result dialog (`"Plinth is up to date"`, error, or update prompt) spawns centered on the active monitor (not at the top-left corner). Then open Settings > About and trigger "Check for updates…": the dialog opens centered over Settings. |
| I9 (D8) | With Takeover off and on, and normal and maximized app windows open, put the machine to sleep and wake it (and also press Debug → Simulate → "System resumed from sleep"): top-level spaces, shadows, and the takeover layer stay visible and interactive above the desktop immediately on wake, Explorer's icons stay hidden with takeover on, and taskbars remain clickable. |
| C20 | At 100 % and 150 %, light and dark: a lens on a folder deleted in Explorer, one on a share whose server is off, and one on a disconnected mapped drive each show their stock icon in the title bar, the scopes pane, and the page header, and their wording (`"Folder not found"` / `"Network location not available"`) in the body, the tooltip, and the Folder page; bringing the folder or share back restores the folder's own icon. |
| P54 | Shift-drag a file from Explorer onto a lens: "no" shows, whether Shift is pressed before the drag starts or during it, and nothing moves; releasing Shift over the lens shows the move cursor again; a Shift-drag onto a normal space still keeps the file in place. |
| O8 (script) | From an unsandboxed `pwsh` session (`SendInput` gets `ERROR_ACCESS_DENIED` inside the agent sandbox), start Plinth with `Start-Plinth`, create a fixture file with `New-PlinthFixture`, and run `Invoke-PlinthDrop -Path <file> -At <space>`: the file moves into the space and `plinth.toml` lists it; with `-Shift`, the original stays where it was. |
| T21 (D12) | Magic lamp on Fold (full-width and compact pill anchored Left/Center/Right), Startup (show, hide, and exit), and Delete, on every backdrop at 100 % and 150 %, with the tray icon visible, in the overflow, and on another monitor: per-scanline resampling, supersampled narrowed borders, and subpixel edge AA keep curves crisp without staircases; compact fold smoothly shrinks the title bar to its anchored pill without squishing title text or right-side chevron/lock glyphs, rounding its bottom corners smoothly as the body streams into it; full-width fold pinches the body into a centered Genie S-curve waist (~24%) and tapers the bottom tail smoothly into the waist without flattening; unfolding shows the unfolded space contents immediately without a stale folded frame; Delete and Startup/Hide stream continuously along a curved Genie funnel straight into the tray icon (and back out on Show); reversing mid-way turns it around; no rectangle of blur or tint and no overlay window is left after it ends, after a delete, or after quitting mid-way. |
| T14 (D12) | Black hole on Startup and Delete, on every backdrop at 100 % and 150 %: on Windows 11 with Transparency effects on, a dark disk opens at the space center and the space rotates and shrinks into it cleanly; with shadows enabled on Acrylic, Blur, and Solid, no ghost shadow or border lingers at the original rect while the space spirals in or out, and the shadow returns cleanly once settled; reversing mid-way unwinds smoothly and leaves zero leftover rotation, scale, or overlay window; on Windows 10 and with Transparency effects off (accent path), it plays Fade instead. |
| GUI drop-downs | In the Debug window (`--debug`), open panel drop-downs on Animations, Typography, Windows, and Spaces, wait > 3 s across periodic refreshes, and arrow through options: each list stays open until an option is clicked, Enter is pressed, or Esc cancels. In Settings (light and dark, 100 % and 150 %), click a drop-down near the top or bottom edge of a scrollable page (Animations, Fonts) and press arrow keys or letters, and scroll the wheel slightly outside the open list: the page does not jump out from under the list; Settings > Fonts > Family and the icon picker's set drop-down show a vertical scrollbar when the list overflows. |
| Smart lenses (D30) | On a throwaway lens over a folder with files and subfolders of mixed ages (set ages with `(Get-Item f).LastWriteTime = (Get-Date).AddDays(-n)`), in light and dark at 100 % and 150 %: Settings > the lens > Folder shows "Modified" and "Show at most" under Filter, with the note. "In the last 7 days" lists only the files and folders changed this week, and the lens says "No items match the filter" when none is; sort by Date modified, newest first, and "Show at most" 10 lists the ten newest. Cancel puts the lens back; OK keeps it after a restart. Touch an old file from Explorer: it appears at once. Set a file's time to 7 days ago minus 10 minutes, leave Plinth running: it leaves the lens within the hour after it ages out. Hand-edit `limit = 37` into the scratch config and restart: the dropdown shows "37 items". |
| C18 (OneDrive Status) | On a machine signed in to OneDrive, create a new lens on a OneDrive folder in Details, beside Explorer on the same folder, at 100 % and 150 %, light and dark: verify **Status** appears automatically right after **Name**, while an existing OneDrive lens only offers it in the Details header menu, Sort by ▸, Group by ▸, and Settings > View (and a lens outside OneDrive, a normal space, New spaces, and New lenses omit it). Make one file online-only ("Free up space"), one always available ("Always keep on this device"), and leave one available: each row's icon and tooltip match Explorer's ("Available when online", "Available on this device", "Always available on this device") and update after a change in Explorer once the lens refreshes; a Status header click sorts by availability; showing the column downloads no placeholders. Visually compare the provisional **72 px** default Status column width and Fluent glyph colors (`#0078D4` / `#4CC2FF` blue cloud, `#107C10` / `#6CCB5F` green badge, white checkmarks) side-by-side against Explorer. |
| P56 | In a OneDrive lens beside Explorer at 100 % and 150 %, run "Free up space", open a file inside, and run "Always keep on this device" on a subfolder: Plinth's Status icon matches Explorer's for every state (including an already-opened "Free up space" folder) without downloading placeholders. |
| C31 (D31) | Place a OneDrive lens beside Explorer on the same folder across Extra large, Large, Medium, and Small icons, List, Tiles, and Content at 100 % and 150 %, light and dark: verify status icons appear inline before line 1 of item labels with matching size, colors, left-aligned Grid wrapping, selection highlight, and full-width inline rename, while local lenses and normal spaces stay unchanged. |
| C24 (D32) | Bind a non-reserved Peek hotkey (e.g. `Ctrl+Alt+P`) in Settings > Hotkeys, maximize an app window, and test both the hotkey and the tray's "Peek spaces" entry: all visible non-hosted spaces and shadows rise cleanly above the maximized app (taskbars remain clickable), items can be clicked/launched/dragged out onto the app, and pressing the hotkey again, pressing `Esc` (before or after clicking a space), clicking outside spaces (other apps or the takeover layer), opening a non-folder item, or completing a drag out returns spaces behind normal windows with no stuck topmost state. Also test with spaces hidden (temporarily shows with Startup In and re-hides with Startup Out on dismiss) and with `--on-top` (dismissing leaves `--on-top` intact). |
| C30 (D33) | Press `Ctrl+F` (and space menu "Filter items…") on a normal space, a narrow space, a locked space with a fold button, a merged tab group, and a 50,000-file lens across icon, List, Details, Tiles, and Content views at 100 % and 150 %, light and dark: the filter box sits cleanly inside the title bar (beside the title/tabs when wide, spanning the title slot when narrow, hiding cleanly during `F2` title rename without losing the query), items do not shift vertically, typing filters live without hitch, status bar shows `M of N items`, zero matches show `No items match "..."`, `Down`/`Up` move focus into matches, `Enter` opens the selected/first match, `Ctrl+F` in Notepad/Explorer still reaches them, `Esc` clears then closes, `×` closes (even on rapid double-click without folding), and closing restores exact item positions and scroll. Also toggle **Type to filter items** in Settings > All spaces > Zoom & filtering: off uses type-to-select, on opens and types into the filter bar on spaces/lenses while keeping leading Spacebar ignored and desktop loose icons on type-to-select. |
| C34a (F-75) | In a lens, browse three levels down into nested subfolders, right-click the lens, and confirm **Go to lens folder** appears above **Open folder**; choose it and verify the lens returns directly to its own folder with its own title, clears the Back button, and no longer lists **Go to lens folder** in its space menu. |
| Settings pane refresh | In Settings (light and dark, 100 % and 150 %), click between Plinth, All spaces, normal spaces, and lenses in the left scopes pane: verify the second categories pane, header title/icon/banner, and page content all update immediately with no leftover rows below shorter lists, no click needed in the second pane, and smooth page switches; also switch categories with the mouse and keyboard (including opening a collapsed group with arrow keys). |
| C35 (F-76) | On a OneDrive lens in Large icons, List, and Tiles (and Details), open Settings > Folder: toggle "Show sync status" off and on; in Large icons, List, and Tiles the glyphs go and come back live and labels shift/unshift with them, Cancel puts it back, OK keeps it across a restart, Details' Status column stays unchanged, and on a local lens the check box is greyed out. |
| C38 (D37) | Place an **Acrylic (frosted)** space beside a **Blur** space and a **Mica** space over a colorful high-contrast window and over the desktop at 100 % and 150 %, light and dark: Acrylic shows subtle frosted grain and luminosity over live behind-window blur, Blur stays smooth and grain-free, and Mica shows only the blurred desktop wallpaper (never the window behind it), shifting smoothly while dragged/resized, updating on wallpaper change (`Fill`, `Fit`, `Stretch`, `Tile`, `Span`, and solid-color background) and across multi-monitor boundaries, supporting 16/24 px rounded corners and drawn shadows, falling back to solid tint when Windows' Transparency effects are off, and animating cleanly on Startup, Delete, and Fold. |
| C37 (D36) | On folded spaces at 100 % and 150 %, test **Manual**, **Hover** (delay slider), and **Single click** open modes plus **Auto-fold after idle**: Hover/Click unfold without recording an undo entry, moving out re-folds smoothly after the 400 ms grace delay, dragging files over any folded space unfolds it after ~400 ms, and an open space menu, inline title rename, open filter bar, or active drag pauses auto-refold while **Unfold (keep open)** pins it permanently open. Toggle **Compact when folded** with **Left**, **Center**, and **Right** anchors (drag keeps anchor delta, inline rename expands to full bar and shrinks back), check Look > **Fold button** (`On hover` / `Always` / `Hidden`) before lock glyph, and verify clicking the chevron (`^` / `v`) or double-clicking while temporarily open folds immediately. |
| C58 (D51) | In a lens, a normal space, and on the taken-over desktop (100 % and 150 %, light and dark), open a folder with landscape/portrait JPGs, transparent PNGs, videos, PDFs, `.lnk` shortcuts to images, and subfolders with images; verify thumbnails show in Extra large / Large / Medium / Custom (>= 32 px) / Tiles and fall back to icons in Small / List / Details / Content and < 32 px; verify aspect ratio, bottom-alignment, shortcut arrows, live invalidation on file edit, toggling `"File thumbnails"` in View menu and Settings (with Undo and Cancel), toggling Windows' `"Always show icons, never thumbnails"` under `Automatic`, smooth scrolling over hundreds of photos without UI stalls, and OneDrive `OnlineOnly` placeholders never hydrating. |
| C59 (D52) | With two normal spaces and a lens at 100 % and 150 % DPI (light and dark), test `Ctrl`+wheel and `Ctrl++` / `Ctrl+-` / `Ctrl+0`: focused space wins over hovered space or empty desktop and clicking empty desktop returns zoom there; verify zooming one space smoothly from 16–256 px (including `D51` thumbnails), crossing past 16 px through Small icons, List, Details, Tiles, and Content and back, toggling **Switch Explorer views when zooming past minimum icon size** off/on in **Settings > All spaces > Zoom & filtering**, resetting with `Ctrl+0` or bar Reset without detaching `SpaceLook`, and verifying the space-anchored zoom bar placement (above/below/inside fallback, monitor work area clamping, elided title, view name vs. percentage) versus the compact top-center desktop zoom bar. |
| J11 (D45 Phase 2) | With `./scripts/dev.ps1 -OnTop`, group two spaces with the space menu's **Add to group**: one window shows, at the group's rect, and `scripts/zorder.ps1` lists the other hidden. Switch tabs: the new one appears where the old was, with nothing behind it showing for a frame. Hide and show all spaces from the tray, Peek, and Win+D: the hidden tab never appears. Restart: still one window. With Settings open, select the hidden member in the scopes pane and edit its title: nothing flashes on screen. |
| J12 (D45 Phase 2) | Group two, five, and twelve spaces with the space menu's **Add to group**, at 100 % and 150 %, light and dark, over a high-contrast window: each member's icon and title is a tab; the shown one is a lighter pill in dark mode and a crisp white/bordered pill in light mode (including over solid white), a hovered one shows the hover fill. Two and five share the bar equally; twelve are cut with an ellipsis at a minimum width and scroll so the shown one stays in view, with the active tab's icon, label, and rename box clipped cleanly to the tab bar. A press on another tab switches at once, with no flash; a press-drag on the shown tab moves the group; the wheel over the bar steps through the tabs and stops at the ends, and Ctrl+Z does not undo a switch. A locked group keeps its lock glyph at the right; a lens browsed into a subfolder keeps its Back button at the left. Fold and unfold the group: the tabs stay on the folded bar. F2 renames the shown tab in its own tab, its icon button opens the picker, and the other tabs' labels update after Enter. |
| J13 (D45 Phase 2) | Right-click a lone space: **Add to group** lists every other space (a title with `&` shows it), greys a locked one, and choosing one moves this space into that space's frame as the shown tab; Ctrl+Z puts both back where they were. On a group's menu, **Add to group** lists only spaces outside it and brings the whole group along; **Detach tab** takes the shown tab out one title bar down and right, the tab after it (else before) shows in the group, and Ctrl+Z restores the group. On a locked space both are grey. Delete an active tab (and delete a hidden tab from Settings): surviving members update immediately with no stale tab or delete animation over the group, and creating a new space ignores hidden tabs' rects. |
| J14 (D45 Phase 2) | With `./scripts/dev.ps1 -OnTop` at 100 % and 150 %: drag a lone space by its title over another's title bar: the bar washes and a mark shows at its start or end; release merges there, and one Ctrl+Z puts both back where they were. Over a group's bar the mark falls between tabs and the tab lands there. A locked space's bar never marks, and a release there only moves. Drag a group's shown tab along its bar: it steps into each place it passes; release, then Ctrl+Z restores the order. Drag it a title bar's height off the bar: it leaves the group under the pointer, the next tab shows in the group, and the drag moves the new space on; drop it on a third space's bar to move it there; Ctrl+Z after each puts it back. Press Esc during each drag: everything returns to where it was before the press (note whether Esc arrives while another app has the foreground). With two or three tabs on a wide space, the free bar beside them moves the group; with many tabs, the grip at the bar's end does, and dragging the shown tab of twelve steps it one place per tab passed without running on. Note whether the dragged space covers the target's mark (no floating tab is drawn). |
| J15 (D45, F-102) | On a lens over a scratch folder of mixed files (pictures, documents, videos, music, archives, installers, and a few others): each **New filter tab** preset adds a tab after the lens, shown at once with no animation or flash, listing only its kind of file (folders stay), titled after the preset, with a magnifier; Ctrl+Z removes it and the lens shows again. A second preset goes right after the lens. **Custom…** adds a "Filter" tab listing everything and opens Settings on its Folder page with "Show only" focused and selected, so typing `*.txt` and Apply filters it; with Settings already open on another page, it moves there. On a locked lens the submenu is grey. |
| J16 (D45) | At 100 % and 150 %, light and dark: give a lens on a scratch folder a "Show only" pattern on its Folder page: its title icon becomes a magnifier the size of a folder icon, in the title's color; clear the pattern and the folder icon returns. Pick an icon for it (title rename, icon button): the icon wins. Point it at a missing folder: the missing-folder picture shows. In a tab group, the lens's tab shows the magnifier too. With Segoe Fluent Icons absent (Windows 10), Segoe MDL2 Assets draws it. |
| J1-J6 (D45 Phase 1) | Enable tabs on both a normal space and a grouped lens at 100 % and 150 % DPI (light and dark): test **Top**, **Bottom**, **Left**, and **Right** strip positions and `20–120 px` sizing via **Settings > This space > Tabs** (with Cancel restore) and space menu **Tabs** (`Show tabs`, `Previous page`, `Next page`, page entries); verify palette styling, elided horizontal labels, click & wheel page switching across views (including Details column drag/resize/scroll with `Left`/`Right` tabs and `Ctrl+F` inline filter bar), **Fit to space** vs **By group** tab names and scrolling of overflowing groups, and active page clamping when resizing or changing grouping. |
| F-35, F-66 (D21) | On single and mixed-DPI monitors (100 % and 150 %), light and dark, with spaces using mixed views and icon sizes: (1) drag a third space near two existing spaces with an established gutter (e.g. 20–24 px) and confirm magnetic edge/center alignment plus inferred auto-gap snapping, clean equal-gap (`= N px`) and pixel (`N px`) measuring guide badges, and balanced outer screen-margin snapping; (2) resize edges with **Snap resized spaces to whole columns and rows** both on and off to verify sibling edge/dimension matching and gap guides; (3) hold `Alt` mid-drag/resize to bypass all snapping cleanly and hide guides; (4) drag a space over another's title bar to confirm guides disappear while the tab-merge drop indicator shows, and confirm guides dismiss immediately on mouse release, `Esc`, and capture loss; (5) toggle **Snap spaces to align and match gaps** and **Show alignment and gap guides while moving or resizing** in **Settings > All spaces > Moving & resizing**. |
| Selection menu and Properties (D53) | With `./scripts/dev.ps1 -OnTop`, in a normal space and in a lens on a throwaway folder (its Delete recycles real files): Ctrl+click three items of two types (shortcuts and a text file) and right-click one of them. The menu is Explorer's for all three, its verbs following the item right-clicked; Properties opens one dialog for all three, in front of other windows, where ticking Hidden or Read-only, then OK, changes all three files (check with `attrib` or Explorer showing hidden items), and a value that differs shows mixed. Alt+Enter, the Menu key, and Shift+F10 on that selection open the same dialog and menu. Right-clicking an item outside the selection selects it alone and shows its own menu; Alt+Enter on one item and with nothing selected shows its own Properties and Settings, as before. The menu's Copy, then Paste in Explorer, copies all three; its Delete recycles all three, and they leave the space. With Explorer's check boxes set to independent ticks, right-clicking a ticked item covers the ticked items. Record whether a set from two folders (takeover on: a user Desktop item with a Public Desktop shortcut; or a stored file with one left on another drive) gets one menu for both or the right-clicked item's alone; Alt+Enter shows merged Properties for both either way. |
| C57b (D50) | With a scratch `--config`, at 100 % and 150 %, light and dark: on Settings > Plinth > Backup & reset, the Backup and reset card shows Export settings…, Import settings…, and Reset to defaults, then a note. Export with a theme, a font, a hotkey typed but not applied, and an animation changed: the save dialog offers `settings.plinth-settings.toml`, a name typed without the extension gets it, and the file holds what the window showed (the typed hotkey too) and no `last_update_check` or `skipped_version`. Change those settings again, then Import the file: every space restyles and re-flows to it at once, the Hotkeys page shows the file's hotkey while the old one still works, and the color picker's recent colors are the file's. Drop a file into a space while the import or reset is previewing before Apply or Cancel: `plinth.toml` on disk keeps the dropped file without the staged settings. Cancel puts everything back, the recent colors too, while keeping the dropped file. Import again and Apply: the new hotkey works, the old one no longer does, and `plinth.toml.import-<millis>.bak` beside the config holds the previous pre-import settings plus the dropped file. Import a file that turns on Start with Windows and Take over the desktop: Apply lists both with "on"; No keeps both off and applies the rest, Yes turns them on (the sign-in `Run` key is written and Explorer's icons hide). Tick Take over the desktop by hand: Apply asks nothing. Reset to defaults asks first, previews the defaults, keeps every space and item, Cancel undoes it, and Apply writes `plinth.toml.reset-<millis>.bak`. Import a file that is not a settings file: an alert names it and nothing changes; a hand-edited one with out-of-range values loads clamped. |
| C57c (D50) | With a scratch `--config` that every command below passes too, and Plinth running: `plinth --verb export-settings backup` writes `backup.plinth-settings.toml` in the working folder, and running it again replaces the file without asking. Change the theme in the file and run `plinth --verb import-settings backup.plinth-settings.toml`: every space restyles at once, nothing asks, Start with Windows and Take over the desktop stay as they were even when the file turns them on, and `plinth.toml.import-<millis>.bak` holds the previous file. With Settings open, the same import shows in the window instead, and Cancel puts it back. A file whose hotkey another program holds shows an alert and changes nothing. A missing file exits 1 with its path in the message. With none running, each verb starts Plinth and does it. The import and export themselves passed on a scratch config (`archive/ROADMAP-progress-log.md`, 2026-12-11). |
| C55 (D6) | After the first tag cut with this change (maintainer, on GitHub): the release run's "Refresh the pre-release update feed" step created the `update-prerelease` pre-release, its `latest.json` names that tag, and the Releases page's Latest badge stays on the newest stable release. On an installed build older than a published pre-release: with Settings > Updates & About > "Get pre-release updates" off, "Check for updates now" offers nothing newer than the latest stable release; Apply it on and the same check offers the pre-release, which installs and relaunches. A later stable tag of an older line (a 0.x.y fix after a newer pre-release) leaves the feed on the pre-release, and the run's log says so. |
| C25d (D34) | With `./scripts/dev.ps1 -OnTop`, at 100 % and 150 %, light and dark, on Acrylic, Blur, Mica, Solid, and Clear, on a normal space and a lens over a throwaway folder in Large icons, List, Details (Date, Type, and Size shown, grouped by Type), Tiles, and Content: turn on the space menu's **Privacy** › **Privacy mode**. At rest each icon is a soft patch of its colors with no readable shape, and each name, Details cell, tile or Content line, and group header is a row of rounded bars, one per word, where the text would sit and never wider than its column; no letter shows. Point at the space: everything shows at once, with no flicker; leave: it masks again after about 400 ms. Right-click an item and move into the menu, rename an item and the title with `F2`, and move the selection with the arrow keys after the pointer leaves: it stays revealed through each. No info tip shows over a masked item. The tray's "Privacy mode for every space", “Privacy mode for all spaces” in Settings > All spaces > Privacy, and a bound hotkey mask every space and lens but not the taken-over desktop's icons, act at once, survive Cancel, and are off after a restart; the Privacy page previews the space's own switches and Cancel puts them back. Delete, fold, and hide a masked space with Magic lamp: the lamp shows the blurred icons and bars, never the names. Repeat the masking once with `--placement desktop-background` (spaces drawn without composition). Turn on **Hide from screen capture**: the space stays on screen, while `Win+Shift+S`, PrintScreen, and a Teams or OBS screen share show what is behind it, its shadow, and its animations; turned off, they show it again. |
| Privacy choices (D34) | With `./scripts/dev.ps1 -OnTop`, at 100 % and 150 %, light and dark, with "Privacy mode for all spaces" on, a lens browsed into a subfolder, a tab group of two spaces, and a space with per-space tabs: Settings > All spaces > Privacy lists "Blur icons", "Hide item names and details", "Hide titles and tabs" (off), and "Show a space when you point at it", with a note under them. Turn each off and on: every masked space follows at once, icons sharp or blurred, names as letters or bars. With "Hide titles and tabs" on, the title, the lens's `… › Sub` title, every tab-group tab, and every per-space tab are bars, the title icon stays, a folded or compact space shows only bars, and no tooltip names the lens's folder; renaming the title shows the real title. With "Hide item names and details" off, item tooltips come back. With "Show a space when you point at it" off, pointing leaves a space masked, while `F2` and the arrow keys still reveal it, and with titles hidden too, `Ctrl`+wheel over it shows bars for the zoom pop-up's title. Cancel puts every choice back and repaints; Apply keeps them after a restart, and Export settings… carries them. |
| C36c (D35) | With a scratch `--config`, both with Takeover off and with Takeover on, and at least one normal space, one lens, and one tab group: bind a Quick-hide hotkey in **Settings > Hotkeys**, mark one space **Never hide** (via its space menu and via **Settings > This space > View > Quick-hide**, checking `Ctrl+Z` and Settings `Cancel`), and toggle **Quick-hide** from the tray (beside **Hide spaces**) and via the hotkey. Verify spaces without **Never hide** and loose desktop icons (Explorer's icons when takeover is off, the desktop layer when takeover is on) hide and return cleanly with Startup Out/In animations, **Never hide** spaces stay visible and interactive (and toggling **Never hide** while Quick-hidden updates the space live), and **Hide spaces** still hides only spaces. Toggle **Settings > Plinth > Desktop integration > Keep loose icons visible** (testing Apply and Cancel) and confirm loose icons stay visible during Quick-hide. While Quick-hidden, trigger **Peek spaces** / `Esc` and verify hidden spaces temporarily appear without flashing desktop icons and return to Quick-hidden on dismiss. Finally, verify both clean Exit (`Exit Plinth`) and a forced kill / `--debug` Crash while Quick-hidden restore Explorer's desktop icons. |
| P63 (C36c with D33) | With a scratch config and a focused Ctrl+F query, schedule `--verb hide` without clicking or pressing Alt or Win. Verify typing and Enter pass through and the caret stops. Show spaces and check the query remains. Repeat with Quick-hide and dismissing Peek while hidden. Verify a Never hide space keeps accepting filter input during Quick-hide. |
| P62 | In a disposable install, launch with a scratch config, `--new-space` and a verb. Make the installer fail to start. Confirm Plinth restarts that config once with no extra space or repeated command. |
| P61 | Filter a scratch lens, select a match, then rename it outside Plinth. Verify the count, rows, clicks and Enter agree after the rename, including when no matches remain. |
| P58b | With two disposable stored shortcuts, hold the second open and try deleting the space to the desktop and then to the Recycle Bin. Check the space remains usable, recovered shortcuts work, and the alert names any path still out of place. |
| P57 | Start with a scratch `--config` whose name has a 240-character stem and `.toml`, containing `version = 99` and `future_field = true` on separate lines. Check the startup alert identifies the file and backup failure and no replacement layout opens. |
| P59b | With a scratch config held against replacement (for example read-only or opened exclusively), change a setting and a hotkey in Settings and press OK: Settings reports the save failure, stays open with the draft editable, keeps the previous hotkey working, and makes no external startup or takeover change; Cancel puts the old settings back, and releasing the file then pressing OK commits once and closes Settings. |
| Rename & UI dialog polish | **[needs human]** At 100 % and 150 % DPI, in dark and light mode: (1) F2-rename a lone space (with and without an icon) and an active iconless tab in a tab group — confirm equal left-border-to-icon and icon-to-field spacing, no overlap onto the next tab, rounded accent-bordered box matching the filter bar, `IBeam` click-to-caret, horizontal scrolling on long titles, and no flash while typing; (2) on a clean consent config (`icon_downloads = Ask`), click the title icon (or Settings icon picker button) and confirm the download prompt appears **before** the icon picker opens; (3) open **Add apps** (verify Fluent themed checkboxes matching Settings, row-click toggling anywhere on a row, subtle search/list borders, bottom command bar, and dark disabled `Add` button); (4) open **Choose an icon** (`[Automatic]` `[No icon]` on the left, `[OK]` `[Cancel]` on the right, dark disabled `OK` until a glyph is chosen); (5) check **Custom shortcut** and `--debug` window group card frames/disabled buttons; (6) hover items and long labels in dark and light mode for themed `InfoTip` tooltips; (7) trigger `confirm`, `choose`, `alert` (e.g., Delete space / icon download consent / Reset to defaults / unreadable config or log-save error) and verify themed Plinth modal dialogs, Enter/Escape behavior, and non-blocking inline title rename. |
| DeskSpace → Plinth upgrade | **[needs human]** In Windows Sandbox or a spare user account, never your own: install `deskspace_0.4.1_x64-setup.exe` from the v0.4.1 release, make a space, turn on Start with Windows, and exit. (1) Run the new `plinth_<version>_x64-setup.exe` normally: its log shows "Removing DeskSpace"; afterwards Settings > Apps lists Plinth and not DeskSpace, `%LocalAppData%\DeskSpace.App` and the DeskSpace Start menu and desktop shortcuts are gone, `%AppData%\DeskSpace` and `%LocalAppData%\DeskSpace` are untouched, and Plinth starts with the space, its settings, and Start with Windows. (2) Uninstall Plinth, reinstall DeskSpace v0.4.1, start it with Take over the desktop on, and run the Plinth installer with `/P /R`, as DeskSpace's in-app update does: no prompt appears, DeskSpace closes, Explorer's icons return before Plinth starts, and DeskSpace is gone from Settings > Apps. |
| List views edge to edge | **[needs human]** At 100 % and 150 %, in light and dark, with Match Explorer's display on and then Custom with Edge padding at 24 px: a space in Details has no gap between the column header's line and the first row, and the header and the rows start at the space's left edge; the first row is fully visible, and scrolling to the end leaves no strip below the last row. List, Tiles, and Content start at the top-left corner with no margin, and a selected item's highlight is not clipped by the space's border. Shift+wheel in Details still reaches the last column, which ends at the right edge. Icons, Medium icons, and Small icons keep the 24 px padding. On a normal space, Fit to contents and resizing in Details still fit whole rows. |
| Scroll bar gaps | **[needs human]** At 100 % and 150 %, with Windows 11's corners and with Corners at 0 and at a large radius: in a Details space with more rows than fit, the scroll bar never touches the column header; scrolled to the top, the clear gap between the header's line and the bar equals, scrolled to the end, the gap between the bar and the bottom edge, and the gap above the status bar's line with the status bar on. An icon view's bar has equal gaps below the title bar and above the bottom; a List space's bar along the bottom has equal gaps at its left and right ends, and so does a Details space's sideways bar. The two Details bars still never touch. |
| Auto-hide scroll bar | **[needs human]** At 100 % and 150 %, in light and dark: Settings > All spaces > Background shows a "Scroll bar" card under Material with "Auto-hide scroll bar" and its note. Off (the default), scroll bars show as before. Turn it on: a space with more items than fit shows no scroll bar until the pointer enters it (title bar included); it hides when the pointer leaves. Click an item or empty space in it, then move the pointer away: the bar stays while the space has focus, and hides when you click the desktop or another space (which then shows its own). A Details space's sideways bar follows the same rule. It previews live, Cancel restores it, a space's own Background page overrides it, and a saved theme carries it. With `--debug`, no flicker or extra repaints while the pointer moves inside a space. |
| Scroll bar style | **[needs human]** At 100 % and 150 %, in light and dark: Settings > All spaces > Background's "Scroll bar" card lists, under the auto-hide note, "Scroll bar width", "Scroll bar ends", "Scroll bar color", "Custom scroll bar color" (greyed unless Color is Custom), and "Scroll bar opacity". The defaults look exactly as before. In a Details space with both bars: each width (Thin, Medium, Wide) widens both bars, they never touch, and each keeps equal gaps at its ends; Square gives square ends. Color "Windows accent color" follows the accent; "Custom" starts from the bar's current color, then the picker changes it. Opacity from 10 % to 100 % fades and solidifies the bar. Each previews live, Cancel restores it, a space's own Background page overrides it, and a saved theme carries it. |
| Scroll bar input | **[needs human]** At 100 % and 150 %, in Details with both bars, List and an icon view, drag each thumb to both ends, then release outside the space. Click and double-click the track on both sides. Check that each click pages toward the pointer, the other axis stays put and no item underneath opens, selects or drags. Try Thin and Wide, auto-hide, a short space and the status bar. Check the hand cursor on the track, item clicks next to it and resizing at the outer edge. |
| Fit to contents (D23, D29) | **[needs human]** At 100% and 150%, try the space menu, item menu and View page on a Details lens with a long name and wide values below the viewport. Compare with Explorer. Check that fitting widens and narrows the columns and lens together, preserves height and vertical scroll, and survives restart. Other lens views and locked spaces cannot fit. Try a large folder and a full normal space near the taskbar on a second monitor. Cancel a large fit, then Continue. Check that the result stays inside that work area, overflow scrolls, and one Ctrl+Z restores the size and widths. |
| Fit icon columns | **[needs human]** At 100 % and 150 %, fit a resized icon-view space containing two shortcuts from the space menu, item menu, and View page. It hugs two columns, and Undo restores the previous size. Add and remove shortcuts: an uncapped fitted space grows and shrinks up to its configured column count. Restart and check the size remains correct. |
| Lens context menus | **[needs human]** Scroll a Details lens midway through a long folder. Right-click the title and status bars. Both should open the space menu without selecting a hidden file. Check the column menu on the header and the Explorer menu on the first and last visible rows. Repeat on a normal space. |
| Windows OS-era themes (D55) | **[needs human]** At 100 % and 150 % DPI: (1) check Settings > All spaces > Theme & colors lists all built-in OS-era and modern themes (`BUILTIN_THEMES`) ahead of user `.plinth-theme.toml` files, with the default look matching **Windows 11**; (2) verify **Windows 11**, **Windows 10**, and **Windows 8** adapt to Windows accent, while **Windows 10 (non-accent)**, **Windows 8 (non-accent)**, **Windows Vista**, **Windows XP (Frutiger Aero)**, and the six modern presets (**Obsidian Glass**, **Nord Frost**, **Catppuccin Mocha**, **Adwaita Dark**, **Paper Light**, **Matcha Mist**) keep their fixed colors regardless of Windows accent; (3) verify **Windows Vista** looks light and airy like 2007 Aero glass (bright translucent AeroGlass title bar, soft white text glow, translucent glass body with diagonal sheen, translucent Aero scroll bar track/thumb, and glossy item pills/headers); (4) verify **Windows XP** Luna Blue glossy vertical gradient title bar with square bottom corners, and **Windows XP (Frutiger Aero)** translucent sky-blue Aero glass body with XP title shadow, eco-green check boxes, and square bottom corners; (5) verify **Windows 95–98** keeps its raised 3D border intact on all four edges (including the right-hand border and bottom status bar), inset blue title bar, unbroken sunken white content well around Details headers and items, flush classic scroll bars (including corner junction square when both vertical and horizontal bars show), classic raised/sunken grey title tabs with legible black labels, opaque navy selection with white inverted text, and crisp black/3D checkboxes; (6) check title-bar tab label legibility on **Windows XP**, **Windows XP (Frutiger Aero)**, and **Windows 8** (dark accent), and verify dragging a tab out of a group fits the detached space to its contents up to 30% of the monitor's usable area while keeping the pointer anchored on its title bar; (7) in **Windows 95–98**, **Windows XP**, **Windows XP (Frutiger Aero)**, **Windows Vista**, **Windows 10**, and **Windows 10 (non-accent)**, click classic/tracked scroll bar arrow buttons (step scroll), drag thumbs, and page tracks in both Details and icon views; (8) verify the six modern themes (**Obsidian Glass**, **Nord Frost**, **Catppuccin Mocha**, **Adwaita Dark**, **Paper Light**, **Matcha Mist**) render cleanly on Windows 11/10 with readable contrast and crisp borders; (9) apply different era/modern themes to two spaces at once and verify each renders its own chrome, title height, fonts, and space-anchored Zoom pop-up, while Settings/Debug/menus stay native Fluent; (10) confirm Cancel reverts All-spaces theme fonts, title height, animations, and defaults, and test `--verb apply-theme "Windows 95-98"`. |
| Pack dialogs & theme lookup | **[needs human]** With `./scripts/dev.ps1` (scratch `--config`): (1) open **Settings > All spaces > Theme & colors** and click **Save theme…** — verify the Save dialog opens in `<scratch>\themes` (created automatically if missing), save a custom theme, and verify it appears immediately in the **Theme** drop-down (and is selected when it matches the current look); (2) click **Load theme…** — verify the Open dialog opens in `<scratch>\themes` in single-select mode and previews the chosen theme; (3) open **Settings > Plinth > Backup & reset** and click **Export settings…** and **Import settings…** — verify both dialogs open in `<scratch>\backups` (single-select on Import); (4) test `plinth --config <scratch> --verb apply-theme "<saved theme name>"` and `--verb apply-theme "Windows 95-98"` both with Plinth running and on a cold launch. |

## Found while working

One line per issue noticed but not fixed: file, symptom, suggested task.

Triaged 2026-11-05: the folder watch's subtree listing became P47, the page
scroll's focus G13, and the settings header's keyboard path P48; the
`locking_mode` question was answered in `TOOLS.md`, and "Pick a task" was
refreshed.

- Measuring Explorer (P14b, 2026-11-11): UI Automation reads each item's rect in an Explorer window, `ShellFolderView.CurrentViewMode` and `IconSize` set the view, and `SetWindowPos` steps the width, so a script can measure what P16d and section B's "Explorer is the reference" ask a person to read off a screenshot. Suggested task: an `OnScreen.psm1` function that does it, with section O's rules.
- After Burn's masks and marks were trimmed (2026-11-15), the flames' CPU shading is what is left: about 0.6 ms a frame for a 1200 x 900 space, one `fire()` call per pixel, which multiplies with every space burning at once. Suggested task: shade the flames on the GPU, or a frame ahead on a worker thread as B50 plans for icons.
- `prune_missing` (`app/files.rs`) still reads every item of a space on the UI thread after an item action (a shell menu command, a drag out, a cut that was pasted elsewhere, a drop onto a lens), and `drag_item_out` calls `Path::exists` on the dragged items. A space that lists files on a share that has stopped answering stalls for seconds per such item then (P52's family); startup no longer does. Suggested task: send these through the icon worker as startup's check goes (`App::request_item_facts`), once it is decided that an item may stay listed for a moment after its file went.
- An item whose drive or share cannot be reached draws like any other, with a generic icon (2026-11-16, ROADMAP D3). Suggested task: decide whether it should look offline (dimmed, or a badge), and say so in its info tip.
- `icon_scale` and `space_scale` (`app/view/look.rs`, found 2026-12-01) take the desktop's icon size from `GetViewModeAndIconSize` as physical pixels. In an Explorer window at 125 % the view's icon size is a 96-DPI one: 96 draws an icon of about 120 px. If the desktop's view counts the same way, Match Explorer draws 48 px icons beside Explorer's 60 px at 125 %; not seen on the desktop itself. Suggested task: compare the two at 125 %, and scale the size if they differ.
- `win32_shield_keeps_spaces_above_rising_desktop_and_releases_cleanly` (`win32/space_window/zorder.rs`, found 2026-12-02) fails every run on the maintainer's machine at `pos1(shadow) < pos1(app)`, at `2e16223` too, while a debug Plinth was running. It makes real top-level windows, so the desktop's own z-order may be what it sees. Suggested task: rerun it with no Plinth running; if it still fails, scope its z-order reading to its own windows as `647f727` did for the mock shield test. On 2026-12-11 it failed once in a full workspace run on an agent's machine, then passed three runs alone and the next full run, so it is intermittent rather than constant.
- Hide from screen capture's reach (`win32/screen_capture.rs`, found 2026-12-12 in C25d): only a space, its shadow, and its animation overlays leave captures (D34), so a capture still shows the windows it opens that are not its own: the drag ghost and the shell's drag image of a drag from it, an item's info tip, the zoom pop-up with its title, the alignment guides while it moves, and its menus. Suggested task: decide which follow the space they come from; the ghost, the tip, the zoom pop-up, and the guides are runtime-wide, so each needs the space that opened it.
- A debug readout's dark style (`win32/debug_window/build.rs`, found 2026-12-12): `dark_mode::theme_children` picks a control's class from whether it has a scroll bar when the window is built or restyled, but each update of a readout shows or hides its bar. One that grows past `READOUT_MAX_LINES` while the window is open scrolls on a white bar in dark mode, and one that shrinks keeps `DarkMode_Explorer`'s light border, which the System section's Explorer readout shows. Suggested task: theme a readout again when its bar appears or disappears; a dark border on one that scrolls needs Plinth to draw the edit's border, as Notepad++ does.
- `drop_delete_space_with_stored_files_and_rename_item_round_trip` (`app/undo/mod.rs`, found 2026-12-13 in K20): failed once in a full workspace run at its `rename_space_item` assertion, then passed three runs alone and the next two full runs. Its scratch folder is unique to the test and the process, so the likely cause is the `std::fs::rename` of a just-moved `.lnk` losing to a scanner holding the file. Suggested task: if it fails again, log the rename's error in the test's closure before deciding whether to retry.
- `crates/plinth-app/src/app/pointer/space_events.rs` (B57, 2026-12-06): 0.0% line coverage (0/77 lines); `Ui`-coupled event routing. Suggested task: extract pure routing decisions or test after R20 introduces a `Ui` seam.
- `crates/plinth-app/src/app/debug/simulate.rs` (B57, 2026-12-06): 0.0% line coverage (0/74 lines); debug simulator handlers take `&mut Ui`. Suggested task: cover debug simulator actions after R20 separates `Ui`.
- `crates/plinth-app/src/app/debug/system.rs` (B57, 2026-12-06): 0.0% line coverage (0/47 lines); debug system readout formatting. Suggested task: unit-test formatting helpers and cover `Ui` calls after R20.
- `crates/plinth-app/src/main.rs` (B57, 2026-12-06): 0.0% line coverage (0/46 lines); binary entry point. Suggested task: keep thin; cover startup logic in `bootstrap.rs` and `cli.rs`.
- `crates/plinth-app/src/app/info_tip.rs` (B57, 2026-12-06): 0.0% line coverage (0/44 lines); hover info-tip target resolution calls `Ui`. Suggested task: extract pure target-and-point selection helper with unit tests, or cover after R20.
- `crates/plinth-app/src/app/effect.rs` (B57, 2026-12-06): 0.0% line coverage (0/34 lines); `App::run` dispatches `Effect`s to `&mut Ui`. Suggested task: cover `App::run` against a mock `Ui` once R20 introduces the platform trait.
- `crates/plinth-app/src/app/debug/config.rs` (B57, 2026-12-06): 0.0% line coverage (0/31 lines); debug config panel actions take `&mut Ui`. Suggested task: cover after R20 separates `Ui`.
- `crates/plinth-app/src/app/debug/takeover.rs` (B57, 2026-12-06): 0.0% line coverage (0/14 lines); debug takeover controls take `&mut Ui`. Suggested task: cover after R20 separates `Ui`.
- `crates/plinth-app/src/watchdog_main.rs` (B57, 2026-12-06): 0.0% line coverage (0/12 lines); `plinth-watchdog` binary entry point. Suggested task: keep thin; platform watchdog tests already cover its behavior.
- `crates/plinth-app/src/cli.rs` (B57, 2026-12-06): 0.0% line coverage (0/9 lines); `Cli::placement()` and `clap` flag parsing are untested. Suggested task: add unit tests for `Cli::try_parse_from` and `Cli::placement()`.
- `crates/plinth-core/src/id.rs` (B57, 2026-12-06): 0.0% line coverage (0/6 lines); `Display` impls for `SpaceId` and `ItemId` are never hit in unit tests. Suggested task: add a unit test asserting `space#<n>` and `item#<n>` formatting.
- `crates/plinth-app/src/app/debug/mod.rs` (B57, 2026-12-06): 4.7% line coverage (15/321 lines); debug window control dispatch and panel state. Suggested task: unit-test pure debug control state and cover `Ui` dispatch after R20.
- `crates/plinth-app/src/app/view/layer.rs` (B57, 2026-12-06): 13.7% line coverage (29/212 lines); desktop layer and takeover sync. Suggested task: extract pure reconciliation decisions and add unit tests, covering `Ui` paths after R20.
- `crates/plinth-app/src/app/pointer/hover.rs` (B57, 2026-12-06): 20.4% line coverage (41/201 lines); hover and cursor state updates. Suggested task: move pure hover/cursor transitions into tested helpers (and return `Effect`s per R17).
- `crates/plinth-app/src/app/menus/mod.rs` (B57, 2026-12-06): 22.7% line coverage (130/572 lines); menu display and command dispatch. Suggested task: test menu action handling as pure `Effect`-returning decisions per R17.
- `crates/plinth-app/src/app/settings_session.rs` (B57, 2026-12-06): 26.6% line coverage (182/685 lines); settings window open, preview, Apply, and Cancel orchestration. Suggested task: add unit tests for pure session/preview helpers and cover `Ui` paths after R20.
- `crates/plinth-app/src/app/drag.rs` (B57, 2026-12-06): 27.2% line coverage (80/294 lines); drag-to-rearrange and drag-out handlers. Suggested task: add unit tests for pure drag state transitions and cover OLE drag-out after R20.
- `crates/plinth-app/src/app/clipboard.rs` (B57, 2026-12-06): 27.2% line coverage (70/257 lines); cut/copy/paste handlers. Suggested task: test pure clipboard target and validation logic; cover `Ui` clipboard calls after R20.
- `crates/plinth-app/src/app/update.rs` (B57, 2026-12-06): 27.6% line coverage (78/283 lines); update-check/download/install state handling. Suggested task: add unit tests for `UpdateState` transitions and quiet-moment gating.
- `crates/plinth-app/src/app/hotkeys.rs` (B57, 2026-12-06): 28.3% line coverage (13/46 lines); global hotkey registration wrapper. Suggested task: cover `Hotkeys` slot registration logic against a `Ui` seam after R20.
- `crates/plinth-app/src/app/debug/input.rs` (B57, 2026-12-06): 30.0% line coverage (21/70 lines); debug input state formatting and controls. Suggested task: unit-test formatting helpers and cover `Ui` actions after R20.
- `crates/plinth-app/src/app/wheel.rs` (B57, 2026-12-06): 31.3% line coverage (26/83 lines); mouse wheel dispatch (`on_wheel` / scrolling). Suggested task: add unit tests for scroll clamping and cover `Ui` refresh after R20.
- `crates/plinth-app/src/app/debug/typography.rs` (B57, 2026-12-06): 34.8% line coverage (64/184 lines); debug typography controls. Suggested task: unit-test pure font-draft state helpers and cover `Ui` updates after R20.
- `crates/plinth-app/src/app/debug/diagnostics.rs` (B57, 2026-12-06): 35.2% line coverage (38/108 lines); diagnostics text builders and copy action. Suggested task: unit-test diagnostics formatting helpers.
- `crates/plinth-app/src/app/debug/animations.rs` (B57, 2026-12-06): 36.1% line coverage (48/133 lines); debug animation preview controls. Suggested task: unit-test control choices and cover `Ui` preview dispatch after R20.
- `crates/plinth-app/src/app/pointer/mod.rs` (B57, 2026-12-06): 37.8% line coverage (163/431 lines); pointer gesture state machine and `Ui` dispatch. Suggested task: extract pure gesture transitions per R17 and add unit tests.
- `crates/plinth-app/src/app/debug/windows.rs` (B57, 2026-12-06): 39.1% line coverage (36/92 lines); debug Windows section controls. Suggested task: unit-test table formatting and cover `Ui` toggles after R20.
- `crates/plinth-app/src/app/debug/table.rs` (B57, 2026-12-06): 40.9% line coverage (9/22 lines); `DebugSectionId::title()` is uncovered in tests. Suggested task: add a unit test checking `DebugSectionId::ALL` titles are non-empty and unique.
- `crates/plinth-app/src/app.rs` (B57, 2026-12-06): 42.2% line coverage (242/574 lines); `EventHandler::on_event` and lifecycle handlers. Suggested task: move pure event decisions to `Effect`-returning helpers and cover `on_event` after R20.
- `crates/plinth-app/src/app/files/mod.rs` (B57, 2026-12-06): 42.4% line coverage (153/361 lines); drop, prune, and file-transfer handlers. Suggested task: add unit tests for pure drop/prune planning and cover `Ui` file ops after R20.
- `crates/plinth-app/src/app/fonts.rs` (B57, 2026-12-06): 43.8% line coverage (21/48 lines); typography sync and font list loading. Suggested task: cover `Ui::set_typography` / font-load paths after R20.
- `crates/plinth-app/src/bootstrap.rs` (B57, 2026-12-06): 44.2% line coverage (92/208 lines); startup initialization, single-instance handoff, and seeding. Suggested task: unit-test pure startup/handoff helpers and cover `Ui` startup after R20.
- `crates/plinth-app/src/app/rename.rs` (B57, 2026-12-06): 45.3% line coverage (190/419 lines); inline rename lifecycle and caret timer. Suggested task: cover `Ui::capture_text_input` / rename commit edge cases after R20.
- `crates/plinth-app/src/app/visibility.rs` (B57, 2026-12-06): 47.1% line coverage (40/85 lines); show/hide, desktop verbs, and autostart sync. Suggested task: extract pure visibility transitions per R17 and cover registry/UI calls after R20.
