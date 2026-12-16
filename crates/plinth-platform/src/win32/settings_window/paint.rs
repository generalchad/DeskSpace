//! Owner-draw painting for the settings window: the body, command bar,
//! rail rows, scopes, and the destructive header button.

use super::build::scaled;
use super::commands::{colorref, window_text};
use super::nav::NavRow;
use super::*;
use crate::ScopeIcon;
use crate::win32::system::draw_text;
use plinth_core::geometry::Rect;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, AlphaBlend, BLENDFUNCTION, CreateCompatibleDC, DeleteDC,
    GetStockObject, NULL_PEN,
};

/// A space's own icon in the scopes pane, at 96 DPI.
const SCOPE_ICON_SIDE: i32 = 16;

/// The radius of a marked scope's dot, at 96 DPI.
const MARK_RADIUS: i32 = 4;

/// The text area of a scope row inside `row_rect`, after its indent and
/// `symbol_width` (icon or kind glyph, 0 when absent) and before any marked
/// dot. Shared by `on_draw_scope` and the scopes tooltip so the two cannot
/// disagree about when a label is clipped.
pub(super) fn scope_text_rect(
    row_rect: RECT,
    row: &SettingsScope,
    symbol_width: i32,
    dpi: u32,
) -> RECT {
    let inset = scaled(12, dpi);
    let mut left = row_rect.left
        + inset
        + if row.indent {
            scaled(SCOPE_INDENT, dpi)
        } else {
            0
        };
    if symbol_width > 0 {
        left += symbol_width + scaled(SCOPE_GLYPH_GAP, dpi);
    }
    let mut right = row_rect.right - inset;
    if row.marked {
        let radius = scaled(MARK_RADIUS, dpi);
        right -= 3 * radius;
    }
    RECT {
        left,
        top: row_rect.top,
        right,
        bottom: row_rect.bottom,
    }
}

/// Whether `row`'s label overflows its text area in `row_rect` and therefore
/// draws with an ellipsis. `dc` is a live device context for the window; `font`
/// is the scopes pane's body font.
pub(super) unsafe fn scope_label_clipped(
    dc: HDC,
    font: HFONT,
    glyph_font: HFONT,
    row_rect: RECT,
    row: &SettingsScope,
    dpi: u32,
) -> bool {
    // SAFETY: `dc`, `font`, and `glyph_font` are live GDI handles; the prior
    // font is restored before returning.
    unsafe {
        let previous = SelectObject(dc, HGDIOBJ(font.0));
        let symbol_width = if row.icon.is_some() {
            scaled(SCOPE_ICON_SIDE, dpi)
        } else if row
            .glyph
            .filter(|_| !glyph_font.is_invalid())
            .and_then(|glyph| u16::try_from(u32::from(glyph)).ok())
            .is_some()
        {
            let mut metrics = TEXTMETRICW::default();
            let _ = GetTextMetricsW(dc, &mut metrics);
            metrics.tmHeight.max(0)
        } else {
            0
        };
        let available = scope_text_rect(row_rect, row, symbol_width, dpi);
        let mut measured = RECT::default();
        draw_text(
            dc,
            &row.label,
            &mut measured,
            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(dc, previous);
        (measured.right - measured.left) > (available.right - available.left)
    }
}

/// Paints one row of the scopes pane like a rail entry: an accent bar when
/// selected, indented rows moved right, and an accent dot on a marked one (a
/// space with its own look). A row's kind glyph sits before its label, in the
/// same color.
pub(super) unsafe fn on_draw_scope(window: HWND, item: &DRAWITEMSTRUCT) {
    // SAFETY: `item.hDC` is a live DC owned by the list box during
    // WM_DRAWITEM; the borrowed data is cloned out before any GDI call.
    unsafe {
        let Some((colors, body, accent, font, glyph_font, dpi, row)) =
            with_state(window, |state| {
                (
                    state.colors,
                    state.body_brush,
                    state.accent_brush,
                    state.font,
                    state.glyph_font,
                    state.dpi,
                    state.scope_rows.get(item.itemID as usize).cloned(),
                )
            })
        else {
            return;
        };
        FillRect(item.hDC, &item.rcItem, body);
        let Some(row) = row else {
            return;
        };
        let selected = item.itemState.0 & ODS_SELECTED.0 != 0;
        let text = if selected {
            colors.text
        } else {
            colors.secondary_text
        };
        if selected {
            let bar = RECT {
                left: item.rcItem.left,
                right: item.rcItem.left + scaled(3, dpi),
                ..item.rcItem
            };
            FillRect(item.hDC, &bar, accent);
        }
        SetBkMode(item.hDC, TRANSPARENT);
        let previous = SelectObject(item.hDC, HGDIOBJ(font.0));
        let left = item.rcItem.left
            + scaled(12, dpi)
            + if row.indent {
                scaled(SCOPE_INDENT, dpi)
            } else {
                0
            };
        // A space's own icon takes the place of its kind's symbol.
        let side = scaled(SCOPE_ICON_SIDE, dpi);
        let icon = match row.icon.as_ref() {
            Some(ScopeIcon::Glyph(glyph)) => with_state(window, |state| {
                state
                    .glyphs
                    .icon(&glyph.key, side, text, || Some(glyph.clone()))
            })
            .flatten(),
            Some(ScopeIcon::Image(icon)) => Some(icon.clone()),
            None => None,
        };
        let glyph = row
            .glyph
            .filter(|_| icon.is_none() && !glyph_font.is_invalid())
            .and_then(|glyph| u16::try_from(u32::from(glyph)).ok());
        let mut symbol_width = 0;
        if let Some(icon) = &icon {
            let top = item.rcItem.top + (item.rcItem.bottom - item.rcItem.top - side) / 2;
            let square = RECT {
                left,
                top,
                right: left + side,
                bottom: top + side,
            };
            blit_icon(item.hDC, icon, square, 255);
            symbol_width = side;
        } else if let Some(glyph) = glyph {
            let mut metrics = TEXTMETRICW::default();
            let _ = GetTextMetricsW(item.hDC, &mut metrics);
            let side = metrics.tmHeight.max(0);
            if side > 0 {
                let top = item.rcItem.top + (item.rcItem.bottom - item.rcItem.top - side) / 2;
                let square = RECT {
                    left,
                    top,
                    right: left + side,
                    bottom: top + side,
                };
                crate::win32::system::draw_glyph(item.hDC, glyph_font, glyph, square, text);
                symbol_width = side;
            }
        }
        SetTextColor(item.hDC, colorref(text));
        if row.marked {
            let radius = scaled(MARK_RADIUS, dpi);
            let right = item.rcItem.right - scaled(12, dpi);
            let (cx, cy) = (right - radius, (item.rcItem.top + item.rcItem.bottom) / 2);
            let previous_brush = SelectObject(item.hDC, HGDIOBJ(accent.0));
            let previous_pen = SelectObject(item.hDC, GetStockObject(NULL_PEN));
            let _ = Ellipse(item.hDC, cx - radius, cy - radius, cx + radius, cy + radius);
            SelectObject(item.hDC, previous_pen);
            SelectObject(item.hDC, previous_brush);
        }
        let mut rect = scope_text_rect(item.rcItem, &row, symbol_width, dpi);
        draw_text(
            item.hDC,
            &row.label,
            &mut rect,
            DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(item.hDC, previous);
    }
}

/// Segoe Fluent Icons / Segoe MDL2 Assets "ChevronDown" and "ChevronRight":
/// a rail group's caret, open and collapsed.
const GLYPH_CHEVRON_DOWN: u16 = 0xE70D;
const GLYPH_CHEVRON_RIGHT: u16 = 0xE76C;
/// The width a group title keeps for its caret, at 96 DPI.
const CARET_WIDTH: i32 = 16;

/// Paints one row of the navigation rail: group titles in secondary text,
/// entries in normal text, and an accent bar on the selected entry.
pub(super) unsafe fn on_draw_item(window: HWND, item: &DRAWITEMSTRUCT) {
    // SAFETY: `item.hDC` is a live DC owned by the list box during
    // WM_DRAWITEM; the borrowed data is cloned out before any GDI call.
    unsafe {
        let Some((colors, body, accent, font, strong, glyphs, dpi, row)) =
            with_state(window, |state| {
                Some((
                    state.colors,
                    state.body_brush,
                    state.accent_brush,
                    state.font,
                    state.strong_font,
                    state.glyph_font,
                    state.dpi,
                    if item.CtlID as usize == ID_RESULTS {
                        state.search.as_ref()?.row(item.itemID as usize)
                    } else {
                        state.nav_rows.get(item.itemID as usize).cloned()
                    },
                ))
            })
            .flatten()
        else {
            return;
        };
        FillRect(item.hDC, &item.rcItem, body);
        let Some(row) = row else {
            return;
        };
        let selected = item.itemState.0 & ODS_SELECTED.0 != 0;
        // A group title is semibold in the primary text color, and the
        // pages under it are indented, so it reads as a section header
        // rather than one more page.
        let (text, row_font, indent) = match &row {
            NavRow::Title { .. } => (colors.text, strong, 0),
            NavRow::Entry { nested, .. } => (
                if selected {
                    colors.text
                } else {
                    colors.secondary_text
                },
                font,
                if *nested { scaled(12, dpi) } else { 0 },
            ),
        };
        let inset = scaled(12, dpi);
        if selected && row.is_entry() {
            let bar = RECT {
                left: item.rcItem.left,
                right: item.rcItem.left + scaled(3, dpi),
                ..item.rcItem
            };
            FillRect(item.hDC, &bar, accent);
        }
        SetBkMode(item.hDC, TRANSPARENT);
        SetTextColor(item.hDC, colorref(text));
        let previous = SelectObject(item.hDC, HGDIOBJ(row_font.0));
        let mut rect = item.rcItem;
        rect.left += inset + indent;
        rect.right -= inset;
        // A group title ends in its caret: down while open, right while
        // collapsed, as Windows 11's own navigation draws them.
        if let NavRow::Title { collapsed, .. } = &row {
            let caret = RECT {
                left: rect.right - scaled(CARET_WIDTH, dpi),
                ..rect
            };
            let glyph = if *collapsed {
                GLYPH_CHEVRON_RIGHT
            } else {
                GLYPH_CHEVRON_DOWN
            };
            crate::win32::system::draw_glyph(item.hDC, glyphs, glyph, caret, colors.secondary_text);
            rect.right = caret.left;
        }
        draw_text(
            item.hDC,
            row.label(),
            &mut rect,
            DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(item.hDC, previous);
    }
}

pub(super) unsafe fn on_paint(window: HWND) {
    // SAFETY: standard BeginPaint/EndPaint on our own window.
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(window, &mut ps);
        if let Some((top, brush, dividers, divider)) = with_state(window, |state| {
            (
                state.command_bar_top,
                state.command_bar_brush,
                state.dividers.clone(),
                state.colors.divider,
            )
        }) {
            let mut client = RECT::default();
            let _ = GetClientRect(window, &mut client);
            // Windows 11 dialogs put their buttons on a slightly darker
            // command bar.
            let bar = RECT { top, ..client };
            FillRect(dc, &bar, brush);
            // Hairlines separate the rail panes from each other and from the
            // page.
            if !dividers.is_empty() {
                let line_brush = CreateSolidBrush(colorref(divider));
                for (x, top, bottom) in dividers {
                    let line = RECT {
                        left: x,
                        top,
                        right: x + 1,
                        bottom,
                    };
                    FillRect(dc, &line, line_brush);
                }
                let _ = DeleteObject(HGDIOBJ(line_brush.0));
            }
        }
        let _ = EndPaint(window, &ps);
    }
}

/// Fills `window`'s client area with the settings body color. `settings`
/// is the settings window (the window itself or a page's parent).
pub(super) unsafe fn erase_body(settings: HWND, window: HWND, dc: HDC) -> bool {
    // SAFETY: `dc` is the erase DC for `window`, a live window of ours.
    unsafe {
        let Some(brush) = with_state(settings, |state| state.body_brush) else {
            return false;
        };
        let mut client = RECT::default();
        let _ = GetClientRect(window, &mut client);
        FillRect(dc, &client, brush);
        true
    }
}

/// Paints the header action button (a space's "Delete space") as an owner-draw
/// control: plain, so a destructive action does not draw the eye, with a red
/// wash while it is pressed.
pub(super) unsafe fn on_draw_header_button(window: HWND, item: &DRAWITEMSTRUCT) {
    // SAFETY: `item.hDC` is a live DC owned by the button during WM_DRAWITEM;
    // the borrowed state is copied out before any GDI call.
    unsafe {
        let Some((colors, body, font, dpi)) = with_state(window, |state| {
            (state.colors, state.body_brush, state.font, state.dpi)
        }) else {
            return;
        };
        let disabled = item.itemState.0 & ODS_DISABLED.0 != 0;
        let pressed = item.itemState.0 & ODS_SELECTED.0 != 0;
        // The wash is over the card, so it reads as a shade of red in both
        // light and dark mode.
        let amount = if pressed { 0.40 } else { 0.0 };
        let fill = blend(colors.card, DELETE_RED, amount);
        // The edge of the dark visual style's own push buttons.
        let edge = blend(colors.body, colors.text, 0.5);
        let brush = CreateSolidBrush(colorref(fill));
        let pen = CreatePen(PS_SOLID, 1, colorref(edge));
        let old_pen = SelectObject(item.hDC, HGDIOBJ(pen.0));
        let old_brush = SelectObject(item.hDC, HGDIOBJ(brush.0));
        let radius = scaled(6, dpi);
        FillRect(item.hDC, &item.rcItem, body);
        let _ = RoundRect(
            item.hDC,
            item.rcItem.left,
            item.rcItem.top,
            item.rcItem.right,
            item.rcItem.bottom,
            radius,
            radius,
        );
        SelectObject(item.hDC, old_brush);
        SelectObject(item.hDC, old_pen);
        let _ = DeleteObject(HGDIOBJ(brush.0));
        let _ = DeleteObject(HGDIOBJ(pen.0));

        let label = window_text(item.hwndItem);
        SetBkMode(item.hDC, TRANSPARENT);
        let text = if disabled {
            colors.disabled_text
        } else {
            colors.text
        };
        SetTextColor(item.hDC, colorref(text));
        let previous = SelectObject(item.hDC, HGDIOBJ(font.0));
        let mut rect = item.rcItem;
        draw_text(
            item.hDC,
            &label,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(item.hDC, previous);
        if item.itemState.0 & ODS_FOCUS.0 != 0 {
            let inset = scaled(3, dpi);
            let focus = RECT {
                left: item.rcItem.left + inset,
                top: item.rcItem.top + inset,
                right: item.rcItem.right - inset,
                bottom: item.rcItem.bottom - inset,
            };
            let _ = DrawFocusRect(item.hDC, &focus);
        }
    }
}
/// Paints a color field's control: the color as a rounded box with an
/// eyedropper glyph. It replaces the old flat swatch and "Choose…" button, so
/// clicking the swatch itself opens the picker.
pub(super) unsafe fn on_draw_swatch(window: HWND, item: &DRAWITEMSTRUCT) {
    // SAFETY: `item.hDC` is a live DC owned by the button during WM_DRAWITEM;
    // the borrowed state is copied out before any GDI call.
    unsafe {
        let id = item.CtlID as usize;
        if id < CONTROL_BASE {
            return;
        }
        let index = (id - CONTROL_BASE) / 4;
        let Some((color, colors, background, dpi, glyph_font)) = with_state(window, |state| {
            let (field, _) = state.fields.get(index)?;
            let color = match &field.kind {
                FieldKind::Color { color } => *color,
                _ => return None,
            };
            Some((
                color,
                state.colors,
                state.field_background(index).1,
                state.dpi,
                state.glyph_font,
            ))
        })
        .flatten() else {
            return;
        };
        let disabled = item.itemState.0 & ODS_DISABLED.0 != 0;
        // The button is rectangular; clear it to the field's background so the
        // rounded fill's corners do not show the control's default background.
        FillRect(item.hDC, &item.rcItem, background);
        let rect = Rect::new(
            item.rcItem.left,
            item.rcItem.top,
            item.rcItem.right - item.rcItem.left,
            item.rcItem.bottom - item.rcItem.top,
        );
        let fill = if disabled {
            blend(color, colors.body, 0.5)
        } else {
            color
        };
        crate::win32::color_picker::draw_color_box(
            item.hDC,
            rect,
            fill,
            scaled(SWATCH_RADIUS, dpi),
            colors.divider,
        );
        let ink = if disabled {
            colors.disabled_text
        } else if fill.luminance() < 0.5 {
            Color::rgb(255, 255, 255)
        } else {
            Color::rgb(0, 0, 0)
        };
        crate::win32::system::draw_glyph(item.hDC, glyph_font, GLYPH_EYEDROPPER, item.rcItem, ink);
        if item.itemState.0 & ODS_FOCUS.0 != 0 {
            let inset = scaled(2, dpi);
            let focus = RECT {
                left: item.rcItem.left + inset,
                top: item.rcItem.top + inset,
                right: item.rcItem.right - inset,
                bottom: item.rcItem.bottom - inset,
            };
            let _ = DrawFocusRect(item.hDC, &focus);
        }
    }
}

/// Draws `icon`, premultiplied BGRA, scaled into `at`, at `opacity` (255 is
/// opaque).
/// https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-alphablend
pub(super) unsafe fn blit_icon(dc: HDC, icon: &crate::render::Icon, at: RECT, opacity: u8) {
    let Some(bitmap) = crate::win32::drag_image::dib(icon, true) else {
        return;
    };
    // SAFETY: the source DC and the DIB are made and deleted here, with the
    // DC's old bitmap put back first.
    unsafe {
        let source = CreateCompatibleDC(Some(dc));
        let previous = SelectObject(source, HGDIOBJ(bitmap.0));
        let blend_function = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: opacity,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = AlphaBlend(
            dc,
            at.left,
            at.top,
            at.right - at.left,
            at.bottom - at.top,
            source,
            0,
            0,
            icon.width() as i32,
            icon.height() as i32,
            blend_function,
        );
        SelectObject(source, previous);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(source);
    }
}

/// Mixes `amount` of `over` into `base` (0 = base, 1 = over).
pub(super) fn blend(base: Color, over: Color, amount: f32) -> Color {
    let mix = |a: u8, b: u8| (a as f32 * (1.0 - amount) + b as f32 * amount).round() as u8;
    Color::rgb(
        mix(base.r, over.r),
        mix(base.g, over.g),
        mix(base.b, over.b),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(indent: bool, marked: bool) -> SettingsScope {
        SettingsScope {
            label: "Space".into(),
            indent,
            marked,
            glyph: None,
            icon: None,
        }
    }

    #[test]
    fn scope_text_rect_leaves_room_for_indent_symbol_and_mark() {
        let row = RECT {
            left: 0,
            top: 0,
            right: 176,
            bottom: 30,
        };
        let plain = scope_text_rect(row, &scope(false, false), 0, 96);
        assert_eq!((plain.left, plain.right), (12, 164));

        let indented = scope_text_rect(row, &scope(true, false), 16, 96);
        assert_eq!(
            (indented.left, indented.right),
            (12 + SCOPE_INDENT + 16 + SCOPE_GLYPH_GAP, 164)
        );

        let marked = scope_text_rect(row, &scope(true, true), 16, 96);
        assert_eq!(marked.left, indented.left);
        assert_eq!(marked.right, 164 - 3 * MARK_RADIUS);
    }

    #[test]
    fn scope_text_rect_scales_with_dpi() {
        let row = RECT {
            left: 0,
            top: 0,
            right: 264,
            bottom: 45,
        };
        let scaled_rect = scope_text_rect(row, &scope(true, true), 24, 144);
        assert_eq!(scaled_rect.left, 18 + 24 + 24 + 12);
        assert_eq!(scaled_rect.right, 264 - 18 - 18);
    }
}
