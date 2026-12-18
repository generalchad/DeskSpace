//! Notification-area (tray) icon owned by the controller window.
//! https://learn.microsoft.com/en-us/windows/win32/shell/notification-area

use std::sync::atomic::{AtomicIsize, Ordering};

use plinth_core::AppIcon;
use plinth_core::geometry::Rect;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIIF_RESPECT_QUIET_TIME,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
    NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, FindWindowExW, FindWindowW, GetSystemMetrics, GetWindowRect, HICON,
    IDI_APPLICATION, LoadIconW, SM_CXSMICON,
};
use windows::core::w;

use crate::win32::{app_icon, messages};

const TRAY_ID: u32 = 1;

// Process state: the tray icon loaded from our resource (zero: none yet, or
// the shared stock icon, which must not be destroyed), because the tray carries
// no context. `add` and `set_icon` update it; `remove` clears and destroys it.
static OWNED_ICON: AtomicIsize = AtomicIsize::new(0);

fn load_tray_icon(icon: AppIcon) -> Option<HICON> {
    // SAFETY: a plain metric query.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
    match app_icon::load(icon, size) {
        Ok(handle) => Some(handle),
        Err(error) => {
            tracing::debug!(?icon, %error, "falling back to the stock application icon");
            None
        }
    }
}

fn current_icon() -> HICON {
    let existing = OWNED_ICON.load(Ordering::SeqCst);
    if existing != 0 {
        return HICON(existing as *mut core::ffi::c_void);
    }
    // SAFETY: loading a shared stock icon.
    unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default()
}

fn replace_owned_icon(next: Option<HICON>) {
    let next_raw = next.map_or(0, |handle| handle.0 as isize);
    let previous = OWNED_ICON.swap(next_raw, Ordering::SeqCst);
    if previous != 0 {
        // SAFETY: `previous` was an unshared icon loaded by `load_tray_icon`
        // and has just been replaced in `OWNED_ICON` and the tray.
        unsafe {
            let _ = DestroyIcon(HICON(previous as *mut core::ffi::c_void));
        }
    }
}

/// Copies as much of `text` as fits before the terminating zero of a fixed
/// UTF-16 field.
fn copy_wide<const N: usize>(target: &mut [u16; N], text: &str) {
    for (slot, unit) in target.iter_mut().take(N - 1).zip(text.encode_utf16()) {
        *slot = unit;
    }
}

fn data(window: HWND, tooltip: &str, icon: HICON) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: TRAY_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: messages::TRAY_CALLBACK,
        hIcon: icon,
        ..Default::default()
    };
    copy_wide(&mut data.szTip, tooltip);
    data
}

/// Adds the icon. Also called when Explorer restarts (`TaskbarCreated`),
/// because the new taskbar starts with no icons.
pub(crate) fn add(window: HWND, tooltip: &str, icon: AppIcon) {
    replace_owned_icon(load_tray_icon(icon));
    let mut data = data(window, tooltip, current_icon());
    // SAFETY: `data` is a fully initialised NOTIFYICONDATAW for our window.
    unsafe {
        if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
            tracing::warn!("could not add the tray icon");
            return;
        }
        // Version 4 reports the click position in wParam and sends
        // NIN_SELECT / WM_CONTEXTMENU instead of raw mouse messages.
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
    }
}

/// Replaces the tray icon while Plinth runs.
pub(crate) fn set_icon(window: HWND, tooltip: &str, icon: AppIcon) {
    let next = load_tray_icon(icon);
    let handle = next.unwrap_or_else(current_icon);
    let data = data(window, tooltip, handle);
    // SAFETY: `data` is fully initialised.
    let updated = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool();
    if updated {
        replace_owned_icon(next);
    } else if let Some(handle) = next {
        tracing::warn!(?icon, "could not update the tray icon");
        // SAFETY: `handle` was just loaded by `load_tray_icon` and never stored.
        unsafe {
            let _ = DestroyIcon(handle);
        }
    }
}

pub(crate) fn set_tooltip(window: HWND, tooltip: &str) {
    let data = data(window, tooltip, current_icon());
    // SAFETY: `data` is fully initialised.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

/// Shows a notification from the tray icon. It never takes focus, and
/// `NIIF_RESPECT_QUIET_TIME` lets Windows hold it quietly during Do Not
/// Disturb or while a fullscreen app is on.
/// https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ns-shellapi-notifyicondataw
pub(crate) fn notify(window: HWND, title: &str, body: &str) {
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: TRAY_ID,
        uFlags: NIF_INFO,
        dwInfoFlags: NIIF_INFO | NIIF_RESPECT_QUIET_TIME,
        ..Default::default()
    };
    copy_wide(&mut data.szInfoTitle, title);
    copy_wide(&mut data.szInfo, body);
    // SAFETY: `data` is a fully initialised NOTIFYICONDATAW for our window.
    let shown = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool();
    if !shown {
        tracing::debug!("could not show the tray notification");
    }
}

pub(crate) fn remove(window: HWND) {
    let data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: TRAY_ID,
        ..Default::default()
    };
    // SAFETY: identifies the icon added by `add`.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    }
    let handle = OWNED_ICON.swap(0, Ordering::SeqCst);
    if handle != 0 {
        // SAFETY: the icon was loaded from our executable's resource for the
        // tray alone, and the tray no longer shows it.
        unsafe {
            let _ = DestroyIcon(HICON(handle as *mut core::ffi::c_void));
        }
    }
}

/// Screen rectangle of Plinth's notification-area icon, when visible.
pub(crate) fn icon_rect(window: HWND) -> Option<Rect> {
    if window.is_invalid() {
        return None;
    }
    let id = NOTIFYICONIDENTIFIER {
        cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: window,
        uID: TRAY_ID,
        ..Default::default()
    };
    // SAFETY: `id` identifies our controller's tray icon with `cbSize` set.
    let rect = unsafe { Shell_NotifyIconGetRect(&id) }.ok()?;
    non_empty_rect(rect)
}

/// Screen rectangle of the primary taskbar's notification area (`TrayNotifyWnd`).
pub(crate) fn primary_notification_rect() -> Option<Rect> {
    // SAFETY: `FindWindowW`/`FindWindowExW`/`GetWindowRect` only read shell
    // taskbar window geometry into a local `RECT`.
    unsafe {
        let tray = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
        let notify = FindWindowExW(Some(tray), None, w!("TrayNotifyWnd"), None).ok()?;
        let mut rect = RECT::default();
        GetWindowRect(notify, &mut rect).ok()?;
        non_empty_rect(rect)
    }
}

fn non_empty_rect(rect: RECT) -> Option<Rect> {
    let r = Rect::new(
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
    );
    (!r.is_empty()).then_some(r)
}
