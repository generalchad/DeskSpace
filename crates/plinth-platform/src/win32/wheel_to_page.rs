//! Wheel routing on scrollable pages.
//!
//! Sliders pass the wheel to the page to avoid moving the thumb. Combo
//! boxes keep native wheel handling so each notch steps one choice.
//! https://learn.microsoft.com/en-us/windows/win32/controls/subclassing-overview

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CB_GETDROPPEDSTATE, GetParent, SendMessageW, WM_MOUSEWHEEL, WM_NCDESTROY,
};

/// The subclass's id on a control (`SetWindowSubclass`).
const SUBCLASS_ID: usize = 1;

/// Makes the live `control` pass the wheel to its parent.
pub(crate) fn pass_wheel_to_page(control: HWND) {
    // SAFETY: `control` is a live control of ours; the subclass removes
    // itself in WM_NCDESTROY.
    unsafe {
        let _ = SetWindowSubclass(control, Some(subclass), SUBCLASS_ID, 0);
    }
}

/// Whether `combo` currently has its drop-down list open.
///
/// # Safety
/// `combo` must be a live combo-box control on this thread.
pub(crate) unsafe fn is_dropdown_open(combo: HWND) -> bool {
    // SAFETY: CB_GETDROPPEDSTATE goes only to a live combo box.
    unsafe { SendMessageW(combo, CB_GETDROPPEDSTATE, None, None) }.0 != 0
}

unsafe extern "system" fn subclass(
    control: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: comctl32 calls this for our live control with the message's own
    // arguments, which go on unchanged to the parent or the next procedure.
    unsafe {
        match message {
            WM_MOUSEWHEEL => {
                if let Ok(page) = GetParent(control) {
                    SendMessageW(page, message, Some(wparam), Some(lparam));
                }
                LRESULT(0)
            }
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(control, Some(subclass), id);
                DefSubclassProc(control, message, wparam, lparam)
            }
            _ => DefSubclassProc(control, message, wparam, lparam),
        }
    }
}
