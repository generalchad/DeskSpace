//! Scrolling a settings page that is taller than the window: its scroll bar,
//! the wheel, PageUp, PageDown, Home, End, and Tab focus.
//!
//! The page's controls keep their layout coordinates and are moved with the
//! content (`SW_SCROLLCHILDREN`), so nothing else in the window has to know a
//! page is scrolled; only `cards::erase_page`, which draws the cards, reads
//! the offset.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::UpdateWindow;
use windows::Win32::UI::Controls::{EM_SETSEL, SetScrollInfo};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, SetFocus, VK_END, VK_HOME, VK_NEXT, VK_PRIOR,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetScrollInfo, IsChild, MSG, SB_BOTTOM, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN,
    SB_PAGEUP, SB_THUMBPOSITION, SB_THUMBTRACK, SB_TOP, SB_VERT, SCROLLBAR_COMMAND, SCROLLINFO,
    SIF_PAGE, SIF_POS, SIF_RANGE, SIF_TRACKPOS, SW_ERASE, SW_INVALIDATE, SW_SCROLLCHILDREN,
    ScrollWindowEx, SendMessageW, WM_KEYDOWN,
};

use crate::page_scroll::{PageScroll, ScrollInput};
use crate::ui::FieldKind;
use crate::win32::system::{hiword, loword};
use crate::win32::wheel_to_page::is_dropdown_open;

use super::build::scaled;
use super::with_state;

/// One scroll-bar arrow's step, at 96 DPI: about one row of fields.
const SCROLL_LINE: i32 = 40;
/// Space kept clear above or below a control that Tab brings into view, at
/// 96 DPI.
const REVEAL_MARGIN: i32 = 8;

/// Shows `scroll` on `page`'s scroll bar, which Windows hides while the page
/// fits.
pub(super) unsafe fn set_bar(page: HWND, scroll: PageScroll) {
    let info = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
        nMin: 0,
        nMax: scroll.content() - 1,
        nPage: scroll.view() as u32,
        nPos: scroll.offset(),
        nTrackPos: 0,
    };
    // SAFETY: `page` is a live page container of ours.
    unsafe {
        SetScrollInfo(page, SB_VERT, &info, true);
    }
}

/// Moves `page` of the settings window `settings` for `input`.
unsafe fn scroll_page(settings: HWND, page: HWND, input: ScrollInput) {
    // SAFETY: the borrow only updates the offset; the page is scrolled after
    // it, since scrolling sends messages.
    unsafe {
        let Some((moved, scroll)) = with_state(settings, |state| {
            let index = state.pages.iter().position(|each| *each == page)?;
            let line = scaled(SCROLL_LINE, state.dpi);
            let scroll = state.scrolls.get_mut(index)?;
            Some((scroll.apply(input, line), *scroll))
        })
        .flatten() else {
            return;
        };
        if moved == 0 {
            return;
        }
        // https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-scrollwindowex
        let _ = ScrollWindowEx(
            page,
            0,
            -moved,
            None,
            None,
            None,
            None,
            SW_SCROLLCHILDREN | SW_INVALIDATE | SW_ERASE,
        );
        set_bar(page, scroll);
        // Paint the uncovered strip now, so a held arrow or a fast wheel does
        // not leave it blank until the queue empties.
        let _ = UpdateWindow(page);
    }
}

/// Puts the page at `index` back at its top, as a page newly shown starts.
pub(super) unsafe fn to_top(settings: HWND, index: usize) {
    // SAFETY: the handle is copied out under a short borrow.
    unsafe {
        if let Some(page) = with_state(settings, |state| state.pages.get(index).copied()).flatten()
        {
            scroll_page(settings, page, ScrollInput::Top);
        }
    }
}

/// `WM_VSCROLL` from `page`'s own scroll bar.
pub(super) unsafe fn on_vscroll(settings: HWND, page: HWND, wparam: WPARAM) {
    let input = match SCROLLBAR_COMMAND(loword(wparam.0 as isize)) {
        SB_LINEUP => ScrollInput::LineUp,
        SB_LINEDOWN => ScrollInput::LineDown,
        SB_PAGEUP => ScrollInput::PageUp,
        SB_PAGEDOWN => ScrollInput::PageDown,
        SB_TOP => ScrollInput::Top,
        SB_BOTTOM => ScrollInput::Bottom,
        SB_THUMBTRACK | SB_THUMBPOSITION => {
            // The message carries only 16 bits of position; the scroll bar
            // has the full one.
            let mut info = SCROLLINFO {
                cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                fMask: SIF_TRACKPOS,
                ..Default::default()
            };
            // SAFETY: `info` is a valid out-parameter for the live page.
            let _ = unsafe { GetScrollInfo(page, SB_VERT, &mut info) };
            ScrollInput::To(info.nTrackPos)
        }
        _ => return,
    };
    // SAFETY: the caller passes the live settings window and its page.
    unsafe { scroll_page(settings, page, input) }
}

/// Whether any drop-down on `page` currently has its list open.
unsafe fn has_open_dropdown(settings: HWND, page: HWND) -> bool {
    // SAFETY: `combos` holds live combo-box controls copied out under a short
    // borrow; `IsChild` and `is_dropdown_open` run after the borrow ends.
    unsafe {
        let combos: Vec<HWND> = with_state(settings, |state| {
            state
                .fields
                .iter()
                .filter_map(|(field, controls)| {
                    matches!(field.kind, FieldKind::Choice { .. })
                        .then_some(controls.main)
                        .flatten()
                })
                .collect()
        })
        .unwrap_or_default();
        combos
            .into_iter()
            .any(|combo| IsChild(page, combo).as_bool() && is_dropdown_open(combo))
    }
}

/// A wheel notch over `page`, or passed up from one of its controls.
pub(super) unsafe fn on_wheel(settings: HWND, page: HWND, wparam: WPARAM) {
    let delta = hiword(wparam.0 as isize);
    // SAFETY: the caller passes the live settings window and its page.
    unsafe {
        if has_open_dropdown(settings, page) {
            return;
        }
        scroll_page(settings, page, ScrollInput::Wheel(delta));
    }
}

/// Handle search before IsDialogMessage can turn Enter into OK or Esc into Cancel.
fn search_key(window: HWND, message: &MSG) -> bool {
    use super::{LB_GETCURSEL, LB_SETCURSEL, SetWindowTextW, commands, nav, w};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_F, VK_RETURN, VK_UP,
    };
    // SAFETY: these are live children of the settings window. End the state
    // borrow before sending messages, changing focus or dispatching an event.
    unsafe {
        if !IsChild(window, message.hwnd).as_bool() {
            return false;
        }
        let Some(Some((edit, list))) = with_state(window, |s| {
            s.search
                .as_ref()
                .map(|search| (search.edit, search.results))
        }) else {
            return false;
        };
        let key = message.wParam.0 as u16;
        if key == VK_F.0 && GetKeyState(VK_CONTROL.0.into()) < 0 {
            let _ = SetFocus(Some(edit));
            SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            return true;
        }
        if ![edit, list].contains(&message.hwnd) {
            return false;
        }
        if key == VK_ESCAPE.0 && !commands::window_text(edit).is_empty() {
            let _ = SetFocus(Some(edit));
            let _ = SetWindowTextW(edit, w!(""));
        } else if key == VK_RETURN.0 {
            nav::choose(window);
        } else if (key == VK_DOWN.0 || key == VK_UP.0)
            && !commands::window_text(edit).trim().is_empty()
        {
            let index = SendMessageW(list, LB_GETCURSEL, None, None).0;
            let next = if key == VK_DOWN.0 {
                index + 1
            } else {
                index - 1
            };
            SendMessageW(list, LB_SETCURSEL, Some(WPARAM(next.max(0) as usize)), None);
        } else {
            return false;
        }
        true
    }
}

/// PageUp, PageDown, Home, or End pressed while a control on a settings page
/// has the focus: scrolls that page and returns true, so the message loop
/// drops the key. A drop-down, a text box, and a slider keep these keys,
/// since each moves its own value or caret with them.
pub(crate) fn on_page_key(settings: HWND, message: &MSG) -> bool {
    if message.message != WM_KEYDOWN {
        return false;
    }
    if search_key(settings, message) {
        return true;
    }
    let input = match message.wParam.0 as u16 {
        key if key == VK_PRIOR.0 => ScrollInput::PageUp,
        key if key == VK_NEXT.0 => ScrollInput::PageDown,
        key if key == VK_HOME.0 => ScrollInput::Top,
        key if key == VK_END.0 => ScrollInput::Bottom,
        _ => return false,
    };
    let focus = message.hwnd;
    // SAFETY: `settings` is the live settings window; the handles are copied
    // out under a short borrow, and the class read is into a sized buffer.
    unsafe {
        let Some(pages) = with_state(settings, |state| state.pages.clone()) else {
            return false;
        };
        let Some(page) = pages
            .into_iter()
            .find(|page| IsChild(*page, focus).as_bool())
        else {
            return false;
        };
        let mut class = [0u16; 32];
        let length = GetClassNameW(focus, &mut class) as usize;
        let keeps_keys = matches!(
            String::from_utf16_lossy(&class[..length]).as_str(),
            "ComboBox" | "Edit" | "msctls_trackbar32"
        );
        if keeps_keys {
            return false;
        }
        scroll_page(settings, page, input);
        true
    }
}

/// Scrolls the shown page to the focused control after `IsDialogMessage`
/// moves the focus onto one of its controls.
pub(crate) fn reveal_focus(settings: HWND) {
    // SAFETY: `GetFocus` reads the thread's focus; `settings` is the live
    // settings window, and its state borrow ends before any window query or
    // scroll.
    unsafe {
        let focus = GetFocus();
        let Some(Some((page, scroll, margin, is_choice))) = with_state(settings, |state| {
            if focus == state.last_focus {
                return None;
            }
            state.last_focus = focus;
            let is_choice = state.fields.iter().any(|(field, controls)| {
                controls.main == Some(focus) && matches!(field.kind, FieldKind::Choice { .. })
            });
            let index = state.form.nav.page_of(state.form.nav.selected)?;
            let page = *state.pages.get(index)?;
            let scroll = *state.scrolls.get(index)?;
            Some((page, scroll, scaled(REVEAL_MARGIN, state.dpi), is_choice))
        }) else {
            return;
        };
        if focus.is_invalid()
            || !scroll.overflows()
            || !IsChild(page, focus).as_bool()
            || (is_choice && is_dropdown_open(focus))
        {
            return;
        }
        let rect = super::commands::client_rect_of(page, focus);
        let top = rect.top + scroll.offset();
        let bottom = rect.bottom + scroll.offset();
        if let Some(to) = scroll.reveal(top, bottom, margin) {
            scroll_page(settings, page, ScrollInput::To(to));
        }
    }
}

/// Gives field `id`'s control the keyboard focus, with a text box's text
/// selected so typing replaces it; `reveal_focus` then scrolls it into
/// view. Nothing for a field the form lacks or that has no control.
pub(crate) fn focus_field(settings: HWND, id: u32) {
    // SAFETY: `settings` is the live settings window; the state borrow ends
    // before SetFocus, whose focus messages reach the window procedures.
    unsafe {
        let control = with_state(settings, |state| {
            state
                .fields
                .iter()
                .find(|(field, _)| field.id == id)
                .and_then(|(field, controls)| {
                    let index = state.form.nav.page_of(state.form.nav.selected)?;
                    Some((
                        controls.main?,
                        field.enabled,
                        matches!(field.kind, FieldKind::Text { .. }),
                        *state.pages.get(index)?,
                        *state.scrolls.get(index)?,
                        scaled(REVEAL_MARGIN, state.dpi),
                    ))
                })
        })
        .flatten();
        if let Some((control, enabled, text, page, scroll, margin)) = control
            && IsChild(page, control).as_bool()
        {
            let rect = super::commands::client_rect_of(page, control);
            if let Some(to) = scroll.reveal(
                rect.top + scroll.offset(),
                rect.bottom + scroll.offset(),
                margin,
            ) {
                scroll_page(settings, page, ScrollInput::To(to));
            }
            if enabled {
                let _ = SetFocus(Some(control));
                if text {
                    SendMessageW(control, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                }
            }
        }
    }
}
