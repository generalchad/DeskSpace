//! Notification-area (tray) icon owned by the controller window.
//! https://learn.microsoft.com/en-us/windows/win32/shell/notification-area

use std::sync::atomic::{AtomicIsize, Ordering};

use deskspace_core::geometry::Rect;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect,
    Shell_NotifyIconW,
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
// no context. `tray_icon` sets it; `remove` clears and destroys it.
static OWNED_ICON: AtomicIsize = AtomicIsize::new(0);

fn tray_icon() -> HICON {
    let existing = OWNED_ICON.load(Ordering::SeqCst);
    if existing != 0 {
        return HICON(existing as *mut core::ffi::c_void);
    }
    // SAFETY: a plain metric query.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
    match app_icon::load(size) {
        Ok(handle) => {
            OWNED_ICON.store(handle.0 as isize, Ordering::SeqCst);
            handle
        }
        Err(error) => {
            tracing::debug!(%error, "falling back to the stock application icon");
            // SAFETY: loading a shared stock icon.
            unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default()
        }
    }
}

fn data(window: HWND, tooltip: &str) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: TRAY_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: messages::TRAY_CALLBACK,
        hIcon: tray_icon(),
        ..Default::default()
    };
    for (slot, unit) in data.szTip.iter_mut().zip(tooltip.encode_utf16().take(127)) {
        *slot = unit;
    }
    data
}

/// Adds the icon. Also called when Explorer restarts (`TaskbarCreated`),
/// because the new taskbar starts with no icons.
pub(crate) fn add(window: HWND, tooltip: &str) {
    let mut data = data(window, tooltip);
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

pub(crate) fn set_tooltip(window: HWND, tooltip: &str) {
    let data = data(window, tooltip);
    // SAFETY: `data` is fully initialised.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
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

/// Screen rectangle of DeskSpace's notification-area icon, when visible.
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
