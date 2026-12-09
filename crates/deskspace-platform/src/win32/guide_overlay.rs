//! Click-through layered overlay displaying live alignment lines and spacing
//! badges while dragging or resizing spaces.
//!
//! Uses `UpdateLayeredWindow` with `WS_EX_TRANSPARENT | WS_EX_NOACTIVATE` so
//! it never steals pointer capture or focus from the space being moved.

use deskspace_core::geometry::Point;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
    ReleaseDC, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use crate::error::PlatformError;
use crate::render::Icon;
use crate::win32::drag_image;
use crate::win32::dwm;
use crate::win32::window_class::{self, WindowClass};

const CLASS_NAME: PCWSTR = w!("DeskSpaceGuideOverlay");

/// Creates the click-through guide overlay window, hidden.
pub(crate) fn create() -> Result<HWND, PlatformError> {
    window_class::register(WindowClass::new(CLASS_NAME, Some(wndproc)))?;
    // SAFETY: plain layered popup window using `DefWindowProcW` with no per-window state.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            CLASS_NAME,
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(window_class::instance()?),
            None,
        )?
    };
    dwm::exclude_from_peek(hwnd);
    dwm::disable_transitions(hwnd);
    Ok(hwnd)
}

/// Uploads `icon` at screen coordinates `at` and shows the overlay topmost
/// without activating it.
pub(crate) fn show(hwnd: HWND, at: Point, icon: &Icon) {
    let Some(bitmap) = drag_image::dib(icon, true) else {
        return;
    };
    let origin = POINT { x: at.x, y: at.y };
    let size = SIZE {
        cx: icon.width() as i32,
        cy: icon.height() as i32,
    };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    // SAFETY: `hwnd` is a live overlay window of this runtime; the memory DC
    // and DIB are created, uploaded by UpdateLayeredWindow, and freed before return.
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let previous = SelectObject(memory, bitmap.into());
        let updated = UpdateLayeredWindow(
            hwnd,
            Some(screen),
            Some(&origin),
            Some(&size),
            Some(memory),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        SelectObject(memory, previous);
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        let _ = DeleteObject(bitmap.into());
        if let Err(error) = updated {
            tracing::debug!(%error, "guide overlay could not be drawn");
            return;
        }
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            origin.x,
            origin.y,
            size.cx,
            size.cy,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

pub(crate) fn hide(hwnd: HWND) {
    // SAFETY: hiding our own live overlay window.
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

unsafe extern "system" fn wndproc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: forwarding Windows' own arguments unchanged.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
