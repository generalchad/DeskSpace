//! Draws a disabled check box or push button in dark mode. The dark visual
//! style draws a disabled one's text almost as bright as an enabled one's
//! (#CCCCCC), and its text color cannot be set, so it did not look disabled
//! beside the grey labels. Light mode greys it itself.

use windows::Win32::UI::Controls::{
    BP_CHECKBOX, BP_PUSHBUTTON, CBS_CHECKEDDISABLED, CBS_UNCHECKEDDISABLED, CDDS_PREPAINT,
    CDIS_DISABLED, CDRF_SKIPDEFAULT, CloseThemeData, DrawThemeBackground, GetThemePartSize,
    NM_CUSTOMDRAW, NMCUSTOMDRAW, NMHDR, OpenThemeData, PBS_DISABLED, TS_DRAW,
};

use super::build::scaled;
use super::commands::window_text;
use super::*;
use crate::win32::system::draw_text;

/// The gap between a check box and its text, at 96 DPI.
const CHECK_GAP: i32 = 3;

/// What the notification's control is drawn as.
#[derive(Clone, Copy)]
enum Look {
    Check { on: bool },
    Push,
}

/// Answers a `WM_NOTIFY`: draws the control and returns the result when it is
/// a disabled check box or push button being painted in dark mode, else
/// `None`.
pub(super) unsafe fn on_notify(window: HWND, lparam: LPARAM) -> Option<LRESULT> {
    let header = lparam.0 as *const NMHDR;
    if header.is_null() {
        return None;
    }
    // SAFETY: Windows passes a live NMHDR with WM_NOTIFY, which starts an
    // NMCUSTOMDRAW when its code is NM_CUSTOMDRAW. The borrow copies plain
    // values and handles out before anything is drawn.
    unsafe {
        if (*header).code != NM_CUSTOMDRAW {
            return None;
        }
        let draw = &*(lparam.0 as *const NMCUSTOMDRAW);
        if draw.dwDrawStage != CDDS_PREPAINT || draw.uItemState.0 & CDIS_DISABLED.0 == 0 {
            return None;
        }
        let control = draw.hdr.hwndFrom;
        let (look, colors, background, font, dpi) = with_state(window, |state| {
            if !state.colors.dark {
                return None;
            }
            let (look, background) = if state.apply == Some(control) {
                (Look::Push, state.command_bar_brush)
            } else {
                let index = state.field_index_for(control)?;
                let look = match state.fields.get(index)?.0.kind {
                    FieldKind::Toggle { on } => Look::Check { on },
                    FieldKind::Button { .. } => Look::Push,
                    _ => return None,
                };
                (look, state.field_background(index).1)
            };
            Some((look, state.colors, background, state.font, state.dpi))
        })
        .flatten()?;
        let theme = OpenThemeData(Some(control), w!("Button"));
        if theme.is_invalid() {
            return None;
        }
        let dc = draw.hdc;
        let mut text_rect = draw.rc;
        FillRect(dc, &draw.rc, background);
        let align = match look {
            Look::Push => {
                let _ =
                    DrawThemeBackground(theme, dc, BP_PUSHBUTTON.0, PBS_DISABLED.0, &draw.rc, None);
                DT_CENTER
            }
            Look::Check { on } => {
                let part = if on {
                    CBS_CHECKEDDISABLED.0
                } else {
                    CBS_UNCHECKEDDISABLED.0
                };
                let size = GetThemePartSize(theme, Some(dc), BP_CHECKBOX.0, part, None, TS_DRAW)
                    .unwrap_or_default();
                let top = draw.rc.top + (draw.rc.bottom - draw.rc.top - size.cy) / 2;
                let mark = RECT {
                    left: draw.rc.left,
                    top,
                    right: draw.rc.left + size.cx,
                    bottom: top + size.cy,
                };
                let _ = DrawThemeBackground(theme, dc, BP_CHECKBOX.0, part, &mark, None);
                text_rect.left = mark.right + scaled(CHECK_GAP, dpi);
                DT_LEFT
            }
        };
        let _ = CloseThemeData(theme);
        let previous = SelectObject(dc, HGDIOBJ(font.0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, colorref(colors.disabled_text));
        draw_text(
            dc,
            &window_text(control),
            &mut text_rect,
            align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(dc, previous);
        Some(LRESULT(CDRF_SKIPDEFAULT as isize))
    }
}
