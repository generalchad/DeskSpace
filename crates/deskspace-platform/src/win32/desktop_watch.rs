//! Watches Windows foreground and minimize events so top-level spaces and the
//! desktop layer stay anchored directly above the desktop shell window across
//! `Win+D`, Show Desktop taskbar clicks, and Explorer restarts.
//!
//! Uses `SetWinEventHook` (`WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS`)
//! on the UI thread with no polling: idle CPU stays 0.00 %. Two short
//! one-shot settle timers (50 ms and 150 ms) follow a shell transition to
//! catch late Explorer z-order changes.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, KillTimer, PostMessageW, SetTimer, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS,
};

use crate::win32::{desktop_icons, desktop_shell, messages, space_window};

/// Short one-shot follow-up delays after a shell transition, to catch late
/// Explorer z-order settlement without continuous polling.
const SETTLE_DELAYS_MS: [u32; 2] = [50, 150];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct SettleSchedule {
    active: bool,
    step: usize,
}

impl SettleSchedule {
    fn arm(&mut self) -> u32 {
        self.active = true;
        self.step = 1;
        SETTLE_DELAYS_MS[0]
    }

    fn advance(&mut self) -> Option<u32> {
        if !self.active || self.step >= SETTLE_DELAYS_MS.len() {
            self.active = false;
            return None;
        }
        let delay = SETTLE_DELAYS_MS[self.step];
        self.step += 1;
        Some(delay)
    }

    fn disarm(&mut self) {
        self.active = false;
        self.step = 0;
    }
}

#[derive(Default)]
struct WatchState {
    controller: Option<HWND>,
    hooks: Vec<HWINEVENTHOOK>,
    pending: bool,
    timer: usize,
    schedule: SettleSchedule,
}

thread_local! {
    // Process state: UI-thread WinEvent hooks, coalescing flag, and one-shot
    // settle timer for `Win+D` z-order protection. `start` installs them and
    // `stop` unhooks and disarms them.
    static WATCH: RefCell<WatchState> = RefCell::new(WatchState::default());
}

/// Installs UI-thread `SetWinEventHook` watchers for foreground, minimize, and
/// virtual-desktop switches when spaces run top-level. Idempotent.
pub(crate) fn start(controller: HWND) {
    let already_running = WATCH.with_borrow(|state| !state.hooks.is_empty());
    if already_running {
        return;
    }
    WATCH.with_borrow_mut(|state| {
        state.controller = Some(controller);
        state.pending = false;
        state.schedule.disarm();
    });

    let ranges = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        (EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_DESKTOPSWITCH),
    ];
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    let mut hooks = Vec::with_capacity(ranges.len());
    for (min, max) in ranges {
        // SAFETY: `win_event_proc` is a static extern function on the UI
        // thread, which pumps messages; `WINEVENT_OUTOFCONTEXT` requires no
        // DLL module handle.
        let hook = unsafe { SetWinEventHook(min, max, None, Some(win_event_proc), 0, 0, flags) };
        if hook.is_invalid() {
            tracing::warn!(min, max, "could not install WinEvent hook");
        } else {
            hooks.push(hook);
        }
    }
    WATCH.with_borrow_mut(|state| state.hooks = hooks);
}

/// Removes all installed WinEvent hooks and cancels any pending settle timer.
/// Idempotent.
pub(crate) fn stop() {
    let (hooks, timer) = WATCH.with_borrow_mut(|state| {
        state.controller = None;
        state.pending = false;
        state.schedule.disarm();
        (
            std::mem::take(&mut state.hooks),
            std::mem::replace(&mut state.timer, 0),
        )
    });
    // SAFETY: every hook and timer came from this thread and is released once.
    unsafe {
        for hook in hooks {
            let _ = UnhookWinEvent(hook);
        }
        if timer != 0 {
            let _ = KillTimer(None, timer);
        }
    }
}

/// Coalesces a re-anchor request to the controller and arms the short settle
/// sequence. Used by minimize/desktop-switch hooks and `TaskbarCreated`.
pub(crate) fn schedule_reanchor() {
    let post = WATCH.with_borrow_mut(|state| {
        let controller = state.controller?;
        if state.pending {
            return None;
        }
        state.pending = true;
        Some(controller)
    });
    if let Some(controller) = post {
        // SAFETY: posting to our own live controller window.
        unsafe {
            let _ = PostMessageW(
                Some(controller),
                messages::REANCHOR_DESKTOP,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
    arm_settle();
}

/// Handles `messages::REANCHOR_DESKTOP` on the controller window.
pub(crate) fn on_reanchor_message() {
    WATCH.with_borrow_mut(|state| state.pending = false);
    space_window::reanchor_desktop_stack();
}

fn arm_settle() {
    let setup = WATCH.with_borrow_mut(|state| {
        state.controller?;
        let delay = state.schedule.arm();
        let old_timer = std::mem::replace(&mut state.timer, 0);
        Some((old_timer, delay))
    });
    let Some((old_timer, delay)) = setup else {
        return;
    };
    // SAFETY: windowless timers owned by this thread.
    unsafe {
        if old_timer != 0 {
            let _ = KillTimer(None, old_timer);
        }
        let new_timer = SetTimer(None, 0, delay, Some(on_settle_timer));
        if new_timer != 0 {
            WATCH.with_borrow_mut(|state| {
                if state.controller.is_some() {
                    state.timer = new_timer;
                } else {
                    let _ = KillTimer(None, new_timer);
                }
            });
        }
    }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    let active = WATCH.with_borrow(|state| state.controller.is_some());
    if !active {
        return;
    }
    match event {
        EVENT_SYSTEM_FOREGROUND => {
            space_window::reanchor_desktop_stack();
            if !hwnd.is_invalid() && desktop_shell::is_desktop_window(hwnd) {
                desktop_icons::rehide_if_active();
            }
            arm_settle();
        }
        EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND | EVENT_SYSTEM_DESKTOPSWITCH => {
            schedule_reanchor();
        }
        _ => {}
    }
}

unsafe extern "system" fn on_settle_timer(_hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    // SAFETY: windowless timer owned by this thread; kill it right away so
    // it never keeps firing once the short schedule finishes.
    unsafe {
        let _ = KillTimer(None, id);
    }
    let next = WATCH.with_borrow_mut(|state| {
        if state.timer == id {
            state.timer = 0;
        }
        state.controller?;
        state.schedule.advance()
    });
    space_window::reanchor_desktop_stack();
    if let Some(delay) = next {
        // SAFETY: windowless timer owned by this thread.
        let new_timer = unsafe { SetTimer(None, 0, delay, Some(on_settle_timer)) };
        if new_timer != 0 {
            WATCH.with_borrow_mut(|state| {
                if state.controller.is_some() {
                    state.timer = new_timer;
                } else {
                    // SAFETY: stopped meanwhile, clean up immediately.
                    unsafe {
                        let _ = KillTimer(None, new_timer);
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settle_schedule_fires_twice_then_disarms() {
        let mut schedule = SettleSchedule::default();
        assert_eq!(schedule.advance(), None);

        assert_eq!(schedule.arm(), SETTLE_DELAYS_MS[0]);
        assert_eq!(schedule.advance(), Some(SETTLE_DELAYS_MS[1]));
        assert_eq!(schedule.advance(), None);
        assert_eq!(schedule.advance(), None);
    }

    #[test]
    fn rearming_mid_schedule_restarts_from_the_first_delay() {
        let mut schedule = SettleSchedule::default();
        assert_eq!(schedule.arm(), SETTLE_DELAYS_MS[0]);
        assert_eq!(schedule.arm(), SETTLE_DELAYS_MS[0]);
        assert_eq!(schedule.advance(), Some(SETTLE_DELAYS_MS[1]));
        schedule.disarm();
        assert_eq!(schedule.advance(), None);
    }
}
