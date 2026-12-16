//! Scroll bar painting across all `ScrollBarStyle` variants (`Floating`,
//! `FlatTracked`, `Aero`, `Luna`, and `Classic3D`).

use plinth_core::Rect;
use plinth_core::theme::{Color, ScrollBarShape, ScrollBarStyle, percent_to_alpha};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows_numerics::Vector2;

use super::DrawContext;
use super::frame::{draw_bevel_3d, fill_linear_gradient, fill_triangle};
use super::geometry::{color_f, fill_rounded, inset, rect_f, to_rect_f};
use crate::render::{ScrollBarVisual, SpaceScene};

const CLASSIC_FACE: Color = Color::rgb(0xC0, 0xC0, 0xC0);
const CLASSIC_FACE_HOVER: Color = Color::rgb(0xCC, 0xCC, 0xCC);
const CLASSIC_ARROW: Color = Color::rgb(0x00, 0x00, 0x00);
const LUNA_BORDER: Color = Color::rgb(0x7D, 0xA2, 0xCE);
const LUNA_BUTTON_TOP: Color = Color::rgb(0xEC, 0xF3, 0xFD);
const LUNA_BUTTON_BOTTOM: Color = Color::rgb(0xBD, 0xD3, 0xF5);
const LUNA_THUMB_HOVER: Color = Color::rgb(0xD2, 0xE2, 0xFB);
const LUNA_GRIP: Color = Color::rgb(0x5B, 0x82, 0xB8);
const LUNA_ARROW: Color = Color::rgb(0x2F, 0x4E, 0x7A);
const AERO_TRACK_TOP: Color = Color::rgba(0xF5, 0xF7, 0xFA, 210);
const AERO_THUMB_BORDER: Color = Color::rgba(0x3C, 0x7F, 0xB1, 185);
const AERO_THUMB_TOP: Color = Color::rgb(0xEC, 0xF5, 0xFF);
const AERO_THUMB_MID: Color = Color::rgb(0xC2, 0xDC, 0xF4);
const AERO_ARROW: Color = Color::rgb(0x2E, 0x44, 0x5E);
const FLAT_HOVER_BOOST: u8 = 45;
const FLAT_PRESS_BOOST: u8 = 85;

/// Draws `bar` according to its `ScrollBarStyle`.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
/// Draws all active scroll bars for `scene`, falling back to legacy thumbs when
/// tests omit `ScrollBarVisual`.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
pub(super) unsafe fn draw_scene_scroll_bars(ctx: DrawContext, scene: &SpaceScene) {
    if !scene.chrome {
        return;
    }
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        if scene.scroll_bar_v.is_some() || scene.scroll_bar_h.is_some() {
            for bar in [&scene.scroll_bar_v, &scene.scroll_bar_h]
                .into_iter()
                .flatten()
            {
                draw_scroll_bar(ctx, bar);
            }
            if let (Some(v), Some(h)) = (&scene.scroll_bar_v, &scene.scroll_bar_h)
                && v.style != ScrollBarStyle::Floating
            {
                let v_full = full_bar_rect(v);
                let h_full = full_bar_rect(h);
                let corner = rect_f(v_full.left, h_full.top, v_full.right, h_full.bottom);
                if corner.right > corner.left && corner.bottom > corner.top {
                    let fill = if v.style == ScrollBarStyle::Classic3D {
                        CLASSIC_FACE
                    } else {
                        v.track_color
                    };
                    ctx.brush.SetColor(&color_f(fill));
                    ctx.target.FillRectangle(&corner, ctx.brush);
                }
            }
        } else {
            let style = scene.scroll_thumb_style;
            for thumb in [scene.scroll_thumb, scene.scroll_thumb_x]
                .into_iter()
                .flatten()
            {
                let thumb = to_rect_f(thumb);
                let thumb_radius = if style.rounded {
                    (thumb.right - thumb.left).min(thumb.bottom - thumb.top) / 2.0
                } else {
                    0.0
                };
                fill_rounded(ctx.target, ctx.brush, thumb, thumb_radius, style.color);
            }
        }
    }
}

unsafe fn draw_scroll_bar(ctx: DrawContext, bar: &ScrollBarVisual) {
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        match bar.style {
            ScrollBarStyle::Floating => draw_floating(ctx, bar),
            ScrollBarStyle::FlatTracked => draw_flat_tracked(ctx, bar),
            ScrollBarStyle::Aero => draw_aero(ctx, bar),
            ScrollBarStyle::Luna => draw_luna(ctx, bar),
            ScrollBarStyle::Classic3D => draw_classic_3d(ctx, bar),
        }
    }
}

unsafe fn draw_floating(ctx: DrawContext, bar: &ScrollBarVisual) {
    let thumb = to_rect_f(bar.thumb);
    let radius = thumb_radius(thumb, bar.shape);
    let color = if bar.pressed_thumb {
        bar.thumb_color.fade(255)
    } else if bar.hover_thumb {
        bar.thumb_color
            .with_alpha(bar.thumb_color.a.saturating_add(40))
    } else {
        bar.thumb_color
    };
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        fill_rounded(ctx.target, ctx.brush, thumb, radius, color);
    }
}

unsafe fn draw_flat_tracked(ctx: DrawContext, bar: &ScrollBarVisual) {
    let full = full_bar_rect(bar);
    let thumb = inset(to_rect_f(bar.thumb), 1.0);
    let radius = thumb_radius(thumb, bar.shape);
    let thumb_color = adjust_flat_color(bar.thumb_color, bar.hover_thumb, bar.pressed_thumb);
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        ctx.brush.SetColor(&color_f(bar.track_color));
        ctx.target.FillRectangle(&full, ctx.brush);
        fill_rounded(ctx.target, ctx.brush, thumb, radius, thumb_color);

        for (rect, dec, hovered, pressed) in arrow_buttons(bar) {
            let fill = if pressed {
                bar.thumb_color
                    .with_alpha(bar.thumb_color.a.saturating_add(FLAT_PRESS_BOOST))
            } else if hovered {
                bar.thumb_color
                    .with_alpha(bar.thumb_color.a.saturating_add(FLAT_HOVER_BOOST))
            } else {
                bar.track_color
            };
            ctx.brush.SetColor(&color_f(fill));
            ctx.target.FillRectangle(&to_rect_f(rect), ctx.brush);
            let arrow_color = if pressed {
                Color::rgb(255, 255, 255)
            } else {
                bar.border_color.with_alpha(200)
            };
            draw_arrow_triangle(ctx, to_rect_f(rect), bar.vertical, dec, arrow_color, false);
        }
    }
}

unsafe fn draw_aero(ctx: DrawContext, bar: &ScrollBarVisual) {
    let full = full_bar_rect(bar);
    let thumb = inset(to_rect_f(bar.thumb), 1.0);
    let thumb_alpha = percent_to_alpha(bar.opacity).max(160);
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        ctx.brush.SetColor(&color_f(
            bar.track_color
                .mix_rgb(AERO_TRACK_TOP, 72)
                .with_alpha(bar.track_color.a),
        ));
        ctx.target.FillRectangle(&full, ctx.brush);
        ctx.brush
            .SetColor(&color_f(Color::rgba(255, 255, 255, 145)));
        if bar.vertical {
            ctx.target.DrawLine(
                Vector2::new(full.left + 0.5, full.top),
                Vector2::new(full.left + 0.5, full.bottom),
                ctx.brush,
                1.0,
                None,
            );
        } else {
            ctx.target.DrawLine(
                Vector2::new(full.left, full.top + 0.5),
                Vector2::new(full.right, full.top + 0.5),
                ctx.brush,
                1.0,
                None,
            );
        }
        let (g_start, g_end) = gradient_axis(thumb, !bar.vertical);
        let top = if bar.hover_thumb || bar.pressed_thumb {
            Color::rgba(255, 255, 255, thumb_alpha)
        } else {
            AERO_THUMB_TOP.with_alpha(thumb_alpha)
        };
        let bottom = if bar.pressed_thumb {
            AERO_THUMB_MID
                .mix_rgb(AERO_THUMB_BORDER, 70)
                .with_alpha(thumb_alpha)
        } else {
            AERO_THUMB_MID.with_alpha(thumb_alpha)
        };
        fill_linear_gradient(
            ctx.target,
            ctx.brush,
            g_start,
            g_end,
            &[(0.0, top), (1.0, bottom)],
            thumb,
        );
        ctx.brush.SetColor(&color_f(AERO_THUMB_BORDER));
        ctx.target.DrawRoundedRectangle(
            &windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT {
                rect: inset(thumb, 0.5),
                radiusX: 1.5,
                radiusY: 1.5,
            },
            ctx.brush,
            1.0,
            None,
        );
        draw_thumb_grip(ctx, thumb, bar.vertical, AERO_THUMB_BORDER);

        for (rect, dec, hovered, pressed) in arrow_buttons(bar) {
            let rf = to_rect_f(rect);
            if hovered || pressed {
                let glow = if pressed {
                    AERO_THUMB_MID.with_alpha(thumb_alpha)
                } else {
                    AERO_THUMB_TOP.with_alpha(thumb_alpha)
                };
                ctx.brush.SetColor(&color_f(glow));
                ctx.target.FillRectangle(&rf, ctx.brush);
                ctx.brush.SetColor(&color_f(AERO_THUMB_BORDER));
                ctx.target
                    .DrawRectangle(&inset(rf, 0.5), ctx.brush, 1.0, None);
            }
            draw_arrow_triangle(ctx, rf, bar.vertical, dec, AERO_ARROW, pressed);
        }
    }
}

unsafe fn draw_luna(ctx: DrawContext, bar: &ScrollBarVisual) {
    let full = full_bar_rect(bar);
    let thumb = inset(to_rect_f(bar.thumb), 1.0);
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        ctx.brush.SetColor(&color_f(bar.track_color));
        ctx.target.FillRectangle(&full, ctx.brush);
        let face = if bar.pressed_thumb {
            LUNA_BUTTON_BOTTOM
        } else if bar.hover_thumb {
            LUNA_THUMB_HOVER
        } else {
            bar.thumb_color.with_alpha(255)
        };
        let (g_start, g_end) = gradient_axis(thumb, !bar.vertical);
        fill_linear_gradient(
            ctx.target,
            ctx.brush,
            g_start,
            g_end,
            &[(0.0, LUNA_BUTTON_TOP), (1.0, face)],
            thumb,
        );
        ctx.brush.SetColor(&color_f(LUNA_BORDER));
        ctx.target
            .DrawRectangle(&inset(thumb, 0.5), ctx.brush, 1.0, None);
        draw_thumb_grip(ctx, thumb, bar.vertical, LUNA_GRIP);

        for (rect, dec, hovered, pressed) in arrow_buttons(bar) {
            let rf = to_rect_f(rect);
            let btn_end = if pressed {
                LUNA_BUTTON_BOTTOM
            } else if hovered {
                LUNA_THUMB_HOVER
            } else {
                bar.thumb_color.with_alpha(255)
            };
            let (bs, be) = gradient_axis(rf, true);
            fill_linear_gradient(
                ctx.target,
                ctx.brush,
                bs,
                be,
                &[(0.0, LUNA_BUTTON_TOP), (1.0, btn_end)],
                rf,
            );
            ctx.brush.SetColor(&color_f(LUNA_BORDER));
            ctx.target
                .DrawRectangle(&inset(rf, 0.5), ctx.brush, 1.0, None);
            draw_arrow_triangle(ctx, rf, bar.vertical, dec, LUNA_ARROW, pressed);
        }
    }
}

unsafe fn draw_classic_3d(ctx: DrawContext, bar: &ScrollBarVisual) {
    let full = full_bar_rect(bar);
    let thumb = to_rect_f(bar.thumb);
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        ctx.brush.SetColor(&color_f(bar.track_color));
        ctx.target.FillRectangle(&full, ctx.brush);

        let thumb_face = if bar.hover_thumb || bar.pressed_thumb {
            CLASSIC_FACE_HOVER
        } else {
            CLASSIC_FACE
        };
        ctx.brush.SetColor(&color_f(thumb_face));
        ctx.target.FillRectangle(&thumb, ctx.brush);
        draw_bevel_3d(ctx.target, ctx.brush, thumb, false);

        for (rect, dec, hovered, pressed) in arrow_buttons(bar) {
            let rf = to_rect_f(rect);
            let face = if hovered {
                CLASSIC_FACE_HOVER
            } else {
                CLASSIC_FACE
            };
            ctx.brush.SetColor(&color_f(face));
            ctx.target.FillRectangle(&rf, ctx.brush);
            draw_bevel_3d(ctx.target, ctx.brush, rf, pressed);
            draw_arrow_triangle(ctx, rf, bar.vertical, dec, CLASSIC_ARROW, pressed);
        }
    }
}

fn thumb_radius(thumb: D2D_RECT_F, shape: ScrollBarShape) -> f32 {
    if shape == ScrollBarShape::Rounded {
        (thumb.right - thumb.left).min(thumb.bottom - thumb.top) / 2.0
    } else {
        0.0
    }
}

fn adjust_flat_color(base: Color, hovered: bool, pressed: bool) -> Color {
    if pressed {
        base.with_alpha(base.a.saturating_add(FLAT_PRESS_BOOST))
    } else if hovered {
        base.with_alpha(base.a.saturating_add(FLAT_HOVER_BOOST))
    } else {
        base
    }
}

fn gradient_axis(rect: D2D_RECT_F, vertical: bool) -> (Vector2, Vector2) {
    if vertical {
        (
            Vector2::new(rect.left, rect.top),
            Vector2::new(rect.left, rect.bottom),
        )
    } else {
        (
            Vector2::new(rect.left, rect.top),
            Vector2::new(rect.right, rect.top),
        )
    }
}

fn full_bar_rect(bar: &ScrollBarVisual) -> D2D_RECT_F {
    let mut left = bar.track.x;
    let mut top = bar.track.y;
    let mut right = bar.track.right();
    let mut bottom = bar.track.bottom();
    for rect in [bar.dec_button, bar.inc_button].into_iter().flatten() {
        left = left.min(rect.x);
        top = top.min(rect.y);
        right = right.max(rect.right());
        bottom = bottom.max(rect.bottom());
    }
    to_rect_f(Rect::new(left, top, right - left, bottom - top))
}

fn arrow_buttons(bar: &ScrollBarVisual) -> impl Iterator<Item = (Rect, bool, bool, bool)> {
    [
        bar.dec_button
            .map(|r| (r, true, bar.hover_dec, bar.pressed_dec)),
        bar.inc_button
            .map(|r| (r, false, bar.hover_inc, bar.pressed_inc)),
    ]
    .into_iter()
    .flatten()
}

unsafe fn draw_thumb_grip(ctx: DrawContext, thumb: D2D_RECT_F, vertical: bool, color: Color) {
    let w = thumb.right - thumb.left;
    let h = thumb.bottom - thumb.top;
    if (vertical && h < 18.0) || (!vertical && w < 18.0) {
        return;
    }
    let cx = (thumb.left + thumb.right) / 2.0;
    let cy = (thumb.top + thumb.bottom) / 2.0;
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        ctx.brush.SetColor(&color_f(color));
        for offset in [-2.0f32, 0.0, 2.0] {
            if vertical {
                let half_len = (w * 0.24).max(2.0);
                let y = (cy + offset).round() + 0.5;
                ctx.target.DrawLine(
                    Vector2::new(cx - half_len, y),
                    Vector2::new(cx + half_len, y),
                    ctx.brush,
                    1.0,
                    None,
                );
            } else {
                let half_len = (h * 0.24).max(2.0);
                let x = (cx + offset).round() + 0.5;
                ctx.target.DrawLine(
                    Vector2::new(x, cy - half_len),
                    Vector2::new(x, cy + half_len),
                    ctx.brush,
                    1.0,
                    None,
                );
            }
        }
    }
}

unsafe fn draw_arrow_triangle(
    ctx: DrawContext,
    rect: D2D_RECT_F,
    vertical: bool,
    dec: bool,
    color: Color,
    pressed_shift: bool,
) {
    let shift = if pressed_shift { 0.5 } else { 0.0 };
    let cx = (rect.left + rect.right) / 2.0 + shift;
    let cy = (rect.top + rect.bottom) / 2.0 + shift;
    let side = (rect.right - rect.left).min(rect.bottom - rect.top);
    let r = (side * 0.22).clamp(2.2, 4.5);
    let (p0, p1, p2) = match (vertical, dec) {
        (true, true) => (
            Vector2::new(cx, cy - r * 0.7),
            Vector2::new(cx - r, cy + r * 0.65),
            Vector2::new(cx + r, cy + r * 0.65),
        ),
        (true, false) => (
            Vector2::new(cx, cy + r * 0.7),
            Vector2::new(cx - r, cy - r * 0.65),
            Vector2::new(cx + r, cy - r * 0.65),
        ),
        (false, true) => (
            Vector2::new(cx - r * 0.7, cy),
            Vector2::new(cx + r * 0.65, cy - r),
            Vector2::new(cx + r * 0.65, cy + r),
        ),
        (false, false) => (
            Vector2::new(cx + r * 0.7, cy),
            Vector2::new(cx - r * 0.65, cy - r),
            Vector2::new(cx - r * 0.65, cy + r),
        ),
    };
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        fill_triangle(&ctx.graphics.d2d, ctx.target, ctx.brush, p0, p1, p2, color);
    }
}
