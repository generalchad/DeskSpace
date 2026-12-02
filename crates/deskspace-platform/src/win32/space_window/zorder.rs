//! Keeping top-level space windows and the desktop layer anchored directly
//! above the desktop shell window (`Progman` / `WorkerW` hosting
//! `SHELLDLL_DefView`), so Show Desktop (`Win+D`) cannot bury them behind the
//! raised desktop.

use std::cell::Cell;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    BeginDeferWindowPos, DeferWindowPos, EndDeferWindowPos, GW_HWNDNEXT, GW_HWNDPREV, GW_OWNER,
    GWL_EXSTYLE, GetTopWindow, GetWindow, GetWindowLongW, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOP,
    HWND_TOPMOST, IsIconic, IsWindow, IsWindowVisible, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WINDOWPOS,
    WS_EX_TOPMOST,
};

use crate::win32::shadow_window::ShadowWindow;
use crate::win32::{desktop_shell, runtime};

use super::{shadow_of, with_state};

thread_local! {
    // Process state: re-entrancy guard while `apply_stack_order` repositions
    // the pinned stack with `DeferWindowPos` / `SetWindowPos`, so
    // `on_window_pos_changing` does not rewrite the batch's explicit z-order.
    static REANCHORING: Cell<bool> = const { Cell::new(false) };
}

struct ReanchoringGuard;

impl ReanchoringGuard {
    fn enter() -> Self {
        REANCHORING.with(|cell| cell.set(true));
        Self
    }
}

impl Drop for ReanchoringGuard {
    fn drop(&mut self) {
        REANCHORING.with(|cell| cell.set(false));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TopWindow {
    hwnd: HWND,
    topmost: bool,
    visible: bool,
    owned_overlay: bool,
}

/// Moves a top-level space between its two placements: above every window
/// (`--on-top`), or directly above the desktop layer / desktop shell, where
/// `on_window_pos_changing` pins it as at creation. A desktop-hosted space
/// has only one placement.
pub(crate) fn set_on_top(hwnd: HWND, on_top: bool) {
    // SAFETY: `hwnd` is a live space window; the state borrow is short and
    // ends before SetWindowPos, whose WM_WINDOWPOSCHANGING reads the state.
    unsafe {
        let hosted = with_state(hwnd, |state| {
            state.on_top = on_top;
            state.hosted
        });
        if hosted != Some(false) {
            return;
        }
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        if on_top {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
        } else {
            let _ = SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
            let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
        }
    }
}

/// Sends `hwnd` to the bottom of its siblings, where the desktop layer
/// belongs: a top-level window lands where `on_window_pos_changing` pins it,
/// and a desktop-hosted one below the hosted spaces. A window kept above the
/// others (`--on-top`) stays there, since the bottom would drop its topmost
/// style.
pub(crate) fn sink(hwnd: HWND) {
    // SAFETY: `hwnd` is a live space window; the state borrow is short and
    // ends before SetWindowPos.
    unsafe {
        if with_state(hwnd, |state| state.on_top) != Some(false) {
            return;
        }
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
    }
}

/// Keeps top-level spaces under normal windows and directly above the desktop
/// layer (or the desktop shell when takeover is off).
pub(super) unsafe fn on_window_pos_changing(window: HWND, lparam: LPARAM) {
    if REANCHORING.with(Cell::get) {
        return;
    }
    // SAFETY: for WM_WINDOWPOSCHANGING lParam is null or a live WINDOWPOS the
    // system lets us edit; the state borrow is short.
    unsafe {
        let position = lparam.0 as *mut WINDOWPOS;
        let pinned = with_state(window, |state| {
            let shadow = state.shadow.as_ref().map(ShadowWindow::hwnd);
            (!state.hosted && !state.on_top).then_some(shadow)
        })
        .flatten();
        let Some(shadow) = pinned else {
            return;
        };
        if position.is_null() || (*position).flags.contains(SWP_NOZORDER) {
            return;
        }
        let layer = runtime::desktop_layer_window();
        let desktop = desktop_shell::icon_host();
        let floor = floor_for(window, layer, desktop);
        // The space's own shadow sits right under it, so the space is
        // directly above the floor when only its shadow is between them.
        let above_floor = floor.and_then(window_above).and_then(|above| {
            if Some(above) == shadow {
                window_above(above)
            } else {
                Some(above)
            }
        });
        match insert_after(window, floor, above_floor) {
            Some(after) => (*position).hwndInsertAfter = after,
            None => (*position).flags |= SWP_NOZORDER,
        }
    }
}

/// Ensures every visible, pinned top-level space (with its shadow) and the
/// visible top-level desktop layer sit directly above the desktop shell
/// window (`desktop_shell::icon_host`), restoring any window that was
/// minimized directly. No-op when desktop-hosted or already seated.
pub(crate) fn reanchor_desktop_stack() {
    if runtime::has_host() || REANCHORING.with(Cell::get) {
        return;
    }
    let Some(desktop) = desktop_shell::icon_host() else {
        return;
    };
    let (layer, spaces) = runtime::pinned_surface_windows();
    let pinned_spaces: Vec<HWND> = spaces
        .into_iter()
        .filter(|&hwnd| {
            // SAFETY: short non-re-entrant state read on a space window.
            let pinned = unsafe { with_state(hwnd, |state| !state.hosted && !state.on_top) };
            pinned == Some(true)
        })
        .collect();
    reanchor_against_desktop(desktop, &pinned_spaces, layer);
}

fn reanchor_against_desktop(desktop: HWND, spaces: &[HWND], layer: Option<HWND>) {
    // SAFETY: plain window state and z-order queries on live windows of this
    // thread (and read-only queries on top-level windows).
    unsafe {
        let mut visible_spaces: Vec<HWND> = spaces
            .iter()
            .copied()
            .filter(|&hwnd| is_live_visible_restored(hwnd))
            .collect();
        let visible_layer = layer.filter(|&hwnd| is_live_visible_restored(hwnd));
        if visible_spaces.is_empty() && visible_layer.is_none() {
            return;
        }
        let z_order = enumerate_top_windows(&visible_spaces);
        visible_spaces.sort_by_key(|&hwnd| {
            z_order
                .iter()
                .position(|entry| entry.hwnd == hwnd)
                .unwrap_or(usize::MAX)
        });
        let mut stack = Vec::with_capacity(visible_spaces.len() * 2 + 1);
        for space in visible_spaces {
            stack.push(space);
            if let Some(shadow) = shadow_of(space)
                && IsWindowVisible(shadow).as_bool()
            {
                stack.push(shadow);
            }
        }
        if let Some(layer) = visible_layer {
            stack.push(layer);
        }
        if let Some(after) = plan_reanchor(&z_order, &stack, desktop) {
            apply_stack_order(&stack, after);
        }
    }
}

/// True if `hwnd` is a live, visible window; restores it without activation if
/// it was minimized directly.
unsafe fn is_live_visible_restored(hwnd: HWND) -> bool {
    // SAFETY: caller ensures `hwnd` came from our runtime; `ShowWindow`
    // only runs if something minimized a space directly.
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        true
    }
}

/// Top-level windows in z-order, top first.
unsafe fn enumerate_top_windows(pinned_spaces: &[HWND]) -> Vec<TopWindow> {
    let mut list = Vec::new();
    // SAFETY: read-only traversal of top-level windows via `GetTopWindow` and
    // `GetWindow`; neither sends window messages.
    unsafe {
        let mut current = GetTopWindow(None).ok();
        while let Some(hwnd) = current {
            if hwnd.is_invalid() {
                break;
            }
            let style = WINDOW_EX_STYLE(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32);
            let owner = GetWindow(hwnd, GW_OWNER).ok();
            let owned_overlay = owner.is_some_and(|owner| pinned_spaces.contains(&owner));
            list.push(TopWindow {
                hwnd,
                topmost: style.contains(WS_EX_TOPMOST),
                visible: IsWindowVisible(hwnd).as_bool(),
                owned_overlay,
            });
            current = GetWindow(hwnd, GW_HWNDNEXT).ok();
        }
    }
    list
}

/// Moves `stack` (top-to-bottom) atomically so its top window sits directly
/// below `insert_after`. Never passes `SWP_SHOWWINDOW` or activates.
unsafe fn apply_stack_order(stack: &[HWND], insert_after: HWND) {
    let _guard = ReanchoringGuard::enter();
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: every HWND in `stack` is a live window on this thread, and
    // `ReanchoringGuard` prevents `on_window_pos_changing` from fighting
    // the batch. Falls back to individual `SetWindowPos` calls if DWP fails.
    unsafe {
        if let Ok(mut hdwp) = BeginDeferWindowPos(stack.len() as i32) {
            let mut after = insert_after;
            let mut ok = true;
            for &hwnd in stack {
                match DeferWindowPos(hdwp, hwnd, Some(after), 0, 0, 0, 0, flags) {
                    Ok(next) => {
                        hdwp = next;
                        after = hwnd;
                    }
                    Err(_) => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && EndDeferWindowPos(hdwp).is_ok() {
                return;
            }
        }
        let mut after = insert_after;
        for &hwnd in stack {
            let _ = SetWindowPos(hwnd, Some(after), 0, 0, 0, 0, flags);
            after = hwnd;
        }
    }
}

/// The window `window` must sit directly above:
/// - the desktop shell window when `window` is the layer, or when no layer
///   exists;
/// - the layer when `window` is a space and a layer exists.
fn floor_for(window: HWND, layer: Option<HWND>, desktop: Option<HWND>) -> Option<HWND> {
    match layer {
        Some(layer) if layer == window => desktop,
        Some(layer) => Some(layer),
        None => desktop,
    }
}

/// Where a pinned top-level window goes when its z-order changes, as the
/// `hwndInsertAfter` to use, or `None` to stay where it is. `above_floor` is
/// the non-topmost window directly above `floor`, if any.
fn insert_after(window: HWND, floor: Option<HWND>, above_floor: Option<HWND>) -> Option<HWND> {
    match floor {
        None => Some(HWND_BOTTOM),
        Some(floor) if floor == window => Some(HWND_BOTTOM),
        Some(_) => match above_floor {
            Some(above) if above == window => None,
            Some(above) => Some(above),
            // Only topmost windows are above the floor, so the top of the
            // non-topmost band is the slot directly above it.
            None => Some(HWND_TOP),
        },
    }
}

/// Plans whether `stack` needs re-anchoring above `desktop`. Returns `None`
/// when every window in `stack` is already in order directly above `desktop`
/// with no foreign visible window between them and `desktop`. Otherwise
/// returns the `hwndInsertAfter` target for the top window of `stack`.
fn plan_reanchor(z_order: &[TopWindow], stack: &[HWND], desktop: HWND) -> Option<HWND> {
    if stack.is_empty() {
        return None;
    }
    let desktop_pos = z_order.iter().position(|w| w.hwnd == desktop)?;
    if is_already_seated(z_order, stack, desktop_pos) {
        return None;
    }
    for w in z_order[..desktop_pos].iter().rev() {
        if stack.contains(&w.hwnd) || w.owned_overlay {
            continue;
        }
        if w.topmost {
            return Some(HWND_TOP);
        }
        return Some(w.hwnd);
    }
    Some(HWND_TOP)
}

fn is_already_seated(z_order: &[TopWindow], stack: &[HWND], desktop_pos: usize) -> bool {
    let mut previous = None;
    let mut first = None;
    for &hwnd in stack {
        let Some(pos) = z_order.iter().position(|w| w.hwnd == hwnd) else {
            return false;
        };
        if pos >= desktop_pos {
            return false;
        }
        if let Some(prev) = previous
            && pos <= prev
        {
            return false;
        }
        if first.is_none() {
            first = Some(pos);
        }
        previous = Some(pos);
    }
    let Some(first) = first else {
        return true;
    };
    !z_order[first..desktop_pos]
        .iter()
        .any(|w| w.visible && !w.owned_overlay && !stack.contains(&w.hwnd))
}

/// The window directly above `window` in the z-order, unless it is topmost.
/// Then `HWND_TOP` names the same slot for a non-topmost window, without
/// positioning it relative to a topmost one.
/// https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos#remarks
pub(crate) fn window_above(window: HWND) -> Option<HWND> {
    // SAFETY: plain z-order and style queries; neither sends a message.
    unsafe {
        let above = GetWindow(window, GW_HWNDPREV).ok()?;
        let style = WINDOW_EX_STYLE(GetWindowLongW(above, GWL_EXSTYLE) as u32);
        (!style.contains(WS_EX_TOPMOST)).then_some(above)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    };
    use windows::core::w;

    fn window(id: usize) -> HWND {
        HWND(id as *mut core::ffi::c_void)
    }

    fn row(id: usize, topmost: bool, visible: bool, owned_overlay: bool) -> TopWindow {
        TopWindow {
            hwnd: window(id),
            topmost,
            visible,
            owned_overlay,
        }
    }

    #[test]
    fn without_a_floor_a_space_goes_to_the_bottom() {
        assert_eq!(insert_after(window(1), None, None), Some(HWND_BOTTOM));
    }

    #[test]
    fn floor_for_selects_desktop_for_layer_and_layer_for_spaces() {
        let (space, layer, desktop) = (window(1), window(9), window(99));
        assert_eq!(floor_for(layer, Some(layer), Some(desktop)), Some(desktop));
        assert_eq!(floor_for(space, Some(layer), Some(desktop)), Some(layer));
        assert_eq!(floor_for(space, None, Some(desktop)), Some(desktop));
        assert_eq!(floor_for(space, None, None), None);
    }

    #[test]
    fn a_space_goes_directly_above_its_floor() {
        let (space, other, layer) = (window(1), window(2), window(9));
        assert_eq!(insert_after(space, Some(layer), Some(other)), Some(other));
        // Already directly above the floor: it stays put.
        assert_eq!(insert_after(space, Some(layer), Some(space)), None);
        // Nothing but topmost windows above the floor.
        assert_eq!(insert_after(space, Some(layer), None), Some(HWND_TOP));
    }

    #[test]
    fn plan_reanchor_skips_when_already_seated_above_desktop() {
        // [Taskbar(topmost), App1, Space1, Shadow1, Layer, Desktop]
        let z = [
            row(100, true, true, false),
            row(200, false, true, false),
            row(1, false, true, false),
            row(2, false, true, false),
            row(3, false, true, false),
            row(99, false, true, false),
        ];
        let stack = [window(1), window(2), window(3)];
        assert_eq!(plan_reanchor(&z, &stack, window(99)), None);
    }

    #[test]
    fn plan_reanchor_raises_stack_above_raised_desktop_on_win_d() {
        // Win+D raised Desktop above App1 and the stack:
        // [Taskbar(topmost), Desktop, App1, Space1, Shadow1, Layer]
        let z = [
            row(100, true, true, false),
            row(99, false, true, false),
            row(200, false, true, false),
            row(1, false, true, false),
            row(2, false, true, false),
            row(3, false, true, false),
        ];
        let stack = [window(1), window(2), window(3)];
        assert_eq!(plan_reanchor(&z, &stack, window(99)), Some(HWND_TOP));

        // Once placed directly above Desktop, a repeat pass does nothing:
        // [Taskbar(topmost), Space1, Shadow1, Layer, Desktop, App1]
        let seated = [
            row(100, true, true, false),
            row(1, false, true, false),
            row(2, false, true, false),
            row(3, false, true, false),
            row(99, false, true, false),
            row(200, false, true, false),
        ];
        assert_eq!(plan_reanchor(&seated, &stack, window(99)), None);
    }

    #[test]
    fn plan_reanchor_places_stack_below_apps_when_desktop_lowers() {
        // 2nd Win+D restored App1 and App2, with App2 ending up between Layer and Desktop:
        // [Taskbar(topmost), App1, Space1, Shadow1, Layer, App2, Desktop]
        let z = [
            row(100, true, true, false),
            row(200, false, true, false),
            row(1, false, true, false),
            row(2, false, true, false),
            row(3, false, true, false),
            row(201, false, true, false),
            row(99, false, true, false),
        ];
        let stack = [window(1), window(2), window(3)];
        assert_eq!(plan_reanchor(&z, &stack, window(99)), Some(window(201)));
    }

    #[test]
    fn plan_reanchor_places_stack_under_app_opened_over_raised_desktop() {
        // User opened App1 after Win+D:
        // [Taskbar(topmost), App1, Desktop, Space1, Shadow1, Layer]
        let z = [
            row(100, true, true, false),
            row(200, false, true, false),
            row(99, false, true, false),
            row(1, false, true, false),
            row(2, false, true, false),
            row(3, false, true, false),
        ];
        let stack = [window(1), window(2), window(3)];
        assert_eq!(plan_reanchor(&z, &stack, window(99)), Some(window(200)));
    }

    #[test]
    fn plan_reanchor_works_without_takeover_layer() {
        // Takeover off: stack is just [Space1, Shadow1].
        let z = [
            row(100, true, true, false),
            row(99, false, true, false),
            row(1, false, true, false),
            row(2, false, true, false),
        ];
        let stack = [window(1), window(2)];
        assert_eq!(plan_reanchor(&z, &stack, window(99)), Some(HWND_TOP));
    }

    #[test]
    fn plan_reanchor_fixes_space_that_fell_below_layer() {
        // [App1, Layer, Space1, Desktop] -> stack order is wrong
        let z = [
            row(200, false, true, false),
            row(3, false, true, false),
            row(1, false, true, false),
            row(99, false, true, false),
        ];
        let stack = [window(1), window(3)];
        assert_eq!(plan_reanchor(&z, &stack, window(99)), Some(window(200)));
    }

    #[test]
    fn plan_reanchor_ignores_invisible_windows_and_owned_overlays() {
        // Hidden window and owned overlay inside the stack do not trigger churn.
        let z = [
            row(200, false, true, false),
            row(1, false, true, false),
            row(50, false, true, true), // owned overlay
            row(2, false, true, false),
            row(60, false, false, false), // invisible foreign window
            row(3, false, true, false),
            row(99, false, true, false),
        ];
        let stack = [window(1), window(2), window(3)];
        assert_eq!(plan_reanchor(&z, &stack, window(99)), None);
    }

    #[test]
    fn plan_reanchor_sinks_below_non_topmost_taskbar_and_handles_missing_desktop() {
        let z = [
            row(1, false, true, false),
            row(3, false, true, false),
            row(77, false, true, false), // non-topmost taskbar below layer
            row(99, false, true, false),
        ];
        let stack = [window(1), window(3)];
        assert_eq!(plan_reanchor(&z, &stack, window(99)), Some(window(77)));

        // Desktop missing from z-order -> None
        assert_eq!(plan_reanchor(&z[..3], &stack, window(99)), None);
    }

    #[test]
    fn win32_reanchor_tracks_a_mock_desktop_window_up_and_down() {
        let make = |title| -> HWND {
            // SAFETY: creates visible off-screen static popups on this thread;
            // all are destroyed before the test returns.
            unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    w!("Static"),
                    title,
                    WS_POPUP | windows::Win32::UI::WindowsAndMessaging::WS_VISIBLE,
                    -30000,
                    -30000,
                    40,
                    40,
                    None,
                    None,
                    None,
                    None,
                )
                .expect("test popup window")
            }
        };
        let app = make(w!("app"));
        let desktop = make(w!("desktop"));
        let space = make(w!("space"));
        let layer = make(w!("layer"));

        // Initially: simulate Win+D raising `desktop` above `app`, burying `space` and `layer`.
        // SAFETY: all four HWNDs are live on this thread.
        unsafe {
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            let _ = SetWindowPos(desktop, Some(HWND_TOP), 0, 0, 0, 0, flags);
            let _ = SetWindowPos(app, Some(desktop), 0, 0, 0, 0, flags);
            let _ = SetWindowPos(space, Some(app), 0, 0, 0, 0, flags);
            let _ = SetWindowPos(layer, Some(space), 0, 0, 0, 0, flags);

            reanchor_against_desktop(desktop, &[space], Some(layer));

            let z = enumerate_top_windows(&[space]);
            let pos = |h| z.iter().position(|w| w.hwnd == h).unwrap();
            assert!(pos(space) < pos(layer));
            assert!(pos(layer) < pos(desktop));
            assert!(pos(desktop) < pos(app));

            // Simulate 2nd Win+D: `app` rises above `desktop`, `desktop` sinks below `app`.
            let _ = SetWindowPos(app, Some(HWND_TOP), 0, 0, 0, 0, flags);
            let _ = SetWindowPos(desktop, Some(app), 0, 0, 0, 0, flags);

            reanchor_against_desktop(desktop, &[space], Some(layer));

            let z2 = enumerate_top_windows(&[space]);
            let pos2 = |h| z2.iter().position(|w| w.hwnd == h).unwrap();
            assert!(pos2(app) < pos2(space));
            assert!(pos2(space) < pos2(layer));
            assert!(pos2(layer) < pos2(desktop));

            for w in [app, desktop, space, layer] {
                let _ = DestroyWindow(w);
            }
        }
    }
}
