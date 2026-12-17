//! Plinth-themed modal message box and choice dialog, replacing stock
//! Windows `MessageBoxW` and `TaskDialogIndirect` so prompts, warnings, and
//! consent dialogs share the app's Mica caption, dark/light palette, Fluent
//! command bar, and typography.

use plinth_core::geometry::Rect;
use plinth_core::typography::Role;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, DT_CALCRECT, DT_EDITCONTROL, DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK,
    DeleteObject, DrawTextW, EndPaint, GetDC, HFONT, HGDIOBJ, PAINTSTRUCT, ReleaseDC, SelectObject,
    SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::UI::Controls::{NM_CUSTOMDRAW, NMHDR};
use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, DefWindowProcW,
    GetClientRect, GetDlgCtrlID, GetWindowRect, IDCANCEL, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    SendMessageW, SetWindowPos, WINDOW_EX_STYLE, WM_CLOSE, WM_COMMAND, WM_CTLCOLORBTN,
    WM_CTLCOLORSTATIC, WM_ERASEBKGND, WM_NCCREATE, WM_NCDESTROY, WM_NOTIFY, WM_PAINT, WS_CAPTION,
    WS_CLIPCHILDREN, WS_EX_CONTROLPARENT, WS_EX_DLGMODALFRAME, WS_POPUP, WS_SYSMENU, WS_TABSTOP,
};
use windows::core::{PCWSTR, w};

use crate::win32::dialog::{self, ChromePaint, ControlSpec, DialogChrome};
use crate::win32::dialog_controls::{
    self, BUTTON_GAP, BUTTON_HEIGHT, BUTTON_WIDTH, COMMAND_BAR_HEIGHT, COMMAND_BAR_PAD_Y,
    DIALOG_MARGIN,
};
use crate::win32::dpi::monitor_dpi_at;
use crate::win32::runtime::centered_in_bounds;
use crate::win32::settings_window::colorref;
use crate::win32::system::{
    cursor_pos, font_for, hiword, loword, system_uses_dark_mode, wide, work_area_at,
};
use crate::win32::window_class::{self, WindowClass};
use crate::win32::window_state;

const CLASS_NAME: PCWSTR = w!("PlinthMessageDialog");
/// First control id assigned to action buttons (`100 + index`), staying well
/// above `IDOK` (1) and `IDCANCEL` (2) so Esc can never collide with a button.
const ID_BUTTON_BASE: usize = 100;
const ID_OPTION_BASE: usize = 1000;
const OPTION_HEIGHT: i32 = 28;
const MIN_CLIENT_WIDTH: i32 = 360;
const MAX_CLIENT_WIDTH: i32 = 480;
const HEADING_BODY_GAP: i32 = 10;
const BUTTON_PAD_X: i32 = 24;
const WORK_AREA_MARGIN: i32 = 32;
/// `DM_GETDEFID` (`WM_USER + 0`, WinUser.h) and its return tag `DC_HASDEFID`.
const DM_GETDEFID: u32 = 0x0400;
const DC_HASDEFID: isize = 0x534B;

/// Inputs describing a themed modal message or choice dialog.
pub(crate) struct MessageDialogRequest<'a> {
    pub title: &'a str,
    pub heading: &'a str,
    pub text: &'a str,
    pub buttons: &'a [&'a str],
    pub default_button: usize,
    pub cancel_button: Option<usize>,
    pub dark: bool,
    pub owner: Option<HWND>,
    pub center_over: Option<Rect>,
}

#[derive(Debug, Clone, PartialEq)]
struct DialogLayout {
    client: (i32, i32),
    heading_rect: RECT,
    body_rect: RECT,
    options: Vec<(i32, i32, i32, i32)>,
    command_bar_top: i32,
    buttons: Vec<(i32, i32, i32, i32)>,
}

struct MessageDialogState {
    owner: HWND,
    chrome: DialogChrome,
    heading_font: HFONT,
    heading: Vec<u16>,
    text: Vec<u16>,
    heading_rect: RECT,
    body_rect: RECT,
    command_bar_top: i32,
    default_button: usize,
    cancel_button: Option<usize>,
    button_count: usize,
    checked: Vec<bool>,
    result: Option<usize>,
}

impl Drop for MessageDialogState {
    fn drop(&mut self) {
        if !self.heading_font.0.is_null() {
            // SAFETY: `heading_font` was created with `font_for` for this dialog.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(self.heading_font.0));
            }
        }
    }
}

#[derive(Clone, Copy)]
struct PaintSnapshot {
    chrome: ChromePaint,
    body_font: HFONT,
    heading_font: HFONT,
    heading_rect: RECT,
    body_rect: RECT,
    command_bar_top: i32,
}

/// Shows a modal Plinth message dialog and returns the clicked button's index,
/// `cancel_button` on Escape / close, or `Err(())` if creating the window failed.
pub(crate) fn show(request: MessageDialogRequest<'_>) -> Result<Option<usize>, ()> {
    show_dialog(request, &[]).map(|(button, _)| button)
}

/// A standalone choice before the event loop starts. Options start unchecked.
/// Escape, close and failure discard the entire answer.
pub fn choose_with_options<const N: usize>(
    title: &str,
    heading: &str,
    text: &str,
    buttons: &[&str],
    options: [&str; N],
) -> Option<(usize, [bool; N])> {
    let request = MessageDialogRequest {
        title,
        heading,
        text,
        buttons,
        default_button: 0,
        cancel_button: None,
        dark: system_uses_dark_mode(),
        owner: None,
        center_over: None,
    };
    let (button, checked) = show_dialog(request, &options).ok()?;
    Some((button?, checked.try_into().ok()?))
}

fn show_dialog(
    request: MessageDialogRequest<'_>,
    options: &[&str],
) -> Result<(Option<usize>, Vec<bool>), ()> {
    if request.buttons.is_empty() {
        return Ok((None, Vec::new()));
    }
    ensure_class()?;
    let owner = request.owner.unwrap_or_default();
    let reference_point = request
        .center_over
        .map(Rect::center)
        .unwrap_or_else(cursor_pos);
    let dpi = if request.center_over.is_some() && !owner.is_invalid() {
        dialog::dpi_of(owner)
    } else {
        monitor_dpi_at(reference_point)
    };
    let target = request
        .center_over
        .unwrap_or_else(|| work_area_at(reference_point));
    let work = work_area_at(target.center());
    let chrome = DialogChrome::new(dpi, request.dark);
    let heading_font = font_for(Role::Heading3, dpi);
    let default_button = request.default_button.min(request.buttons.len() - 1);

    // SAFETY: Win32 GDI text measurement and modal window lifecycle on UI thread.
    unsafe {
        let nonclient = nonclient_overhead(dpi);
        let max_client_w = (work.width - nonclient.0 - chrome.s(WORK_AREA_MARGIN))
            .max(chrome.s(MIN_CLIENT_WIDTH))
            .min((work.width - nonclient.0).max(1));
        let button_widths = measure_buttons(chrome.font, request.buttons, &chrome);
        let mut heading_wide = wide(request.heading);
        let mut text_wide = wide(request.text);
        let margin = chrome.s(DIALOG_MARGIN);
        let single_line_w = measure_single_line(heading_font, &mut heading_wide)
            .max(measure_single_line(chrome.font, &mut text_wide));
        let client_width = compute_width(&button_widths, single_line_w, dpi, max_client_w);
        let content_width = (client_width - 2 * margin).max(1);
        let heading_h = measure_wrapped_height(heading_font, &mut heading_wide, content_width);
        let raw_body_h = measure_wrapped_height(chrome.font, &mut text_wide, content_width);
        let base_layout = place_layout(
            client_width,
            heading_h,
            0,
            &button_widths,
            options.len(),
            dpi,
        );
        let extra_body_gap = if heading_h > 0 && raw_body_h > 0 {
            chrome.s(HEADING_BODY_GAP)
        } else {
            0
        };
        let max_body_h =
            (work.height - nonclient.1 - base_layout.client.1 - extra_body_gap).max(chrome.s(40));
        let body_h = raw_body_h.min(max_body_h);
        let layout = place_layout(
            client_width,
            heading_h,
            body_h,
            &button_widths,
            options.len(),
            dpi,
        );

        let mut state = Box::new(MessageDialogState {
            owner,
            chrome,
            heading_font,
            heading: heading_wide,
            text: text_wide,
            heading_rect: layout.heading_rect,
            body_rect: layout.body_rect,
            command_bar_top: layout.command_bar_top,
            default_button,
            cancel_button: request.cancel_button,
            button_count: request.buttons.len(),
            checked: vec![false; options.len()],
            result: request.cancel_button,
        });
        let Some(window) = dialog::create_frame(
            CLASS_NAME,
            request.title,
            owner,
            layout.client,
            dpi,
            (&mut *state) as *mut MessageDialogState as *const core::ffi::c_void,
        ) else {
            return Err(());
        };
        let mut button_hwnds = Vec::with_capacity(request.buttons.len());
        let tab = WS_TABSTOP.0;
        for (index, (&label, &bounds)) in options.iter().zip(&layout.options).enumerate() {
            let _ = dialog::control(
                state.chrome.font,
                window,
                ControlSpec {
                    class: w!("Button"),
                    text: label,
                    style: BS_AUTOCHECKBOX as u32 | tab,
                    ex_style: WINDOW_EX_STYLE(0),
                    bounds,
                    id: ID_OPTION_BASE + index,
                },
            );
        }
        for (index, (&label, &(bx, by, bw, bh))) in
            request.buttons.iter().zip(&layout.buttons).enumerate()
        {
            let style = if index == default_button {
                BS_DEFPUSHBUTTON as u32
            } else {
                BS_PUSHBUTTON as u32
            };
            button_hwnds.push(dialog::control(
                state.chrome.font,
                window,
                ControlSpec {
                    class: w!("Button"),
                    text: label,
                    style: style | tab,
                    ex_style: WINDOW_EX_STYLE(0),
                    bounds: (bx, by, bw, bh),
                    id: ID_BUTTON_BASE + index,
                },
            ));
        }
        center_over_target(window, target, work);
        dialog::apply_theme(window, request.dark);
        dialog::present(window);
        if let Some(Some(default_hwnd)) = button_hwnds.get(default_button).copied() {
            let _ = SetFocus(Some(default_hwnd));
        }
        dialog::run_modal(owner, window);
        Ok((state.result, std::mem::take(&mut state.checked)))
    }
}

fn ensure_class() -> Result<(), ()> {
    window_class::register(WindowClass::new(CLASS_NAME, Some(wndproc)).arrow_cursor())
        .map_err(|_| ())
}

fn scale_px(value: i32, dpi: u32) -> i32 {
    (value as i64 * dpi as i64 / 96) as i32
}

fn compute_width(
    button_widths: &[i32],
    single_line_text_w: i32,
    dpi: u32,
    max_client_w: i32,
) -> i32 {
    let margin = scale_px(DIALOG_MARGIN, dpi);
    let gap = scale_px(BUTTON_GAP, dpi);
    let min_w = scale_px(MIN_CLIENT_WIDTH, dpi);
    let max_w = scale_px(MAX_CLIENT_WIDTH, dpi);
    let buttons_sum: i32 = button_widths.iter().sum();
    let gaps_w = gap * button_widths.len().saturating_sub(1) as i32;
    let buttons_row_w = buttons_sum + gaps_w + 2 * margin;
    let desired = (single_line_text_w + 2 * margin)
        .clamp(min_w, max_w)
        .max(buttons_row_w);
    if max_client_w > 0 {
        desired.min(max_client_w)
    } else {
        desired
    }
}

fn place_layout(
    client_width: i32,
    heading_h: i32,
    body_h: i32,
    button_widths: &[i32],
    option_count: usize,
    dpi: u32,
) -> DialogLayout {
    let margin = scale_px(DIALOG_MARGIN, dpi);
    let gap = scale_px(BUTTON_GAP, dpi);
    let heading_gap = scale_px(HEADING_BODY_GAP, dpi);
    let button_h = scale_px(BUTTON_HEIGHT, dpi);
    let bar_pad_y = scale_px(COMMAND_BAR_PAD_Y, dpi);
    let bar_h = scale_px(COMMAND_BAR_HEIGHT, dpi);

    let heading_top = margin;
    let heading_bottom = heading_top + heading_h;
    let heading_rect = RECT {
        left: margin,
        top: heading_top,
        right: client_width - margin,
        bottom: heading_bottom,
    };

    let body_top = if heading_h > 0 && body_h > 0 {
        heading_bottom + heading_gap
    } else if heading_h > 0 {
        heading_bottom
    } else {
        margin
    };
    let body_bottom = body_top + body_h;
    let body_rect = RECT {
        left: margin,
        top: body_top,
        right: client_width - margin,
        bottom: body_bottom,
    };

    let option_h = scale_px(OPTION_HEIGHT, dpi);
    let mut option_top = body_bottom;
    let mut options = Vec::with_capacity(option_count);
    if option_count > 0 {
        option_top += heading_gap;
        for _ in 0..option_count {
            options.push((margin, option_top, client_width - 2 * margin, option_h));
            option_top += option_h;
        }
    }
    let command_bar_top = option_top + margin;
    let buttons_row_w =
        button_widths.iter().sum::<i32>() + gap * button_widths.len().saturating_sub(1) as i32;
    let mut x = (client_width - margin - buttons_row_w).max(margin);
    let button_y = command_bar_top + bar_pad_y;
    let mut buttons = Vec::with_capacity(button_widths.len());
    for &bw in button_widths {
        buttons.push((x, button_y, bw, button_h));
        x += bw + gap;
    }

    DialogLayout {
        client: (client_width, command_bar_top + bar_h),
        heading_rect,
        body_rect,
        options,
        command_bar_top,
        buttons,
    }
}

fn button_choice(
    id: usize,
    notification: u16,
    count: usize,
    cancel: Option<usize>,
) -> Option<Option<usize>> {
    if id == IDCANCEL.0 as usize {
        return Some(cancel);
    }
    if notification as u32 != BN_CLICKED {
        return None;
    }
    let index = id.checked_sub(ID_BUTTON_BASE)?;
    (index < count).then_some(Some(index))
}

unsafe fn nonclient_overhead(dpi: u32) -> (i32, i32) {
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let ex_style = WS_EX_CONTROLPARENT | WS_EX_DLGMODALFRAME;
    let mut rect = RECT::default();
    // SAFETY: pure window-rect calculation for frame metrics at `dpi`.
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut rect, style, false, ex_style, dpi);
    }
    (rect.right - rect.left, rect.bottom - rect.top)
}

unsafe fn measure_buttons(font: HFONT, labels: &[&str], chrome: &DialogChrome) -> Vec<i32> {
    let min_bw = chrome.s(BUTTON_WIDTH);
    let pad_x = chrome.s(BUTTON_PAD_X);
    // SAFETY: temporary screen DC released immediately after measuring labels.
    unsafe {
        let dc = GetDC(None);
        let old = SelectObject(dc, HGDIOBJ(font.0));
        let widths = labels
            .iter()
            .map(|label| {
                let mut wide_label = wide(label);
                let mut rect = RECT::default();
                let len = wide_label.len().saturating_sub(1);
                if len > 0 {
                    DrawTextW(
                        dc,
                        &mut wide_label[..len],
                        &mut rect,
                        DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
                    );
                }
                min_bw.max(rect.right - rect.left + pad_x)
            })
            .collect();
        SelectObject(dc, old);
        let _ = ReleaseDC(None, dc);
        widths
    }
}

unsafe fn measure_single_line(font: HFONT, text_wide: &mut [u16]) -> i32 {
    let len = text_wide.len().saturating_sub(1);
    if len == 0 {
        return 0;
    }
    // SAFETY: temporary screen DC released immediately after measuring.
    unsafe {
        let dc = GetDC(None);
        let old = SelectObject(dc, HGDIOBJ(font.0));
        let mut longest = 0;
        for line in text_wide[..len].split(|&c| c == b'\n' as u16) {
            if line.is_empty() {
                continue;
            }
            let mut copy = line.to_vec();
            let mut rect = RECT::default();
            DrawTextW(
                dc,
                &mut copy,
                &mut rect,
                DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
            );
            longest = longest.max(rect.right - rect.left);
        }
        SelectObject(dc, old);
        let _ = ReleaseDC(None, dc);
        longest
    }
}

unsafe fn measure_wrapped_height(font: HFONT, text_wide: &mut [u16], width: i32) -> i32 {
    let len = text_wide.len().saturating_sub(1);
    if len == 0 {
        return 0;
    }
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: width.max(1),
        bottom: 0,
    };
    // SAFETY: temporary screen DC released immediately after measuring wrapped height.
    unsafe {
        let dc = GetDC(None);
        let old = SelectObject(dc, HGDIOBJ(font.0));
        DrawTextW(
            dc,
            &mut text_wide[..len],
            &mut rect,
            DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL,
        );
        SelectObject(dc, old);
        let _ = ReleaseDC(None, dc);
    }
    rect.bottom - rect.top
}

unsafe fn center_over_target(window: HWND, target: Rect, work: Rect) {
    let mut rect = RECT::default();
    // SAFETY: `window` is our newly created hidden dialog frame.
    unsafe {
        if GetWindowRect(window, &mut rect).is_ok() {
            let origin =
                centered_in_bounds(target, work, rect.right - rect.left, rect.bottom - rect.top);
            let _ = SetWindowPos(
                window,
                None,
                origin.x,
                origin.y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

unsafe extern "system" fn wndproc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_NCCREATE => {
            // SAFETY: standard `GWLP_USERDATA` setup on create.
            unsafe { window_state::attach_create_param::<MessageDialogState>(window, lparam) };
            // SAFETY: default non-client creation processing.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_NCDESTROY => {
            // SAFETY: caller owns `MessageDialogState` on stack; detach only.
            unsafe { window_state::detach(window) };
            // SAFETY: default non-client teardown processing.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_ERASEBKGND => {
            // SAFETY: non-reentrant state borrow on the UI thread.
            let brush = unsafe {
                window_state::with_state::<MessageDialogState, _>(window, |state| {
                    state.chrome.body_brush
                })
            };
            match brush {
                Some(brush) => {
                    // SAFETY: erases our dialog body cleanly inside `WM_ERASEBKGND`.
                    unsafe { dialog_controls::erase_dialog_body(window, wparam, brush) }
                }
                None => {
                    // SAFETY: state absent; defer to default handler.
                    unsafe { DefWindowProcW(window, message, wparam, lparam) }
                }
            }
        }
        WM_PAINT => {
            // Copy paint data out before `BeginPaint`, because `BeginPaint` may
            // synchronously send `WM_ERASEBKGND` and re-borrow `with_state`.
            // SAFETY: non-reentrant state borrow on the UI thread.
            let data = unsafe {
                window_state::with_state::<MessageDialogState, _>(window, |state| {
                    (
                        PaintSnapshot {
                            chrome: state.chrome.paint(),
                            body_font: state.chrome.font,
                            heading_font: state.heading_font,
                            heading_rect: state.heading_rect,
                            body_rect: state.body_rect,
                            command_bar_top: state.command_bar_top,
                        },
                        state.heading.clone(),
                        state.text.clone(),
                    )
                })
            };
            if let Some((snap, mut heading, mut text)) = data {
                let mut ps = PAINTSTRUCT::default();
                let mut client = RECT::default();
                // SAFETY: standard `BeginPaint`/`EndPaint` on our live window.
                unsafe {
                    let dc = BeginPaint(window, &mut ps);
                    let _ = GetClientRect(window, &mut client);
                    dialog_controls::paint_command_bar(
                        dc,
                        client,
                        snap.command_bar_top,
                        snap.chrome,
                    );
                    SetBkMode(dc, TRANSPARENT);
                    SetTextColor(dc, colorref(snap.chrome.colors.text));
                    let old_font = SelectObject(dc, HGDIOBJ(snap.heading_font.0));
                    let heading_len = heading.len().saturating_sub(1);
                    if heading_len > 0 {
                        let mut rect = snap.heading_rect;
                        DrawTextW(
                            dc,
                            &mut heading[..heading_len],
                            &mut rect,
                            DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL,
                        );
                    }
                    SelectObject(dc, HGDIOBJ(snap.body_font.0));
                    let text_len = text.len().saturating_sub(1);
                    if text_len > 0 {
                        let mut rect = snap.body_rect;
                        DrawTextW(
                            dc,
                            &mut text[..text_len],
                            &mut rect,
                            DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL,
                        );
                    }
                    SelectObject(dc, old_font);
                    let _ = EndPaint(window, &ps);
                }
                return LRESULT(0);
            }
            // SAFETY: fallback if window state was already detached.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_CTLCOLORBTN | WM_CTLCOLORSTATIC => {
            // SAFETY: lparam identifies the control requesting its colors.
            let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut _)) } as usize;
            // SAFETY: non-reentrant state borrow on the UI thread.
            if let Some(brush) = unsafe {
                window_state::with_state::<MessageDialogState, _>(window, |state| {
                    state.chrome.control_color_for(
                        message,
                        wparam,
                        lparam,
                        false,
                        id < ID_OPTION_BASE,
                    )
                })
            }
            .flatten()
            {
                return brush;
            }
            // SAFETY: state absent; defer to default handler.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_NOTIFY => {
            // SAFETY: `lparam` points to Windows' `NMHDR` for this notification.
            let header = unsafe { &*(lparam.0 as *const NMHDR) };
            if header.code == NM_CUSTOMDRAW
                && let Some(result) =
                    // SAFETY: non-reentrant state borrow; `lparam` points to `NMCUSTOMDRAW` from a child button.
                    unsafe {
                        window_state::with_state::<MessageDialogState, _>(window, |state| {
                            dialog_controls::draw_disabled_push_button(
                                lparam,
                                state.chrome.colors,
                                state.chrome.command_bar_brush,
                                state.chrome.font,
                            )
                        })
                    }
                    .flatten()
            {
                return result;
            }
            // SAFETY: unhandled notifications defer cleanly.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        DM_GETDEFID => {
            // SAFETY: non-reentrant state borrow on the UI thread.
            if let Some(default_button) = unsafe {
                window_state::with_state::<MessageDialogState, _>(window, |s| s.default_button)
            } {
                return LRESULT((DC_HASDEFID << 16) | (ID_BUTTON_BASE + default_button) as isize);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = loword(wparam.0 as isize) as usize;
            let notification = hiword(wparam.0 as isize) as u16;
            if let Some(index) = id.checked_sub(ID_OPTION_BASE)
                && notification as u32 == BN_CLICKED
                && lparam.0 != 0
            {
                // SAFETY: read the notifying checkbox before borrowing the dialog state.
                unsafe {
                    let checked =
                        SendMessageW(HWND(lparam.0 as *mut _), BM_GETCHECK, None, None).0 == 1;
                    window_state::with_state::<MessageDialogState, _>(window, |state| {
                        if let Some(value) = state.checked.get_mut(index) {
                            *value = checked;
                        }
                    });
                }
                return LRESULT(0);
            }
            // SAFETY: non-reentrant state borrow on the UI thread.
            let close_target = unsafe {
                window_state::with_state::<MessageDialogState, _>(window, |state| {
                    if let Some(chosen) =
                        button_choice(id, notification, state.button_count, state.cancel_button)
                    {
                        state.result = chosen;
                        Some(state.owner)
                    } else {
                        None
                    }
                })
            }
            .flatten();
            if let Some(owner) = close_target {
                // SAFETY: `owner` and `window` belong to the UI thread.
                unsafe { dialog::close(owner, window) };
                return LRESULT(0);
            }
            // SAFETY: unhandled commands defer cleanly.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_CLOSE => {
            // SAFETY: non-reentrant state borrow on the UI thread.
            if let Some(owner) = unsafe {
                window_state::with_state::<MessageDialogState, _>(window, |state| {
                    state.result = state.cancel_button;
                    state.owner
                })
            } {
                // SAFETY: `owner` and `window` belong to the UI thread.
                unsafe { dialog::close(owner, window) };
                return LRESULT(0);
            }
            // SAFETY: state absent; let Windows destroy the window.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        _ => {
            // SAFETY: standard default processing for other messages.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn width_stays_within_bounds_and_expands_for_buttons() {
        let narrow = compute_width(&[96, 96], 120, 96, 1920);
        assert_eq!(narrow, MIN_CLIENT_WIDTH);

        let mid = compute_width(&[96, 96], 390, 96, 1920);
        assert_eq!(mid, 390 + 2 * DIALOG_MARGIN);

        let long_text = compute_width(&[96, 96], 900, 96, 1920);
        assert_eq!(long_text, MAX_CLIENT_WIDTH);

        let three_wide_buttons = compute_width(&[160, 160, 160], 200, 96, 1920);
        assert_eq!(
            three_wide_buttons,
            3 * 160 + 2 * BUTTON_GAP + 2 * DIALOG_MARGIN
        );

        let clamped = compute_width(&[160, 160, 160], 900, 96, 400);
        assert_eq!(clamped, 400);
    }

    #[test]
    fn layout_right_aligns_buttons_in_command_bar() {
        let layout = place_layout(400, 24, 40, &[100, 96], 0, 96);
        assert_eq!(
            layout.heading_rect,
            RECT {
                left: 16,
                top: 16,
                right: 384,
                bottom: 40
            }
        );
        assert_eq!(
            layout.body_rect,
            RECT {
                left: 16,
                top: 50,
                right: 384,
                bottom: 90
            }
        );
        assert_eq!(layout.command_bar_top, 90 + DIALOG_MARGIN);
        assert_eq!(
            layout.client,
            (400, 90 + DIALOG_MARGIN + COMMAND_BAR_HEIGHT)
        );
        assert_eq!(
            layout.buttons,
            vec![
                (400 - 16 - 96 - 8 - 100, 90 + 16 + 14, 100, BUTTON_HEIGHT),
                (400 - 16 - 96, 90 + 16 + 14, 96, BUTTON_HEIGHT),
            ]
        );
    }

    #[test]
    fn options_fit_between_body_and_command_bar_at_each_scale() {
        for dpi in [96, 144, 192] {
            let layout = place_layout(600, 32, 80, &[100, 96], 2, dpi);
            let [first, last] = layout.options.as_slice() else {
                panic!()
            };
            assert!(first.1 > layout.body_rect.bottom);
            assert_eq!(first.1 + first.3, last.1);
            assert!(last.1 + last.3 < layout.command_bar_top);
            assert_eq!(first.0 + first.2, layout.body_rect.right);
            assert_eq!(button_choice(ID_OPTION_BASE, 0, 2, None), None);
        }
    }

    #[test]
    fn button_choice_maps_clicks_and_cancel() {
        let clicked = BN_CLICKED as u16;
        assert_eq!(
            button_choice(IDCANCEL.0 as usize, 0, 2, Some(1)),
            Some(Some(1))
        );
        assert_eq!(button_choice(IDCANCEL.0 as usize, 0, 2, None), Some(None));
        assert_eq!(
            button_choice(ID_BUTTON_BASE, clicked, 2, Some(1)),
            Some(Some(0))
        );
        assert_eq!(
            button_choice(ID_BUTTON_BASE + 1, clicked, 2, Some(1)),
            Some(Some(1))
        );
        assert_eq!(button_choice(ID_BUTTON_BASE + 2, clicked, 2, Some(1)), None);
        assert_eq!(button_choice(ID_BUTTON_BASE, 99, 2, Some(1)), None);
    }
}
