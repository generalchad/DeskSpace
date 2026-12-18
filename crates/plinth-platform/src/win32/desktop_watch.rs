//! Watches Windows foreground, minimize, shell-reorder, and raw keyboard
//! events so top-level spaces and the desktop layer stay anchored directly
//! above the desktop shell window across `Win+D`, Show Desktop taskbar clicks,
//! and Explorer restarts without a visible flicker.
//!
//! Uses `SetWinEventHook` (`WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS`)
//! and `RIDEV_INPUTSINK` raw keyboard input on the UI thread with no polling:
//! idle CPU stays 0.00 %. When `Win+D` is pressed while an app covers the
//! desktop, the pinned stack stays below taskbars while the shell is raised
//! and focused. A foreground event releases it even for Plinth's own dialogs.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_D, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
    RIDEV_INPUTSINK, RIDEV_REMOVE, RIM_TYPEKEYBOARD, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_REORDER, EVENT_OBJECT_SHOW, EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GetClassNameW, GetDesktopWindow,
    GetForegroundWindow, GetWindowThreadProcessId, KillTimer, OBJID_WINDOW, PostMessageW,
    RI_KEY_BREAK, SetTimer, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

use crate::win32::{desktop_icons, desktop_shell, messages, restack_guard, space_window, system};

/// HID generic desktop / keyboard usage pair for `RegisterRawInputDevices`.
/// https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/top-level-collections-opened-by-windows-for-system-use
const HID_USAGE_PAGE_GENERIC: u16 = 0x01;
const HID_USAGE_GENERIC_KEYBOARD: u16 = 0x06;

/// Short one-shot follow-up delays after a shell transition, to catch late
/// Explorer z-order settlement without continuous polling.
const SETTLE_DELAYS_MS: [u32; 3] = [16, 48, 120];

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
    shell_hooks: Vec<HWINEVENTHOOK>,
    raw_input_registered: bool,
    d_held: bool,
    pending: bool,
    timer: usize,
    schedule: SettleSchedule,
}

thread_local! {
    // Process state: UI-thread WinEvent hooks, raw-input state, coalescing
    // flag, and one-shot settle timer for `Win+D` z-order protection. `start`
    // installs them and `stop` unhooks, unregisters, and disarms them.
    static WATCH: RefCell<WatchState> = RefCell::new(WatchState::default());
}

/// Installs UI-thread `SetWinEventHook` watchers and raw keyboard input for
/// `Win+D` protection when spaces run top-level. Idempotent.
pub(crate) fn start(controller: HWND) {
    let already_running = WATCH.with_borrow(|state| {
        !state.hooks.is_empty() || !state.shell_hooks.is_empty() || state.raw_input_registered
    });
    if already_running {
        return;
    }
    WATCH.with_borrow_mut(|state| {
        state.controller = Some(controller);
        state.d_held = false;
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
        let flags = if min == EVENT_SYSTEM_FOREGROUND {
            WINEVENT_OUTOFCONTEXT
        } else {
            flags
        };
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
    let shell_hooks = install_shell_hooks();
    let raw_input_registered = register_raw_keyboard(controller);
    WATCH.with_borrow_mut(|state| {
        state.hooks = hooks;
        state.shell_hooks = shell_hooks;
        state.raw_input_registered = raw_input_registered;
    });
}

/// Removes all installed WinEvent hooks, unregisters raw input, cancels any
/// pending settle timer, and releases any active `Win+D` shield. Idempotent.
pub(crate) fn stop() {
    let (hooks, shell_hooks, raw_input_registered, timer) = WATCH.with_borrow_mut(|state| {
        state.controller = None;
        state.d_held = false;
        state.pending = false;
        state.schedule.disarm();
        (
            std::mem::take(&mut state.hooks),
            std::mem::take(&mut state.shell_hooks),
            std::mem::replace(&mut state.raw_input_registered, false),
            std::mem::replace(&mut state.timer, 0),
        )
    });
    if raw_input_registered {
        unregister_raw_keyboard();
    }
    // SAFETY: every hook and timer came from this thread and is released once.
    unsafe {
        for hook in hooks.into_iter().chain(shell_hooks) {
            let _ = UnhookWinEvent(hook);
        }
        if timer != 0 {
            let _ = KillTimer(None, timer);
        }
    }
    space_window::release_show_desktop_shield();
    space_window::set_peek(false);
}

/// Re-binds the Explorer desktop-thread WinEvent hooks after Explorer restarts
/// (`TaskbarCreated`) and schedules a z-order re-anchor.
pub(crate) fn on_taskbar_created() {
    let old_shell_hooks = WATCH.with_borrow_mut(|state| std::mem::take(&mut state.shell_hooks));
    // SAFETY: every hook came from this thread and is released once.
    unsafe {
        for hook in old_shell_hooks {
            let _ = UnhookWinEvent(hook);
        }
    }
    let active = WATCH.with_borrow(|state| state.controller.is_some());
    if active {
        let shell_hooks = install_shell_hooks();
        WATCH.with_borrow_mut(|state| {
            if state.controller.is_some() {
                state.shell_hooks = shell_hooks;
            } else {
                // SAFETY: stopped meanwhile, clean up immediately.
                unsafe {
                    for hook in shell_hooks {
                        let _ = UnhookWinEvent(hook);
                    }
                }
            }
        });
    }
    schedule_reanchor();
}

/// Handles `WM_INPUT` on the controller window to pre-empt `Win+D` before
/// Explorer raises the desktop shell window over pinned spaces.
pub(crate) fn on_raw_input(lparam: LPARAM) {
    let active = WATCH.with_borrow(|state| state.controller.is_some());
    if !active {
        return;
    }
    let mut raw = RAWINPUT::default();
    let mut size = std::mem::size_of::<RAWINPUT>() as u32;
    let header_size = std::mem::size_of::<RAWINPUTHEADER>() as u32;
    // SAFETY: `lparam` is the `HRAWINPUT` from `WM_INPUT`; `raw` is sized to
    // hold any keyboard/mouse `RAWINPUT` on the stack with no heap allocation.
    let read = unsafe {
        GetRawInputData(
            HRAWINPUT(lparam.0 as *mut core::ffi::c_void),
            RID_INPUT,
            Some((&mut raw as *mut RAWINPUT).cast()),
            &mut size,
            header_size,
        )
    };
    if read == u32::MAX || raw.header.dwType != RIM_TYPEKEYBOARD.0 {
        return;
    }
    // SAFETY: `dwType == RIM_TYPEKEYBOARD` guarantees `raw.data.keyboard` is active.
    let kb = unsafe { raw.data.keyboard };
    let pressed =
        WATCH.with_borrow_mut(|state| classify_raw_key(kb.VKey, kb.Flags, &mut state.d_held));
    if !pressed {
        return;
    }
    let chord = is_plain_win_chord(
        key_down(VK_LWIN),
        key_down(VK_RWIN),
        key_down(VK_CONTROL),
        key_down(VK_MENU),
        key_down(VK_SHIFT),
    );
    if !chord || system::user_is_presenting() || is_remote_desktop_foreground() {
        return;
    }
    if restack_guard::react(space_window::shield_for_show_desktop) {
        arm_settle();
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
    restack_guard::react(space_window::reanchor_desktop_stack);
}

/// Re-anchors top-level spaces, shadows, and the takeover layer after the
/// system resumes from sleep, arming the short settle schedule for late shell
/// z-order changes.
pub(crate) fn on_power_resume() {
    tracing::debug!("power resume broadcast; re-anchoring desktop stack");
    schedule_reanchor();
}

fn install_shell_hooks() -> Vec<HWINEVENTHOOK> {
    let Some(desktop) = desktop_shell::icon_host() else {
        return Vec::new();
    };
    let mut pid = 0u32;
    // SAFETY: `desktop` is a window handle from `icon_host()`; reading its
    // owning thread/process id sends no messages.
    let thread_id = unsafe { GetWindowThreadProcessId(desktop, Some(&mut pid)) };
    if thread_id == 0 || pid == 0 {
        return Vec::new();
    }
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    let mut hooks = Vec::with_capacity(2);
    for event in [EVENT_OBJECT_REORDER, EVENT_OBJECT_SHOW] {
        // SAFETY: `win_event_proc` is a static extern function on this UI
        // thread, scoped strictly to Explorer's desktop thread `(pid, thread_id)`.
        let hook = unsafe {
            SetWinEventHook(
                event,
                event,
                None,
                Some(win_event_proc),
                pid,
                thread_id,
                flags,
            )
        };
        if hook.is_invalid() {
            tracing::warn!(event, "could not install desktop-thread WinEvent hook");
        } else {
            hooks.push(hook);
        }
    }
    hooks
}

fn register_raw_keyboard(controller: HWND) -> bool {
    let devices = [RAWINPUTDEVICE {
        usUsagePage: HID_USAGE_PAGE_GENERIC,
        usUsage: HID_USAGE_GENERIC_KEYBOARD,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: controller,
    }];
    // SAFETY: `controller` is our live window on this thread and `devices` is
    // initialized for the size of `RAWINPUTDEVICE`.
    let registered =
        unsafe { RegisterRawInputDevices(&devices, std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
    if let Err(error) = registered {
        tracing::warn!(%error, "could not register raw keyboard input for Win+D protection");
        false
    } else {
        true
    }
}

fn unregister_raw_keyboard() {
    let devices = [RAWINPUTDEVICE {
        usUsagePage: HID_USAGE_PAGE_GENERIC,
        usUsage: HID_USAGE_GENERIC_KEYBOARD,
        dwFlags: RIDEV_REMOVE,
        hwndTarget: HWND::default(),
    }];
    // SAFETY: removes the keyboard raw-input registration made in `start`.
    let _ =
        unsafe { RegisterRawInputDevices(&devices, std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
}

fn key_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: plain key-state query.
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}

fn is_remote_desktop_foreground() -> bool {
    // SAFETY: plain foreground and class-name queries on the active window.
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.is_invalid() {
            return false;
        }
        let mut class = [0u16; 32];
        let length = GetClassNameW(foreground, &mut class) as usize;
        String::from_utf16_lossy(&class[..length]) == "TscShellContainerClass"
    }
}

/// Tracks `D` key make/break state and returns `true` only on the initial
/// press of `VK_D` (ignoring repeats and other keys).
fn classify_raw_key(vkey: u16, flags: u16, d_held: &mut bool) -> bool {
    if vkey != VK_D.0 {
        return false;
    }
    if (flags & RI_KEY_BREAK as u16) != 0 {
        *d_held = false;
        return false;
    }
    if *d_held {
        return false;
    }
    *d_held = true;
    true
}

fn is_plain_win_chord(lwin: bool, rwin: bool, ctrl: bool, alt: bool, shift: bool) -> bool {
    (lwin || rwin) && !ctrl && !alt && !shift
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
    id_object: i32,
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
            restack_guard::react(space_window::reanchor_desktop_stack);
            if !hwnd.is_invalid() && desktop_shell::is_desktop_window(hwnd) {
                desktop_icons::rehide_if_active();
            }
            arm_settle();
        }
        EVENT_OBJECT_REORDER | EVENT_OBJECT_SHOW => {
            // SAFETY: `GetDesktopWindow` is a read-only handle lookup.
            let is_desktop_root = unsafe { hwnd == GetDesktopWindow() };
            if id_object == OBJID_WINDOW.0
                && (hwnd.is_invalid() || is_desktop_root || desktop_shell::is_desktop_window(hwnd))
            {
                restack_guard::react(space_window::reanchor_desktop_stack);
                arm_settle();
            }
        }
        EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND | EVENT_SYSTEM_DESKTOPSWITCH => {
            let pending = WATCH.with_borrow(|state| state.pending);
            if !pending {
                restack_guard::react(space_window::reanchor_desktop_stack);
            }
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
    restack_guard::react(space_window::reanchor_desktop_stack);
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
    fn settle_schedule_fires_three_times_then_disarms() {
        let mut schedule = SettleSchedule::default();
        assert_eq!(schedule.advance(), None);

        assert_eq!(schedule.arm(), SETTLE_DELAYS_MS[0]);
        assert_eq!(schedule.advance(), Some(SETTLE_DELAYS_MS[1]));
        assert_eq!(schedule.advance(), Some(SETTLE_DELAYS_MS[2]));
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

    #[test]
    fn repeated_reanchor_requests_coalesce_and_rearm_settle_schedule() {
        let mut schedule = SettleSchedule::default();
        assert_eq!(schedule.arm(), SETTLE_DELAYS_MS[0]);
        assert_eq!(schedule.advance(), Some(SETTLE_DELAYS_MS[1]));
        // A second wake broadcast mid-settle restarts from step 0 cleanly.
        assert_eq!(schedule.arm(), SETTLE_DELAYS_MS[0]);
        assert_eq!(schedule.advance(), Some(SETTLE_DELAYS_MS[1]));
        assert_eq!(schedule.advance(), Some(SETTLE_DELAYS_MS[2]));
        assert_eq!(schedule.advance(), None);
    }

    #[test]
    fn classify_raw_key_triggers_once_per_d_press() {
        let mut d_held = false;
        // Other keys are ignored.
        assert!(!classify_raw_key(0x41, 0, &mut d_held));
        assert!(!d_held);

        // Initial D make triggers once; repeats while held do not.
        assert!(classify_raw_key(VK_D.0, 0, &mut d_held));
        assert!(d_held);
        assert!(!classify_raw_key(VK_D.0, 0, &mut d_held));
        assert!(d_held);

        // Break clears `d_held` so the next press triggers again.
        assert!(!classify_raw_key(VK_D.0, RI_KEY_BREAK as u16, &mut d_held));
        assert!(!d_held);
        assert!(classify_raw_key(VK_D.0, 0, &mut d_held));
    }

    #[test]
    fn plain_win_chord_rejects_extra_modifiers() {
        assert!(is_plain_win_chord(true, false, false, false, false));
        assert!(is_plain_win_chord(false, true, false, false, false));
        assert!(!is_plain_win_chord(false, false, false, false, false));
        assert!(!is_plain_win_chord(true, false, true, false, false));
        assert!(!is_plain_win_chord(true, false, false, true, false));
        assert!(!is_plain_win_chord(true, false, false, false, true));
    }
}
