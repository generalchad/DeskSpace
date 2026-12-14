//! Shared Win32 control builders and custom-paint helpers for modal dialogs:
//! bottom command bar, subtle Fluent Edit frames, ListView frames, themed
//! checkboxes, and dark-mode disabled push buttons.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreatePen, CreateSolidBrush, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    DeleteObject, EndPaint, FillRect, FrameRect, GetDC, GetTextMetricsW, HBRUSH, HDC, HFONT,
    HGDIOBJ, PAINTSTRUCT, PS_SOLID, ReleaseDC, RoundRect, SelectObject, SetBkMode, SetTextColor,
    TEXTMETRICW, TRANSPARENT,
};
use windows::Win32::UI::Controls::{
    BP_PUSHBUTTON, CDDS_PREPAINT, CDIS_DISABLED, CDRF_SKIPDEFAULT, CloseThemeData,
    DrawThemeBackground, HIMAGELIST, ILC_COLOR32, ImageList_Add, ImageList_Create, LVM_SETBKCOLOR,
    LVM_SETTEXTBKCOLOR, LVM_SETTEXTCOLOR, NM_CUSTOMDRAW, NMCUSTOMDRAW, NMHDR, OpenThemeData,
    PBS_DISABLED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    ES_AUTOHSCROLL, GWL_STYLE, GetClassNameW, GetClientRect, GetWindowLongPtrW, SendMessageW,
    WINDOW_EX_STYLE, WS_TABSTOP,
};

use crate::render::d2d;
use crate::win32::dark_mode::UiColors;
use crate::win32::dialog::{self, ChromePaint, ControlSpec, DialogChrome, window_text};
use crate::win32::drag_image::dib;
use crate::win32::settings_window::colorref;
use crate::win32::system::draw_text;

pub(crate) const DIALOG_MARGIN: i32 = 16;
pub(crate) const BUTTON_WIDTH: i32 = 96;
pub(crate) const BUTTON_HEIGHT: i32 = 30;
pub(crate) const BUTTON_GAP: i32 = 8;
pub(crate) const COMMAND_BAR_PAD_Y: i32 = 14;
pub(crate) const COMMAND_BAR_HEIGHT: i32 = BUTTON_HEIGHT + 2 * COMMAND_BAR_PAD_Y;
pub(crate) const EDIT_FRAME_HEIGHT: i32 = 28;
pub(crate) const EDIT_PAD_X: i32 = 8;

/// Button style mask bits in `GWL_STYLE` (`BS_TYPEMASK`, WinUser.h).
const BS_TYPEMASK: u32 = 0x0F;
const BS_PUSHBUTTON_MAX: u32 = 0x01;

/// Y coordinate where the bottom command bar begins.
pub(crate) fn command_bar_top(client_height: i32, chrome: &DialogChrome) -> i32 {
    (client_height - chrome.s(COMMAND_BAR_HEIGHT)).max(0)
}

/// Paints the darker bottom command bar and its top hairline divider.
pub(crate) unsafe fn paint_command_bar(dc: HDC, client: RECT, top: i32, chrome: ChromePaint) {
    // SAFETY: `dc` is a live paint DC; created GDI brush is deleted before
    // returning.
    unsafe {
        let bar = RECT { top, ..client };
        FillRect(dc, &bar, chrome.command_bar_brush);
        let divider = CreateSolidBrush(colorref(chrome.colors.divider));
        let line = RECT {
            left: client.left,
            top,
            right: client.right,
            bottom: top + 1,
        };
        FillRect(dc, &line, divider);
        let _ = DeleteObject(HGDIOBJ(divider.0));
    }
}

/// Creates a borderless single-line `Edit` vertically centered inside a
/// `EDIT_FRAME_HEIGHT` painted frame at `(x, y, width)`, returning `(hwnd, frame)`.
pub(crate) unsafe fn create_framed_edit(
    window: HWND,
    chrome: &DialogChrome,
    (x, y, width): (i32, i32, i32),
    id: usize,
) -> Option<(HWND, RECT)> {
    let frame_h = chrome.s(EDIT_FRAME_HEIGHT);
    let pad_x = chrome.s(EDIT_PAD_X);
    // SAFETY: `window` and `chrome.font` are live handles on the UI thread.
    let line_h = unsafe { font_line_height(window, chrome.font) }.clamp(12, frame_h - 4);
    let edit_y = y + (frame_h - line_h) / 2;
    let edit_w = (width - 2 * pad_x).max(1);
    // SAFETY: creates a child `Edit` inside our live dialog window.
    let hwnd = unsafe {
        dialog::control(
            chrome.font,
            window,
            ControlSpec {
                class: windows::core::w!("Edit"),
                text: "",
                style: ES_AUTOHSCROLL as u32 | WS_TABSTOP.0,
                ex_style: WINDOW_EX_STYLE(0),
                bounds: (x + pad_x, edit_y, edit_w, line_h),
                id,
            },
        )
    }?;
    let frame = RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y + frame_h,
    };
    Some((hwnd, frame))
}

unsafe fn font_line_height(window: HWND, font: HFONT) -> i32 {
    let mut metrics = TEXTMETRICW::default();
    // SAFETY: `window` and `font` are live; the DC is released before return.
    unsafe {
        let dc = GetDC(Some(window));
        let previous = SelectObject(dc, HGDIOBJ(font.0));
        let _ = GetTextMetricsW(dc, &mut metrics);
        SelectObject(dc, previous);
        ReleaseDC(Some(window), dc);
    }
    metrics.tmHeight.max(12)
}

/// Paints a Fluent rounded frame around an `Edit` control, with an accent
/// bottom focus indicator when focused and enabled.
pub(crate) unsafe fn paint_edit_frame(dc: HDC, edit: HWND, frame: RECT, chrome: ChromePaint) {
    // SAFETY: `edit` and `dc` are live; all created GDI objects are selected
    // out and deleted before returning.
    unsafe {
        let enabled = IsWindowEnabled(edit).as_bool();
        let focused = GetFocus() == edit;
        let colors = chrome.colors;
        let fill_color = if !enabled {
            colors.card
        } else if colors.dark {
            colors.command_bar
        } else {
            colors.body
        };
        let fill = CreateSolidBrush(colorref(fill_color));
        let pen = CreatePen(PS_SOLID, 1, colorref(colors.card_stroke));
        let old_brush = SelectObject(dc, HGDIOBJ(fill.0));
        let old_pen = SelectObject(dc, HGDIOBJ(pen.0));
        let radius = chrome.s(4) * 2;
        let _ = RoundRect(
            dc,
            frame.left,
            frame.top,
            frame.right,
            frame.bottom,
            radius,
            radius,
        );
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
        let _ = DeleteObject(HGDIOBJ(pen.0));
        let _ = DeleteObject(HGDIOBJ(fill.0));

        if focused && enabled {
            let accent_h = chrome.s(2).max(2);
            let inset_x = chrome.s(2).max(1);
            let accent = CreateSolidBrush(colorref(colors.accent));
            let line = RECT {
                left: frame.left + inset_x,
                top: frame.bottom - accent_h,
                right: frame.right - inset_x,
                bottom: frame.bottom,
            };
            FillRect(dc, &line, accent);
            let _ = DeleteObject(HGDIOBJ(accent.0));
        }
    }
}

/// Paints a subtle 1 px border immediately outside `list_rect`.
pub(crate) unsafe fn paint_list_frame(dc: HDC, list_rect: RECT, chrome: ChromePaint) {
    // SAFETY: `dc` is live; the brush is deleted before returning.
    unsafe {
        let outer = RECT {
            left: list_rect.left - 1,
            top: list_rect.top - 1,
            right: list_rect.right + 1,
            bottom: list_rect.bottom + 1,
        };
        let stroke = CreateSolidBrush(colorref(chrome.colors.card_stroke));
        FrameRect(dc, &outer, stroke);
        let _ = DeleteObject(HGDIOBJ(stroke.0));
    }
}

/// Fills `window`'s client area with `brush` in `WM_ERASEBKGND`.
pub(crate) unsafe fn erase_dialog_body(window: HWND, wparam: WPARAM, brush: HBRUSH) -> LRESULT {
    let mut client = RECT::default();
    // SAFETY: `window` and `wparam`'s HDC are live for `WM_ERASEBKGND`.
    unsafe {
        let _ = GetClientRect(window, &mut client);
        FillRect(HDC(wparam.0 as *mut core::ffi::c_void), &client, brush);
    }
    LRESULT(1)
}

/// Paints a modal dialog's bottom command bar, edit frames, and list frames.
pub(crate) unsafe fn paint_dialog_chrome(
    window: HWND,
    command_bar_top: i32,
    chrome: ChromePaint,
    edits: &[(Option<HWND>, RECT)],
    lists: &[RECT],
) {
    let mut ps = PAINTSTRUCT::default();
    let mut client = RECT::default();
    // SAFETY: standard BeginPaint/EndPaint on our live `window`.
    unsafe {
        let dc = BeginPaint(window, &mut ps);
        let _ = GetClientRect(window, &mut client);
        paint_command_bar(dc, client, command_bar_top, chrome);
        for &(edit, frame) in edits {
            if let Some(edit) = edit {
                paint_edit_frame(dc, edit, frame, chrome);
            }
        }
        for &list_rect in lists {
            paint_list_frame(dc, list_rect, chrome);
        }
        let _ = EndPaint(window, &ps);
    }
}

/// Focuses the enabled `Edit` whose painted `frame` contains `point`.
pub(crate) unsafe fn focus_edit_at(point: POINT, frames: &[(Option<HWND>, RECT)]) -> bool {
    for &(edit, frame) in frames {
        if let Some(edit) = edit
            && point.x >= frame.left
            && point.x < frame.right
            && point.y >= frame.top
            && point.y < frame.bottom
        {
            // SAFETY: `edit` is a live child control.
            unsafe {
                if IsWindowEnabled(edit).as_bool() {
                    let _ = SetFocus(Some(edit));
                }
            }
            return true;
        }
    }
    false
}

/// Applies dark/light background and text colors to a `SysListView32`.
pub(crate) unsafe fn color_list(list: HWND, colors: UiColors) {
    let background = if colors.dark {
        colors.command_bar
    } else {
        colors.body
    };
    // SAFETY: `list` is a live list view of ours.
    unsafe {
        for message in [LVM_SETBKCOLOR, LVM_SETTEXTBKCOLOR] {
            SendMessageW(
                list,
                message,
                None,
                Some(LPARAM(colorref(background).0 as isize)),
            );
        }
        SendMessageW(
            list,
            LVM_SETTEXTCOLOR,
            None,
            Some(LPARAM(colorref(colors.text).0 as isize)),
        );
    }
}

/// Builds a 3-entry `LVSIL_STATE` image list (0: unused, 1: unchecked,
/// 2: checked) matching the Settings window's rounded Fluent checkboxes.
pub(crate) unsafe fn checkbox_state_images(dpi: u32, colors: UiColors) -> Option<HIMAGELIST> {
    let side = ((16 * dpi) / 96).max(16);
    // SAFETY: image list creation and addition of 32-bit DIBs; temporary
    // HBITMAPs are deleted immediately after `ImageList_Add`.
    unsafe {
        let list = ImageList_Create(side as i32, side as i32, ILC_COLOR32, 3, 0);
        if list.is_invalid() {
            return None;
        }
        for checked in [false, false, true] {
            let Some(icon) = d2d::render_checkbox(side, checked, colors.dark, colors.accent) else {
                return Some(list);
            };
            if let Some(bitmap) = dib(&icon, false) {
                ImageList_Add(list, bitmap, None);
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
            }
        }
        Some(list)
    }
}

/// Draws a disabled push button in dark mode with `colors.disabled_text` so
/// disabled buttons match Settings instead of showing bright `#CCCCCC` text.
pub(crate) unsafe fn draw_disabled_push_button(
    lparam: LPARAM,
    colors: UiColors,
    background: HBRUSH,
    font: HFONT,
) -> Option<LRESULT> {
    if !colors.dark {
        return None;
    }
    let header = lparam.0 as *const NMHDR;
    if header.is_null() {
        return None;
    }
    // SAFETY: Windows passes a live NMHDR/NMCUSTOMDRAW during WM_NOTIFY.
    unsafe {
        if (*header).code != NM_CUSTOMDRAW {
            return None;
        }
        let draw = &*(lparam.0 as *const NMCUSTOMDRAW);
        if draw.dwDrawStage != CDDS_PREPAINT || draw.uItemState.0 & CDIS_DISABLED.0 == 0 {
            return None;
        }
        let control = draw.hdr.hwndFrom;
        let mut class = [0u16; 16];
        let len = GetClassNameW(control, &mut class) as usize;
        if String::from_utf16_lossy(&class[..len]) != "Button" {
            return None;
        }
        let style = GetWindowLongPtrW(control, GWL_STYLE) as u32;
        if (style & BS_TYPEMASK) > BS_PUSHBUTTON_MAX {
            return None;
        }
        let theme = OpenThemeData(Some(control), windows::core::w!("Button"));
        if theme.is_invalid() {
            return None;
        }
        let dc = draw.hdc;
        FillRect(dc, &draw.rc, background);
        let _ = DrawThemeBackground(theme, dc, BP_PUSHBUTTON.0, PBS_DISABLED.0, &draw.rc, None);
        let _ = CloseThemeData(theme);
        let previous = SelectObject(dc, HGDIOBJ(font.0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, colorref(colors.disabled_text));
        let mut text_rect = draw.rc;
        draw_text(
            dc,
            &window_text(control),
            &mut text_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(dc, previous);
        Some(LRESULT(CDRF_SKIPDEFAULT as isize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_bar_top_reserves_command_bar_height_scaled() {
        let chrome_100 = DialogChrome::new(96, true);
        assert_eq!(command_bar_top(400, &chrome_100), 400 - COMMAND_BAR_HEIGHT);

        let chrome_150 = DialogChrome::new(144, false);
        assert_eq!(
            command_bar_top(600, &chrome_150),
            600 - (COMMAND_BAR_HEIGHT * 144 / 96)
        );
    }
}
