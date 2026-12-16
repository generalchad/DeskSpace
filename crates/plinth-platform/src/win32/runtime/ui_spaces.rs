//! Ui methods for space windows and the desktop layer.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::UI::WindowsAndMessaging::{IsWindowVisible, SW_HIDE, ShowWindow};

use super::*;
use crate::render::{ItemLayout, Way};

// Process state: whether the first scene has been pushed, so the startup
// timeline logs it once. Nothing clears it.
static FIRST_SCENE_PUSHED: AtomicBool = AtomicBool::new(false);

impl Ui {
    /// Creates space `id`'s window, hidden: `show_space` brings it in once
    /// its scene is pushed, so its first frame is never empty.
    pub fn create_space(
        &mut self,
        id: u64,
        rect: Rect,
        style: SpaceStyle,
    ) -> Result<(), PlatformError> {
        let Some((host, click_through, on_top, composition, exists)) = with_runtime(|runtime| {
            (
                runtime.host,
                runtime.click_through,
                runtime.on_top,
                runtime.composition,
                runtime.spaces.contains_key(&id),
            )
        }) else {
            return Err(PlatformError::NotRunning);
        };
        if exists {
            return Ok(());
        }
        let options = space_window::SpaceWindowOptions {
            id,
            rect,
            style,
            host,
            click_through,
            on_top,
            visible: false,
            composition,
        };
        let hwnd = space_window::create(options)?;
        with_runtime(|runtime| runtime.spaces.insert(id, hwnd));
        Ok(())
    }

    /// Plays `out` on space `id`'s window and then `back`, leaving it shown:
    /// the debug window's effect preview. Pressed again mid-way, it turns
    /// around. Does nothing while the spaces are hidden.
    pub fn preview_play(&mut self, id: u64, out: Play, back: Play) {
        if let Some(hwnd) = space_hwnd(id) {
            // SAFETY: a live space window, and no runtime borrow is held.
            unsafe { space_animation::preview(hwnd, out, back) };
        }
    }

    /// Moves every space above other windows, or back to the bottom, as
    /// `--on-top` places them; spaces created later follow too.
    pub fn set_on_top(&mut self, on_top: bool) {
        let Some(windows) = with_runtime(|runtime| {
            runtime.on_top = on_top;
            runtime.spaces.values().copied().collect::<Vec<_>>()
        }) else {
            return;
        };
        for hwnd in windows {
            space_window::set_on_top(hwnd, on_top);
        }
    }

    pub fn is_on_top(&self) -> bool {
        with_runtime(|runtime| runtime.on_top).unwrap_or(false)
    }

    /// Temporarily raises visible non-hosted spaces and their shadows above
    /// normal windows for Peek, or returns them above the desktop shell on
    /// dismiss without changing `runtime.on_top` (D32).
    pub fn set_peek(&mut self, active: bool) {
        space_window::set_peek(active);
    }

    /// Draws the edge of every space's shadow window, or stops, for this
    /// session: the debug window's check on where shadows sit (ROADMAP
    /// D15).
    pub fn set_shadows_outlined(&mut self, on: bool) {
        shadow_window::set_outlined(on);
        let windows = with_runtime(|runtime| runtime.spaces.values().copied().collect::<Vec<_>>())
            .unwrap_or_default();
        for hwnd in windows {
            space_window::sync_shadow(hwnd);
        }
    }

    pub fn shadows_outlined(&self) -> bool {
        shadow_window::outlined()
    }

    /// Brings a new space's window in with `play` (ROADMAP D12), unless the
    /// spaces are hidden; then it shows with the rest. A hidden tab stays
    /// hidden.
    pub fn show_space(&mut self, id: u64, play: Play) {
        let visible = with_runtime(|runtime| runtime.is_space_shown(id)).unwrap_or(false);
        if let (true, Some(hwnd)) = (visible, space_hwnd(id)) {
            // SAFETY: a live space window, and no runtime borrow is held.
            unsafe { space_animation::set_visible(hwnd, true, play) };
        }
    }

    /// Destroys space `id`'s window after it plays `play` (ROADMAP D12).
    /// The space is gone at once to every lookup, hiding included; the window
    /// stays only for the animation, taking no input or drops, and quitting
    /// destroys it with the rest.
    pub fn destroy_space(&mut self, id: u64, play: Play) {
        let Some(hwnd) = with_runtime(|runtime| {
            runtime.hidden_tabs.remove(&id);
            runtime.kept_visible.remove(&id);
            let hwnd = runtime.spaces.remove(&id)?;
            runtime.dying.push(hwnd);
            Some(hwnd)
        })
        .flatten() else {
            return;
        };
        // SAFETY: a live space window, and no runtime borrow is held.
        unsafe { space_animation::dismiss(hwnd, play) };
    }

    /// The width in pixels each of `labels` takes drawn on one line as an
    /// item's name in `layout` at `label_size` percent on a display of `dpi`,
    /// as a space's painter draws it (ROADMAP D25), for sizing a column to its labels. Each is a
    /// text layout on the UI thread, so pass only the candidates
    /// (`longest_by_chars`).
    pub fn measure_label_widths(
        &self,
        labels: &[&str],
        layout: ItemLayout,
        label_size: u8,
        dpi: u32,
    ) -> Vec<i32> {
        d2d::measure_label_widths(labels, layout, label_size, dpi)
    }

    pub fn space_ids(&self) -> Vec<u64> {
        with_runtime(|runtime| runtime.spaces.keys().copied().collect()).unwrap_or_default()
    }

    pub fn set_space_rect(&mut self, id: u64, rect: Rect) {
        if let Some(hwnd) = space_hwnd(id) {
            space_window::set_rect(hwnd, rect);
        }
    }

    pub fn set_space_scene(&mut self, id: u64, scene: SpaceScene) {
        if let Some(hwnd) = space_hwnd(id) {
            space_window::set_scene(hwnd, scene);
            if !FIRST_SCENE_PUSHED.swap(true, Ordering::Relaxed) {
                tracing::debug!(
                    elapsed_ms = crate::startup_millis(),
                    space = id,
                    "startup: first scene pushed"
                );
            }
        }
    }

    /// Sets the pointer shape over a space. Call it while handling a mouse
    /// event on that space; it lasts until changed or the mouse leaves.
    pub fn set_space_cursor(&mut self, id: u64, shape: CursorShape) {
        if let Some(hwnd) = space_hwnd(id) {
            space_window::set_cursor(hwnd, shape);
        }
    }

    pub fn set_space_style(&mut self, id: u64, style: SpaceStyle) {
        if let Some(hwnd) = space_hwnd(id) {
            space_window::set_style(hwnd, style);
        }
    }

    /// Shows or hides spaces with `play` (ROADMAP D12, D35); an animation
    /// already running the other way turns around from where it is. When
    /// hiding, spaces in `keep_visible` stay shown (for Quick-hide's "Never
    /// hide" spaces). Hidden tabs always stay hidden.
    pub fn set_spaces_visible(
        &mut self,
        visible: bool,
        keep_visible: &[u64],
        play: impl Fn(u64) -> Play,
    ) {
        let targets: Vec<(u64, HWND, bool)> = with_runtime(|runtime| {
            runtime.spaces_visible = visible;
            runtime.kept_visible.clear();
            if !visible {
                runtime.kept_visible.extend(keep_visible.iter().copied());
            }
            runtime
                .spaces
                .iter()
                .filter(|(id, _)| !runtime.hidden_tabs.contains(id))
                .map(|(id, hwnd)| (*id, *hwnd, runtime.is_space_shown(*id)))
                .collect()
        })
        .unwrap_or_default();
        for (id, hwnd, show) in targets {
            let way = if show { Way::In } else { Way::Out };
            let space_play = Play { way, ..play(id) };
            // SAFETY: space windows are owned by this runtime, and no
            // runtime borrow is held.
            unsafe { space_animation::set_visible(hwnd, show, space_play) };
        }
    }

    /// The spaces that are tabs their group does not show.
    pub fn hidden_tabs(&self) -> Vec<u64> {
        with_runtime(|runtime| runtime.hidden_tabs.iter().copied().collect()).unwrap_or_default()
    }

    /// Hides space `id`'s window at once, as a tab its group does not show,
    /// and keeps it hidden until `show_tab`, whatever shows the spaces.
    pub fn hide_tab(&mut self, id: u64) {
        with_runtime(|runtime| runtime.hidden_tabs.insert(id));
        if let Some(hwnd) = space_hwnd(id) {
            // SAFETY: a live space window, and no runtime borrow is held.
            unsafe { space_animation::set_visible(hwnd, false, Play::instant(Way::Out)) };
        }
    }

    /// Shows space `id`'s window at once as its group's tab, unless the
    /// spaces are hidden. When the tab it replaces, `over`, is on screen,
    /// it first takes that tab's place in the z-order, so the switch shows
    /// nothing in between once `over` hides.
    pub fn show_tab(&mut self, id: u64, over: Option<u64>) {
        let Some(visible) = with_runtime(|runtime| {
            runtime.hidden_tabs.remove(&id);
            runtime.is_space_shown(id)
        }) else {
            return;
        };
        let Some(hwnd) = space_hwnd(id).filter(|_| visible) else {
            return;
        };
        let below = over.and_then(space_hwnd).filter(|&below| {
            // SAFETY: a plain visibility query on a live window.
            unsafe { IsWindowVisible(below) }.as_bool()
        });
        if let Some(below) = below {
            space_window::place_above(hwnd, below);
        }
        // SAFETY: a live space window, and no runtime borrow is held.
        unsafe { space_animation::set_visible(hwnd, true, Play::instant(Way::In)) };
    }

    /// Folds space `id` to `rect` (its title bar) or unfolds it to `rect`,
    /// playing `play` (ROADMAP D12). The model has already changed; the
    /// `set_space_rect` that follows with the same rect leaves the roll be.
    pub fn fold_space(&mut self, id: u64, rect: Rect, play: Play) {
        if let Some(hwnd) = space_hwnd(id) {
            // SAFETY: a live space window, and no runtime borrow is held.
            unsafe { space_animation::fold(hwnd, rect, play) };
        }
    }

    /// Creates the chrome-less desktop layer window spanning `rect`, reusing
    /// the space window and painter. Idempotent: calling it again does nothing.
    /// It is a `WS_CHILD` of the desktop host when one is in use and top-level
    /// otherwise, so it sits behind the spaces (a top-level space always
    /// places itself directly above it). It is never topmost, even with
    /// `--on-top` (`SpaceWindowOptions::desktop_layer`).
    pub fn create_desktop_layer(
        &mut self,
        rect: Rect,
        style: SpaceStyle,
    ) -> Result<(), PlatformError> {
        let Some((host, click_through, layer_visible, exists)) = with_runtime(|runtime| {
            (
                runtime.host,
                runtime.click_through,
                runtime.layer_visible,
                runtime.layer.is_some(),
            )
        }) else {
            return Err(PlatformError::NotRunning);
        };
        if exists {
            return Ok(());
        }
        let mut options =
            space_window::SpaceWindowOptions::desktop_layer(rect, style, host, click_through);
        options.visible = layer_visible;
        let hwnd = space_window::create(options)?;
        // A new child goes above its siblings, so a hosted layer made after
        // the hosted spaces (takeover turned on from Settings) would cover
        // them.
        space_window::sink(hwnd);
        with_runtime(|runtime| runtime.layer = Some(hwnd));
        space_window::reanchor_desktop_stack();
        Ok(())
    }

    /// Re-anchors pinned top-level spaces and the desktop layer directly above
    /// the desktop shell window when needed.
    pub fn reanchor_desktop(&mut self) {
        space_window::reanchor_desktop_stack();
    }

    /// Sends the desktop layer back to the bottom, under any taskbar that
    /// fell below it (`TaskbarRow::is_blocked`).
    pub fn sink_desktop_layer(&mut self) {
        if let Some(hwnd) = with_runtime(|runtime| runtime.layer).flatten() {
            space_window::sink(hwnd);
        }
    }

    pub fn set_desktop_layer_rect(&mut self, rect: Rect) {
        if let Some(hwnd) = with_runtime(|runtime| runtime.layer).flatten() {
            space_window::set_rect(hwnd, rect);
        }
    }

    pub fn set_desktop_layer_scene(&mut self, scene: SpaceScene) {
        if let Some(hwnd) = with_runtime(|runtime| runtime.layer).flatten() {
            space_window::set_scene(hwnd, scene);
        }
    }

    pub fn destroy_desktop_layer(&mut self) {
        if let Some(hwnd) = with_runtime(|runtime| runtime.layer.take()).flatten() {
            // SAFETY: the layer window was created by this runtime.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    }

    pub fn has_desktop_layer(&self) -> bool {
        with_runtime(|runtime| runtime.layer.is_some()).unwrap_or(false)
    }

    /// Shows or hides the takeover desktop layer window (ROADMAP D35).
    /// Remembered in `layer_visible` so a layer recreated while hidden starts
    /// hidden too.
    pub fn set_desktop_layer_visible(&mut self, visible: bool) {
        let layer = with_runtime(|runtime| {
            runtime.layer_visible = visible;
            runtime.layer
        })
        .flatten();
        let Some(hwnd) = layer else {
            return;
        };
        // SAFETY: `hwnd` is the runtime's own desktop layer window, and no
        // runtime borrow is held.
        unsafe {
            if IsWindowVisible(hwnd).as_bool() == visible {
                return;
            }
            if visible {
                space_window::show(hwnd);
                space_window::sink(hwnd);
                space_window::reanchor_desktop_stack();
            } else {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    /// Shows `image` floating with its hotspot at `at` (desktop coordinates)
    /// while the app drags an item inside a space.
    pub fn show_drag_ghost(&mut self, image: &DragImage, at: Point) {
        // Checked out of the runtime: showing the window sends messages.
        let ghost = with_runtime(|runtime| runtime.drag_ghost.take()).flatten();
        let ghost = match ghost {
            Some(ghost) => Some(ghost),
            None => DragGhost::create()
                .map_err(|error| tracing::warn!(%error, "no drag ghost window"))
                .ok(),
        };
        if let Some(mut ghost) = ghost {
            ghost.show(image, desktop_to_screen(at));
            with_runtime(|runtime| runtime.drag_ghost = Some(ghost));
        }
    }

    /// Moves the image shown by `show_drag_ghost`.
    pub fn move_drag_ghost(&mut self, at: Point) {
        let at = desktop_to_screen(at);
        self.with_ghost(|ghost| ghost.move_to(at));
    }

    pub fn hide_drag_ghost(&mut self) {
        self.with_ghost(DragGhost::hide);
    }

    fn with_ghost(&mut self, f: impl FnOnce(&DragGhost)) {
        if let Some(ghost) = with_runtime(|runtime| runtime.drag_ghost.take()).flatten() {
            f(&ghost);
            with_runtime(|runtime| runtime.drag_ghost = Some(ghost));
        }
    }

    /// One-line pixel width of `text` in the title bar font at `dpi`.
    pub fn measure_title_width(&self, text: &str, dpi: u32) -> i32 {
        crate::render::d2d::measure_title_width(text, dpi)
    }

    /// Hit-tests `local_x` (window-local pixels) inside an active title rename
    /// box `rect` and returns the closest UTF-8 byte offset in `edit.text()`.
    pub fn hit_test_title_edit(
        &self,
        edit: &crate::edit::TextEdit,
        rect: Rect,
        local_x: i32,
        dpi: u32,
    ) -> usize {
        crate::render::d2d::hit_test_title_edit(edit, rect, local_x, dpi)
    }
}
