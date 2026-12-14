//! Control commands and events for the settings window: field edits, the
//! color picker, slider scrolling, and the color and text helpers.

use super::update::{Update, set_swatch};
use super::*;
use windows::Win32::Foundation::{COLORREF, POINT};
use windows::Win32::Graphics::Gdi::{MapWindowPoints, RDW_UPDATENOW, UnionRect};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsWindowVisible, SWP_HIDEWINDOW, SWP_NOMOVE, SWP_NOREDRAW, SWP_NOSIZE,
    SWP_SHOWWINDOW,
};

pub(crate) fn colorref(color: Color) -> COLORREF {
    COLORREF(color.r as u32 | ((color.g as u32) << 8) | ((color.b as u32) << 16))
}

pub(super) unsafe fn window_text(control: HWND) -> String {
    // SAFETY: the buffer is sized from GetWindowTextLengthW plus the NUL.
    unsafe {
        let length = GetWindowTextLengthW(control).max(0) as usize;
        let mut buffer = vec![0u16; length + 1];
        let copied = GetWindowTextW(control, &mut buffer).max(0) as usize;
        String::from_utf16_lossy(&buffer[..copied])
    }
}

/// Handles WM_COMMAND from a field control. Any dispatch is the last thing
/// done, because the handler may destroy this window.
pub(super) unsafe fn on_field_command(window: HWND, id: usize, code: u32, control: HWND) {
    let index = (id - CONTROL_BASE) / 4;
    let part = (id - CONTROL_BASE) % 4;
    // SAFETY: for every call, `window` is the live settings window and
    // `control` its child; state borrows end before any control message is
    // sent.
    unsafe {
        let Some(Some((field, color))) = with_state(window, |state| {
            if state.updating {
                return None;
            }
            let (field, _) = state.fields.get(index)?;
            let color = match field.kind {
                FieldKind::Color { color } => color,
                _ => Color::TRANSPARENT,
            };
            Some((field.clone(), color))
        }) else {
            return;
        };
        // A slider's editable value box commits when it loses focus, so typing
        // is not clamped or rewritten under the caret.
        if part == PART_SECONDARY {
            if let FieldKind::Slider {
                min,
                max,
                value: stored,
                editable: true,
                ..
            } = &field.kind
                && code == EN_KILLFOCUS
            {
                let stored = *stored;
                let typed = window_text(control).trim().parse::<i32>().unwrap_or(stored);
                let value = typed.clamp(*min, *max);
                if value != stored {
                    with_state(window, |state| {
                        if let Some((field, _)) = state.fields.get_mut(index)
                            && let FieldKind::Slider { value: slot, .. } = &mut field.kind
                        {
                            *slot = value;
                        }
                    });
                    settings_event(SettingsEvent::Changed {
                        field: field.id,
                        value: FieldValue::Slider(value),
                    });
                } else {
                    // Reject invalid or out-of-range text.
                    with_state(window, |state| state.updating = true);
                    let text = wide(&value.to_string());
                    let _ = SetWindowTextW(control, PCWSTR(text.as_ptr()));
                    with_state(window, |state| state.updating = false);
                }
            }
            return;
        }
        if part != PART_MAIN {
            return;
        }
        let value = match (&field.kind, code) {
            (FieldKind::Choice { .. }, CBN_SELCHANGE) => {
                let selected = SendMessageW(control, CB_GETCURSEL, None, None).0;
                (selected >= 0).then_some(FieldValue::Choice(selected as usize))
            }
            (FieldKind::Toggle { .. }, BN_CLICKED) => {
                let checked = SendMessageW(control, BM_GETCHECK, None, None).0 == 1;
                Some(FieldValue::Toggle(checked))
            }
            (
                FieldKind::Text {
                    read_only: false, ..
                },
                EN_CHANGE,
            ) => Some(FieldValue::Text(window_text(control))),
            (FieldKind::Color { .. }, BN_CLICKED) => {
                let dark = with_state(window, |state| state.colors.dark).unwrap_or(false);
                // The pick's `Event::RecentColors` is queued, and delivered
                // with the `Changed` this branch dispatches last.
                crate::win32::runtime::pick_color(window, color, dark).map(FieldValue::Color)
            }
            (FieldKind::Button { .. }, BN_CLICKED) => {
                settings_event(SettingsEvent::Button { field: field.id });
                return;
            }
            _ => None,
        };
        let Some(value) = value else {
            return;
        };
        if let FieldValue::Choice(chosen) = value {
            with_state(window, |state| {
                if let Some((field, _)) = state.fields.get_mut(index)
                    && let FieldKind::Choice { selected, .. } = &mut field.kind
                {
                    *selected = chosen;
                }
            });
        } else if let FieldValue::Color(color) = value {
            let updates = with_state(window, |state| {
                let mut updates = Vec::new();
                if let Some((field, controls)) = state.fields.get_mut(index) {
                    field.kind = FieldKind::Color { color };
                    set_swatch(controls, color, &mut updates);
                }
                updates
            })
            .unwrap_or_default();
            for update in updates {
                match update {
                    Update::Repaint(hwnd) => {
                        let _ = InvalidateRect(Some(hwnd), None, true);
                    }
                    Update::Text(hwnd, text) => {
                        let text = wide(&text);
                        let _ = SetWindowTextW(hwnd, PCWSTR(text.as_ptr()));
                    }
                    _ => {}
                }
            }
        }
        settings_event(SettingsEvent::Changed {
            field: field.id,
            value,
        });
    }
}

pub(super) unsafe fn on_scroll(window: HWND, control: HWND) {
    // SAFETY: for every call, `control` is a trackbar child of this window.
    unsafe {
        let Some(Some((index, field_id, suffix, last, value_text, value_edit))) =
            with_state(window, |state| {
                if state.updating {
                    return None;
                }
                let index = state.field_index_for(control)?;
                let (field, controls) = &state.fields[index];
                match &field.kind {
                    FieldKind::Slider { value, suffix, .. } => Some((
                        index,
                        field.id,
                        suffix.clone(),
                        *value,
                        controls.value_text,
                        controls.value_edit,
                    )),
                    _ => None,
                }
            })
        else {
            return;
        };
        let value = SendMessageW(control, TBM_GETPOS, None, None).0 as i32;
        if value == last {
            return;
        }
        with_state(window, |state| {
            if let Some((field, _)) = state.fields.get_mut(index)
                && let FieldKind::Slider { value: stored, .. } = &mut field.kind
            {
                *stored = value;
            }
        });
        if let Some(edit) = value_edit {
            // Setting the text raises EN_CHANGE; ignore it.
            with_state(window, |state| state.updating = true);
            let text_value = wide(&value.to_string());
            let _ = SetWindowTextW(edit, PCWSTR(text_value.as_ptr()));
            with_state(window, |state| state.updating = false);
        } else if let Some(text) = value_text {
            let text_value = wide(&format!("{value}{suffix}"));
            let _ = SetWindowTextW(text, PCWSTR(text_value.as_ptr()));
        }
        settings_event(SettingsEvent::Changed {
            field: field_id,
            value: FieldValue::Slider(value),
        });
    }
}

/// Shows the page at `index` and hides the rest, painting the swap once.
///
/// Shown and hidden with `ShowWindow`, each page repaints on its own, so a
/// frame could show the old page gone and the new one half drawn. Instead of
/// sending `WM_SETREDRAW` to the settings window—which clears `WS_VISIBLE` and
/// discards pending invalidations across unrelated sibling panes—each page is
/// toggled with `SWP_NOREDRAW`, then the area they cover is painted in one
/// pass. Nothing happens when the page already shows alone.
pub(super) unsafe fn show_page(settings: HWND, pages: &[HWND], index: usize) {
    let Some(&page) = pages.get(index) else {
        return;
    };
    // SAFETY: the handles are live page windows of the settings window.
    unsafe {
        let shown: Vec<HWND> = pages
            .iter()
            .copied()
            .filter(|each| IsWindowVisible(*each).as_bool())
            .collect();
        if shown == [page] {
            return;
        }
        // A page newly shown starts at its top.
        if !shown.contains(&page) {
            super::scroll::to_top(settings, index);
        }
        let freeze = IsWindowVisible(settings).as_bool();
        if freeze {
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW;
            let _ = SetWindowPos(page, None, 0, 0, 0, 0, flags | SWP_SHOWWINDOW);
            for other in shown.iter().filter(|each| **each != page) {
                let _ = SetWindowPos(*other, None, 0, 0, 0, 0, flags | SWP_HIDEWINDOW);
            }
            let area = shown
                .iter()
                .map(|each| client_rect_of(settings, *each))
                .fold(client_rect_of(settings, page), |union, rect| {
                    let mut both = RECT::default();
                    let _ = UnionRect(&mut both, &union, &rect);
                    both
                });
            let _ = RedrawWindow(
                Some(settings),
                Some(&area),
                None,
                RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN | RDW_UPDATENOW,
            );
        } else {
            let _ = ShowWindow(page, SW_SHOW);
            for other in shown.iter().filter(|each| **each != page) {
                let _ = ShowWindow(*other, SW_HIDE);
            }
        }
    }
}

/// `child`'s rect in `parent`'s client coordinates.
pub(super) unsafe fn client_rect_of(parent: HWND, child: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: both are live windows; the points are a local array.
    unsafe {
        let _ = GetWindowRect(child, &mut rect);
        let mut corners = [
            POINT {
                x: rect.left,
                y: rect.top,
            },
            POINT {
                x: rect.right,
                y: rect.bottom,
            },
        ];
        MapWindowPoints(None, Some(parent), &mut corners);
        RECT {
            left: corners[0].x,
            top: corners[0].y,
            right: corners[1].x,
            bottom: corners[1].y,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorref_packs_bgr() {
        let color = Color::rgb(0x12, 0x34, 0x56);
        assert_eq!(colorref(color).0, 0x0056_3412);
    }
}
