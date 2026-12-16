//! Details column headers, group headers, and the status bar.

use plinth_core::TabOrientation;
use plinth_core::theme::{Color, ControlStyle, EditColors, content_well_insets};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_HIT_TEST_METRICS, DWRITE_MEASURING_MODE_NATURAL,
};
use windows_numerics::Vector2;

use crate::render::scene::{FilterBarVisual, StatusBar, TabStripVisual};

use super::edit::{draw_edit_text, horizontal_scroll, utf16_index};
use super::frame::{draw_bevel_3d, fill_linear_gradient};
use super::geometry::{color_f, draw_text, fill_rounded, inset, rect_f, to_rect_f};
use super::prepared::PreparedScene;
use super::privacy::draw_name;
use super::{DrawContext, Painter};

/// Segoe Fluent Icons / Segoe MDL2 Assets "ChevronUp" and "ChevronDown", the
/// sorted Details header's arrow.
const SORT_UP_GLYPH: &[u16] = &[0xE70E];
const SORT_DOWN_GLYPH: &[u16] = &[0xE70D];
/// Segoe Fluent Icons / Segoe MDL2 Assets "Search" and "Cancel" for the
/// inline filter bar.
const SEARCH_GLYPH: &[u16] = &[0xE721];
const CLEAR_GLYPH: &[u16] = &[0xE711];
const CLEAR_FALLBACK: &[u16] = &[0x00D7];
/// UTF-16 "Filter…" pre-encoded at compile time for zero per-paint allocs.
const FILTER_PLACEHOLDER: &[u16] = &[
    b'F' as u16,
    b'i' as u16,
    b'l' as u16,
    b't' as u16,
    b'e' as u16,
    b'r' as u16,
    0x2026,
];
/// The dragged header's insertion mark, as a share of the header's height, so
/// it scales with the display.
const DROP_MARK_WIDTH_RATIO: f32 = 0.08;

impl Painter {
    /// Draws the Details header row at `top`: each column's label, Explorer's
    /// sort arrow on the sorted column, and a rule along its bottom.
    pub(super) unsafe fn draw_details_header(
        &self,
        ctx: DrawContext,
        prepared: &PreparedScene,
        content_left: f32,
        content_right: f32,
        top: f32,
    ) {
        let Some(details) = prepared.scene.details.as_ref() else {
            return;
        };
        let DrawContext {
            text,
            target,
            brush,
            ..
        } = ctx;
        let scene = &prepared.scene;
        let height = details.header_height as f32;
        let pad = details.cell_pad as f32;
        let bottom = top + height;
        let hdr_rect = if let Some(w) =
            content_well_insets(scene.style.frame_style, scene.content_well.is_some())
        {
            rect_f(
                content_left + w.inner_x() as f32,
                top + w.inner_y() as f32,
                content_right - w.inner_x() as f32,
                bottom,
            )
        } else {
            rect_f(content_left, top, content_right, bottom)
        };
        if hdr_rect.right <= hdr_rect.left || hdr_rect.bottom <= hdr_rect.top {
            return;
        }
        // SAFETY: caller is inside BeginDraw/EndDraw.
        unsafe {
            let control = scene.style.control_style;
            if control == ControlStyle::Classic {
                target.PushAxisAlignedClip(&hdr_rect, D2D1_ANTIALIAS_MODE_ALIASED);
                brush.SetColor(&color_f(scene.tint.with_alpha(255)));
                target.FillRectangle(&hdr_rect, brush);
                for column in &details.columns {
                    let col_left = (content_left + column.rect.x as f32).max(hdr_rect.left);
                    let col_right = (content_left + column.rect.right() as f32).min(hdr_rect.right);
                    if col_right > col_left {
                        draw_bevel_3d(
                            target,
                            brush,
                            rect_f(col_left, hdr_rect.top, col_right, bottom),
                            false,
                        );
                    }
                }
                target.PopAxisAlignedClip();
            } else if control == ControlStyle::Aero {
                fill_linear_gradient(
                    target,
                    brush,
                    Vector2::new(hdr_rect.left, hdr_rect.top),
                    Vector2::new(hdr_rect.left, bottom),
                    &[
                        (0.0, Color::rgba(255, 255, 255, 110)),
                        (1.0, Color::rgba(215, 236, 255, 65)),
                    ],
                    hdr_rect,
                );
                brush.SetColor(&color_f(Color::rgba(0x48, 0x78, 0xA8, 85)));
                for column in details
                    .columns
                    .iter()
                    .take(details.columns.len().saturating_sub(1))
                {
                    let x = content_left + column.rect.right() as f32 - 0.5;
                    if x > hdr_rect.left && x < hdr_rect.right {
                        target.DrawLine(
                            Vector2::new(x, hdr_rect.top + 2.0),
                            Vector2::new(x, bottom - 2.0),
                            brush,
                            1.0,
                            None,
                        );
                    }
                }
                brush.SetColor(&color_f(Color::rgba(0x48, 0x78, 0xA8, 110)));
                target.DrawLine(
                    Vector2::new(hdr_rect.left, bottom - 0.5),
                    Vector2::new(hdr_rect.right, bottom - 0.5),
                    brush,
                    1.0,
                    None,
                );
            } else {
                brush.SetColor(&color_f(scene.item_text.fade(80)));
                target.DrawLine(
                    Vector2::new(hdr_rect.left, bottom - 0.5),
                    Vector2::new(hdr_rect.right, bottom - 0.5),
                    brush,
                    1.0,
                    None,
                );
            }
            // The labels stop where the columns do, as the rows below them.
            let (left, right) = details.visible;
            let vis_left = (content_left + left as f32).max(hdr_rect.left);
            let vis_right = (content_left + right as f32)
                .min(hdr_rect.right)
                .max(vis_left);
            target.PushAxisAlignedClip(
                &rect_f(vis_left, hdr_rect.top, vis_right, bottom),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
            for (index, (column, label)) in details.columns.iter().zip(&prepared.header).enumerate()
            {
                let mut right = content_left + column.rect.right() as f32 - pad;
                if let Some((_, up)) = details.sorted.filter(|(sorted, _)| *sorted == index)
                    && let Some(format) = &text.glyph_format
                {
                    let glyph_width = (bottom - hdr_rect.top) * 0.6;
                    brush.SetColor(&color_f(scene.item_text.fade(200)));
                    target.DrawText(
                        if up { SORT_UP_GLYPH } else { SORT_DOWN_GLYPH },
                        format,
                        &rect_f(right - glyph_width, hdr_rect.top, right, bottom),
                        brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                    right -= glyph_width;
                }
                draw_text(
                    target,
                    brush,
                    label,
                    &text.details_format,
                    rect_f(
                        content_left + column.rect.x as f32 + pad,
                        hdr_rect.top,
                        right,
                        bottom,
                    ),
                    scene.item_text.fade(190),
                    scene.text_shadow,
                );
            }
            target.PopAxisAlignedClip();
            if let Some(mark) = details.drop_mark {
                let mark = content_left + mark as f32;
                brush.SetColor(&color_f(scene.item_text));
                target.DrawLine(
                    Vector2::new(mark, hdr_rect.top),
                    Vector2::new(mark, bottom),
                    brush,
                    (height * DROP_MARK_WIDTH_RATIO).round().max(1.0),
                    None,
                );
            }
        }
    }

    /// Draws each group's header row: a chevron, its name and count, and a rule
    /// along its bottom to the edge.
    pub(super) unsafe fn draw_group_headers(
        &self,
        ctx: DrawContext,
        prepared: &PreparedScene,
        content_right: f32,
    ) {
        let DrawContext {
            text,
            target,
            brush,
            ..
        } = ctx;
        let scene = &prepared.scene;
        for (header, label) in scene.group_headers.iter().zip(&prepared.group_labels) {
            let rect = to_rect_f(header.rect);
            let glyph_width = (rect.bottom - rect.top) * 0.8;
            // SAFETY: caller is inside BeginDraw/EndDraw.
            unsafe {
                if let Some(format) = &text.glyph_format {
                    brush.SetColor(&color_f(scene.item_text.fade(200)));
                    target.DrawText(
                        if header.folded {
                            SORT_DOWN_GLYPH
                        } else {
                            SORT_UP_GLYPH
                        },
                        format,
                        &rect_f(rect.left, rect.top, rect.left + glyph_width, rect.bottom),
                        brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
                draw_name(
                    ctx,
                    scene.masked.names,
                    label,
                    &text.details_format,
                    rect_f(rect.left + glyph_width, rect.top, rect.right, rect.bottom),
                    scene.item_text,
                    scene.text_shadow,
                );
                brush.SetColor(&color_f(scene.item_text.fade(80)));
                target.DrawLine(
                    Vector2::new(rect.left, rect.bottom - 0.5),
                    Vector2::new(content_right, rect.bottom - 0.5),
                    brush,
                    1.0,
                    None,
                );
            }
        }
    }

    /// Draws the per-space tab strip using the space's palette and pre-encoded
    /// labels (zero paint-path allocations).
    pub(super) unsafe fn draw_tab_strip(
        &self,
        ctx: DrawContext,
        prepared: &PreparedScene,
        strip: &TabStripVisual,
    ) {
        let DrawContext {
            text,
            target,
            brush,
            ..
        } = ctx;
        let scene = &prepared.scene;
        let strip_rect = to_rect_f(strip.rect);
        // SAFETY: caller is inside BeginDraw/EndDraw.
        unsafe {
            brush.SetColor(&color_f(scene.item_text.fade(10)));
            target.FillRectangle(&strip_rect, brush);
            let (p0, p1) = match strip.orientation {
                TabOrientation::Top => (
                    Vector2::new(strip_rect.left, strip_rect.bottom - 0.5),
                    Vector2::new(strip_rect.right, strip_rect.bottom - 0.5),
                ),
                TabOrientation::Bottom => (
                    Vector2::new(strip_rect.left, strip_rect.top + 0.5),
                    Vector2::new(strip_rect.right, strip_rect.top + 0.5),
                ),
                TabOrientation::Left => (
                    Vector2::new(strip_rect.right - 0.5, strip_rect.top),
                    Vector2::new(strip_rect.right - 0.5, strip_rect.bottom),
                ),
                TabOrientation::Right => (
                    Vector2::new(strip_rect.left + 0.5, strip_rect.top),
                    Vector2::new(strip_rect.left + 0.5, strip_rect.bottom),
                ),
            };
            brush.SetColor(&color_f(scene.item_text.fade(60)));
            target.DrawLine(p0, p1, brush, 1.0, None);

            for (tab, label) in strip.tabs.iter().zip(&prepared.tab_labels) {
                let button = inset(to_rect_f(tab.rect), 2.0);
                if button.right <= button.left || button.bottom <= button.top {
                    continue;
                }
                let control = scene.style.control_style;
                let radius = match control {
                    ControlStyle::Classic | ControlStyle::Flat => 0.0,
                    ControlStyle::Aero | ControlStyle::Luna => 2.5,
                    ControlStyle::Fluent => 4.0,
                };
                if control == ControlStyle::Classic {
                    brush.SetColor(&color_f(if tab.active || tab.hovered {
                        scene.hover_fill
                    } else {
                        scene.tint.with_alpha(255)
                    }));
                    target.FillRectangle(&button, brush);
                    draw_bevel_3d(target, brush, button, tab.active);
                } else if tab.active || tab.hovered {
                    let fill = if tab.active {
                        scene.selected_fill
                    } else {
                        scene.hover_fill
                    };
                    fill_rounded(target, brush, button, radius, fill);
                }
                if tab.active && control != ControlStyle::Classic {
                    let bar = match strip.orientation {
                        TabOrientation::Top | TabOrientation::Bottom => {
                            let y = if strip.orientation == TabOrientation::Top {
                                button.bottom - 2.0
                            } else {
                                button.top
                            };
                            rect_f(button.left + 4.0, y, button.right - 4.0, y + 2.0)
                        }
                        TabOrientation::Left | TabOrientation::Right => {
                            let x = if strip.orientation == TabOrientation::Left {
                                button.right - 2.0
                            } else {
                                button.left
                            };
                            rect_f(x, button.top + 4.0, x + 2.0, button.bottom - 4.0)
                        }
                    };
                    fill_rounded(target, brush, bar, 1.0, scene.check_fill);
                }
                let pad_x = ((button.bottom - button.top) * 0.28).clamp(4.0, 10.0);
                let text_box = rect_f(
                    button.left + pad_x,
                    button.top,
                    (button.right - pad_x).max(button.left + pad_x + 1.0),
                    button.bottom,
                );
                let color = if tab.active {
                    scene.item_text
                } else if tab.hovered {
                    scene.item_text.fade(220)
                } else {
                    scene.item_text.fade(175)
                };
                draw_name(
                    ctx,
                    scene.masked.titles,
                    label,
                    &text.details_format,
                    text_box,
                    color,
                    scene.text_shadow,
                );
            }
        }
    }

    /// Draws Explorer's status bar: the counts on the left and the view
    /// buttons on the right, with the space's current view marked.
    pub(super) unsafe fn draw_status(
        &self,
        ctx: DrawContext,
        prepared: &PreparedScene,
        status: &StatusBar,
    ) {
        let DrawContext {
            text,
            target,
            brush,
            ..
        } = ctx;
        let scene = &prepared.scene;
        let rect = to_rect_f(status.rect);
        let height = rect.bottom - rect.top;
        let pad = (height * 0.25).round();
        let text_right = status
            .buttons
            .first()
            .map_or(rect.right - pad, |button| button.rect.x as f32 - pad);
        // SAFETY: caller is inside BeginDraw/EndDraw.
        unsafe {
            let control = scene.style.control_style;
            if control == ControlStyle::Classic {
                brush.SetColor(&color_f(scene.tint.with_alpha(255)));
                target.FillRectangle(&rect, brush);
                draw_bevel_3d(
                    target,
                    brush,
                    rect_f(
                        rect.left + 4.0,
                        rect.top + 2.0,
                        (text_right - 2.0).max(rect.left + 4.0),
                        (rect.bottom - 4.0).max(rect.top + 2.0),
                    ),
                    true,
                );
            } else if control == ControlStyle::Aero {
                fill_linear_gradient(
                    target,
                    brush,
                    Vector2::new(rect.left, rect.top),
                    Vector2::new(rect.left, rect.bottom),
                    &[
                        (0.0, Color::rgba(255, 255, 255, 70)),
                        (1.0, Color::rgba(205, 232, 255, 85)),
                    ],
                    rect,
                );
                brush.SetColor(&color_f(scene.item_text.fade(60)));
                target.DrawLine(
                    Vector2::new(rect.left, rect.top + 0.5),
                    Vector2::new(rect.right, rect.top + 0.5),
                    brush,
                    1.0,
                    None,
                );
                brush.SetColor(&color_f(Color::rgba(255, 255, 255, 145)));
                target.DrawLine(
                    Vector2::new(rect.left, rect.top + 1.5),
                    Vector2::new(rect.right, rect.top + 1.5),
                    brush,
                    1.0,
                    None,
                );
            } else {
                brush.SetColor(&color_f(scene.item_text.fade(60)));
                target.DrawLine(
                    Vector2::new(rect.left, rect.top + 0.5),
                    Vector2::new(rect.right, rect.top + 0.5),
                    brush,
                    1.0,
                    None,
                );
            }
            let text_box = if control == ControlStyle::Classic {
                rect_f(
                    rect.left + pad + 4.0,
                    rect.top + 2.0,
                    (text_right - 4.0).max(rect.left + pad + 4.0),
                    (rect.bottom - 4.0).max(rect.top + 2.0),
                )
            } else {
                rect_f(rect.left + pad, rect.top, text_right, rect.bottom)
            };
            draw_text(
                target,
                brush,
                &prepared.status_segments,
                &text.details_format,
                text_box,
                scene.item_text.fade(200),
                scene.text_shadow,
            );
            for button in &status.buttons {
                let button_rect = to_rect_f(button.rect);
                if control == ControlStyle::Classic {
                    if button.checked || button.hovered {
                        draw_bevel_3d(target, brush, button_rect, button.checked);
                    }
                } else if button.checked || button.hovered {
                    let radius = match control {
                        ControlStyle::Flat => 0.0,
                        ControlStyle::Aero | ControlStyle::Luna => 2.0,
                        ControlStyle::Fluent => (button_rect.bottom - button_rect.top) * 0.2,
                        ControlStyle::Classic => 0.0,
                    };
                    fill_rounded(
                        target,
                        brush,
                        button_rect,
                        radius,
                        if button.hovered {
                            scene.hover_fill
                        } else {
                            scene.selected_fill
                        },
                    );
                }
                if let Some(format) = &text.glyph_format {
                    brush.SetColor(&color_f(scene.item_text.fade(if button.checked {
                        255
                    } else {
                        200
                    })));
                    target.DrawText(
                        button.glyph,
                        format,
                        &button_rect,
                        brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }
        }
    }

    /// Draws the inline search/filter bar inside the title bar with zero
    /// per-paint heap allocations (D33).
    pub(super) unsafe fn draw_filter_bar(
        &self,
        ctx: DrawContext,
        prepared: &PreparedScene,
        bar: &FilterBarVisual,
    ) {
        let DrawContext {
            graphics,
            text,
            target,
            brush,
        } = ctx;
        let scene = &prepared.scene;
        let rect = to_rect_f(bar.rect);
        let clear_rect = to_rect_f(bar.clear_rect);
        let height = (rect.bottom - rect.top).max(1.0);
        let control = scene.style.control_style;
        let radius = match control {
            ControlStyle::Classic | ControlStyle::Flat => 0.0,
            ControlStyle::Aero | ControlStyle::Luna => 2.0,
            ControlStyle::Fluent => (height * 0.22).round().max(2.0),
        };
        let bg = if bar.focused {
            scene.edit.fill
        } else {
            scene.edit.fill.fade(210)
        };
        let border = if bar.focused {
            scene.check_fill
        } else {
            scene.item_text.fade(80)
        };
        let text_color = if bar.focused {
            scene.edit.text
        } else {
            scene.item_text
        };

        // SAFETY: caller is inside BeginDraw/EndDraw.
        unsafe {
            fill_rounded(target, brush, rect, radius, bg);
            if control == ControlStyle::Classic {
                draw_bevel_3d(target, brush, rect, true);
            } else {
                let stroke = if bar.focused { 1.5 } else { 1.0 };
                brush.SetColor(&color_f(border));
                target.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: inset(rect, stroke * 0.5),
                        radiusX: (radius - stroke * 0.5).max(0.0),
                        radiusY: (radius - stroke * 0.5).max(0.0),
                    },
                    brush,
                    stroke,
                    None,
                );
            }

            let icon_rect = rect_f(rect.left, rect.top, rect.left + height, rect.bottom);
            if let Some(format) = &text.glyph_format {
                brush.SetColor(&color_f(text_color.fade(180)));
                target.DrawText(
                    SEARCH_GLYPH,
                    format,
                    &icon_rect,
                    brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }

            if bar.clear_hovered {
                fill_rounded(
                    target,
                    brush,
                    inset(clear_rect, 2.0),
                    (radius * 0.7).max(1.0),
                    scene.hover_fill,
                );
            }
            let clear_alpha = if bar.clear_hovered { 255 } else { 180 };
            brush.SetColor(&color_f(text_color.fade(clear_alpha)));
            if let Some(format) = &text.glyph_format {
                target.DrawText(
                    CLEAR_GLYPH,
                    format,
                    &clear_rect,
                    brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            } else {
                draw_text(
                    target,
                    brush,
                    CLEAR_FALLBACK,
                    &text.details_format,
                    clear_rect,
                    text_color.fade(clear_alpha),
                    None,
                );
            }

            let text_left = rect.left + height;
            let text_right = (clear_rect.left - 2.0).max(text_left + 1.0);
            let text_rect = rect_f(text_left, rect.top + 1.0, text_right, rect.bottom - 1.0);
            target.PushAxisAlignedClip(&text_rect, D2D1_ANTIALIAS_MODE_ALIASED);

            let text_utf16 = prepared.filter_text.as_deref().unwrap_or(&[]);
            let box_w = (text_rect.right - text_rect.left).max(1.0);
            let box_h = (text_rect.bottom - text_rect.top).max(1.0);
            if text_utf16.is_empty() {
                draw_text(
                    target,
                    brush,
                    FILTER_PLACEHOLDER,
                    &text.details_format,
                    text_rect,
                    text_color.fade(140),
                    None,
                );
                if bar.focused && scene.caret_visible {
                    let caret_pad = (box_h * 0.2).round();
                    brush.SetColor(&color_f(text_color));
                    target.FillRectangle(
                        &rect_f(
                            text_rect.left,
                            text_rect.top + caret_pad,
                            text_rect.left + 1.0,
                            text_rect.bottom - caret_pad,
                        ),
                        brush,
                    );
                }
            } else if let Ok(layout) =
                graphics
                    .dwrite
                    .CreateTextLayout(text_utf16, &text.details_format, 10_000.0, box_h)
            {
                let mut hit = DWRITE_HIT_TEST_METRICS::default();
                let caret16 = utf16_index(bar.text.text(), bar.text.caret());
                let (mut cx, mut cy) = (0.0f32, 0.0f32);
                let _ = layout.HitTestTextPosition(caret16, false, &mut cx, &mut cy, &mut hit);
                let scroll_x = horizontal_scroll(cx, box_w);
                let origin_x = text_rect.left - scroll_x;
                let draw_rect = rect_f(
                    origin_x,
                    text_rect.top,
                    origin_x + 10_000.0,
                    text_rect.bottom,
                );

                let sel_range = if bar.focused {
                    let (start, end) = bar.text.selection();
                    let start16 = utf16_index(bar.text.text(), start);
                    let end16 = utf16_index(bar.text.text(), end);
                    if start16 != end16 {
                        let (mut x0, mut x1, mut top_y) = (0.0f32, 0.0f32, 0.0f32);
                        let _ = layout
                            .HitTestTextPosition(start16, false, &mut x0, &mut top_y, &mut hit);
                        let _ =
                            layout.HitTestTextPosition(end16, false, &mut x1, &mut top_y, &mut hit);
                        brush.SetColor(&color_f(scene.edit.selection));
                        target.FillRectangle(
                            &rect_f(
                                origin_x + x0,
                                text_rect.top + top_y,
                                origin_x + x1,
                                text_rect.top + top_y + hit.height.max(1.0),
                            ),
                            brush,
                        );
                    }
                    (start16, end16)
                } else {
                    (0, 0)
                };

                let colors = EditColors {
                    text: text_color,
                    ..scene.edit
                };
                draw_edit_text(
                    target, &layout, text_utf16, draw_rect, brush, colors, sel_range,
                );

                if bar.focused && scene.caret_visible {
                    brush.SetColor(&color_f(text_color));
                    target.FillRectangle(
                        &rect_f(
                            origin_x + cx,
                            text_rect.top + cy,
                            origin_x + cx + 1.0,
                            text_rect.top + cy + hit.height.max(1.0),
                        ),
                        brush,
                    );
                }
            } else {
                draw_text(
                    target,
                    brush,
                    text_utf16,
                    &text.details_format,
                    text_rect,
                    text_color,
                    None,
                );
            }
            target.PopAxisAlignedClip();
        }
    }
}
