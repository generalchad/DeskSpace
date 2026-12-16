//! OS-era window frames, body shapes, 3D bevels, content wells, and linear gradients.

use plinth_core::theme::{
    Color, ControlStyle, CornerRounding, FrameStyle, ScrollBarStyle, content_well_insets,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_GRADIENT_STOP,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BRUSH_PROPERTIES, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT, ID2D1Factory, ID2D1RenderTarget,
    ID2D1SolidColorBrush,
};
use windows_numerics::{Matrix3x2, Vector2};

use super::geometry::{color_f, fill_rounded, inset, rect_f};
use crate::render::{SpaceScene, SpaceStyle};

const BEVEL_LIGHT: Color = Color::rgb(0xFF, 0xFF, 0xFF);
const BEVEL_MID_LIGHT: Color = Color::rgb(0xDF, 0xDF, 0xDF);
const BEVEL_SHADOW: Color = Color::rgb(0x80, 0x80, 0x80);
const BEVEL_DARK_SHADOW: Color = Color::rgb(0x40, 0x40, 0x40);
const LUNA_INNER_HIGHLIGHT: Color = Color::rgba(0x7A, 0xA9, 0xFA, 210);
const AERO_INNER_SPECULAR: Color = Color::rgba(0xFF, 0xFF, 0xFF, 185);
const WELL_INSET_BORDER: Color = Color::rgba(0xAC, 0xA8, 0x99, 230);

/// Fills `rect` with `color`, respecting `All` vs `TopOnly` corner rounding.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `target`.
pub(super) unsafe fn fill_body_shape(
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    rect: D2D_RECT_F,
    radius: f32,
    rounding: CornerRounding,
    color: Color,
) {
    if radius <= 0.0 || rounding == CornerRounding::All {
        // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
        unsafe {
            fill_rounded(target, brush, rect, radius.max(0.0), color);
        }
        return;
    }
    let height = (rect.bottom - rect.top).max(0.0);
    let split_y = rect.top + radius.min(height);
    // SAFETY: disjoint top/bottom clips prevent alpha double-blending at `split_y`.
    unsafe {
        target.PushAxisAlignedClip(
            &rect_f(rect.left, rect.top, rect.right, split_y),
            D2D1_ANTIALIAS_MODE_ALIASED,
        );
        fill_rounded(target, brush, rect, radius, color);
        target.PopAxisAlignedClip();
        if rect.bottom > split_y {
            brush.SetColor(&color_f(color));
            target.FillRectangle(&rect_f(rect.left, split_y, rect.right, rect.bottom), brush);
        }
    }
}

/// Fills `fill_rect` with a linear gradient along `(start, end)`.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `target`.
pub(super) unsafe fn fill_linear_gradient(
    target: &ID2D1RenderTarget,
    fallback_brush: &ID2D1SolidColorBrush,
    start: Vector2,
    end: Vector2,
    stops: &[(f32, Color)],
    fill_rect: D2D_RECT_F,
) {
    if stops.is_empty() {
        return;
    }
    let d2d_stops: Vec<D2D1_GRADIENT_STOP> = stops
        .iter()
        .map(|&(position, color)| D2D1_GRADIENT_STOP {
            position,
            color: color_f(color),
        })
        .collect();
    // SAFETY: `target` is live between BeginDraw and EndDraw.
    unsafe {
        if let Ok(collection) =
            target.CreateGradientStopCollection(&d2d_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            && let Ok(brush) = target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: start,
                    endPoint: end,
                },
                Some(&D2D1_BRUSH_PROPERTIES {
                    opacity: 1.0,
                    transform: Matrix3x2::identity(),
                }),
                &collection,
            )
        {
            target.FillRectangle(&fill_rect, &brush);
            return;
        }
        fallback_brush.SetColor(&color_f(stops[0].1));
        target.FillRectangle(&fill_rect, fallback_brush);
    }
}

/// Fills a single crisp axis-aligned triangle inside `rect` (used for classic scroll arrows).
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `target`.
pub(super) unsafe fn fill_triangle(
    d2d: &ID2D1Factory,
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    p0: Vector2,
    p1: Vector2,
    p2: Vector2,
    color: Color,
) {
    // SAFETY: Direct2D factory/target are live on this thread.
    unsafe {
        if let Ok(path) = d2d.CreatePathGeometry()
            && let Ok(sink) = path.Open()
        {
            sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLine(p1);
            sink.AddLine(p2);
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_ok() {
                brush.SetColor(&color_f(color));
                target.FillGeometry(&path, brush, None);
            }
        }
    }
}

/// Draws a classic Windows 95–98 two-pixel 3D bevel around the inside of `rect`.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `target`.
pub(super) unsafe fn draw_bevel_3d(
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    rect: D2D_RECT_F,
    sunken: bool,
) {
    let (outer_tl, outer_br, inner_tl, inner_br) = if sunken {
        (
            BEVEL_SHADOW,
            BEVEL_LIGHT,
            BEVEL_DARK_SHADOW,
            BEVEL_MID_LIGHT,
        )
    } else {
        (
            BEVEL_LIGHT,
            BEVEL_DARK_SHADOW,
            BEVEL_MID_LIGHT,
            BEVEL_SHADOW,
        )
    };
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        draw_bevel_ring(target, brush, rect, outer_tl, outer_br);
        draw_bevel_ring(target, brush, inset(rect, 1.0), inner_tl, inner_br);
    }
}

unsafe fn draw_bevel_ring(
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    rect: D2D_RECT_F,
    top_left: Color,
    bottom_right: Color,
) {
    let w = (rect.right - rect.left).max(0.0);
    let h = (rect.bottom - rect.top).max(0.0);
    if w < 2.0 || h < 2.0 {
        return;
    }
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        brush.SetColor(&color_f(top_left));
        target.FillRectangle(
            &rect_f(rect.left, rect.top, rect.right - 1.0, rect.top + 1.0),
            brush,
        );
        target.FillRectangle(
            &rect_f(rect.left, rect.top, rect.left + 1.0, rect.bottom - 1.0),
            brush,
        );
        brush.SetColor(&color_f(bottom_right));
        target.FillRectangle(
            &rect_f(rect.left, rect.bottom - 1.0, rect.right, rect.bottom),
            brush,
        );
        target.FillRectangle(
            &rect_f(rect.right - 1.0, rect.top, rect.right, rect.bottom),
            brush,
        );
    }
}

/// Computes the interior content well rectangle using `content_well_insets`.
pub(super) fn content_well_rect(
    content_left: f32,
    content_top: f32,
    content_right: f32,
    well_bottom: f32,
    frame_style: FrameStyle,
) -> D2D_RECT_F {
    let (ix, iy) = content_well_insets(frame_style, true)
        .map_or((2.0, 2.0), |w| (w.outer_x as f32, w.outer_y as f32));
    rect_f(
        content_left + ix,
        content_top + iy,
        content_right - ix,
        well_bottom - iy,
    )
}

/// Computes the clip rectangle for items, marquee, and group headers, keeping
/// contents inside any content well and clear of non-floating scroll bars.
pub(super) fn content_clip_rect(
    scene: &SpaceScene,
    content_left: f32,
    items_top: f32,
    content_right: f32,
    content_bottom: f32,
) -> D2D_RECT_F {
    let mut left = content_left;
    let mut top = items_top;
    let mut right = content_right;
    let mut bottom = content_bottom;
    if let Some(w) = content_well_insets(scene.style.frame_style, scene.content_well.is_some()) {
        left += w.inner_x() as f32;
        right -= w.inner_x() as f32;
        bottom -= w.inner_y() as f32;
        if scene.details.is_none() {
            top += w.inner_y() as f32;
        }
    }
    if let Some(bar) = &scene.scroll_bar_v
        && bar.style != ScrollBarStyle::Floating
    {
        let bar_left = bar.dec_button.map_or(bar.track.x, |b| b.x.min(bar.track.x)) as f32;
        right = right.min(bar_left);
    }
    if let Some(bar) = &scene.scroll_bar_h
        && bar.style != ScrollBarStyle::Floating
    {
        let bar_top = bar.dec_button.map_or(bar.track.y, |b| b.y.min(bar.track.y)) as f32;
        bottom = bottom.min(bar_top);
    }
    rect_f(left, top, right, bottom)
}

/// Draws a distinct interior content well (used by Win 95–98 and XP frames).
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `target`.
pub(super) unsafe fn draw_content_well(
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    well_rect: D2D_RECT_F,
    well_color: Color,
    frame_style: FrameStyle,
    control_style: ControlStyle,
) {
    if well_rect.right <= well_rect.left || well_rect.bottom <= well_rect.top {
        return;
    }
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        brush.SetColor(&color_f(well_color));
        target.FillRectangle(&well_rect, brush);
        if frame_style == FrameStyle::Bevel3D || control_style == ControlStyle::Classic {
            draw_bevel_3d(target, brush, well_rect, true);
        } else {
            brush.SetColor(&color_f(WELL_INSET_BORDER));
            target.DrawRectangle(&inset(well_rect, 0.5), brush, 1.0, None);
        }
    }
}

/// Draws the outer window frame matching `style.frame_style` and `style.corner_rounding`.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `target`.
pub(super) unsafe fn draw_window_frame(
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    whole: D2D_RECT_F,
    outline_radius: f32,
    border_width: Option<f32>,
    style: SpaceStyle,
    border_color: Color,
) {
    let Some(width) = border_width else {
        return;
    };
    if border_color.a == 0 && style.frame_style != FrameStyle::Bevel3D {
        return;
    }
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        match style.frame_style {
            FrameStyle::Flat => {
                stroke_frame_shape(
                    target,
                    brush,
                    whole,
                    outline_radius,
                    style.corner_rounding,
                    width,
                    border_color,
                );
            }
            FrameStyle::Bevel3D => {
                draw_bevel_3d(target, brush, whole, false);
            }
            FrameStyle::Luna => {
                let luna_width = width.max(3.0);
                stroke_frame_shape(
                    target,
                    brush,
                    whole,
                    outline_radius,
                    style.corner_rounding,
                    luna_width,
                    border_color,
                );
                let inner_rect = inset(whole, (luna_width - 1.0).max(1.0));
                let inner_radius = (outline_radius - (luna_width - 1.0)).max(0.0);
                stroke_frame_shape(
                    target,
                    brush,
                    inner_rect,
                    inner_radius,
                    style.corner_rounding,
                    1.0,
                    LUNA_INNER_HIGHLIGHT,
                );
            }
            FrameStyle::GlassBevel => {
                stroke_frame_shape(
                    target,
                    brush,
                    whole,
                    outline_radius,
                    style.corner_rounding,
                    width,
                    border_color,
                );
                let inner_rect = inset(whole, width);
                let inner_radius = (outline_radius - width).max(0.0);
                stroke_frame_shape(
                    target,
                    brush,
                    inner_rect,
                    inner_radius,
                    style.corner_rounding,
                    1.0,
                    AERO_INNER_SPECULAR,
                );
            }
        }
    }
}

/// Strokes `rect`'s perimeter centered inside its bounds, honoring `TopOnly` vs `All`.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `target`.
pub(super) unsafe fn stroke_frame_shape(
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    rect: D2D_RECT_F,
    outline_radius: f32,
    rounding: CornerRounding,
    stroke_width: f32,
    color: Color,
) {
    let half = stroke_width / 2.0;
    let stroked = inset(rect, half);
    let radius = (outline_radius - half).max(0.0);
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        brush.SetColor(&color_f(color));
        if radius <= 0.0 || rounding == CornerRounding::All {
            target.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: stroked,
                    radiusX: radius,
                    radiusY: radius,
                },
                brush,
                stroke_width,
                None,
            );
            return;
        }
        let split_y = rect.top + outline_radius.min((rect.bottom - rect.top) / 2.0);
        target.PushAxisAlignedClip(
            &rect_f(rect.left, rect.top, rect.right, split_y),
            D2D1_ANTIALIAS_MODE_ALIASED,
        );
        target.DrawRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: stroked,
                radiusX: radius,
                radiusY: radius,
            },
            brush,
            stroke_width,
            None,
        );
        target.PopAxisAlignedClip();
        if rect.bottom > split_y {
            target.PushAxisAlignedClip(
                &rect_f(rect.left, split_y, rect.right, rect.bottom),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
            target.DrawRectangle(&stroked, brush, stroke_width, None);
            target.PopAxisAlignedClip();
        }
    }
}

/// Paints a translucent Windows Vista / Frutiger Aero glass title bar band
/// with a horizon reflection and crisp top specular edge.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `target`.
pub(super) unsafe fn draw_aero_glass_title(
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    bar_rect: D2D_RECT_F,
    title_fill: Color,
    title_fill_end: Color,
) {
    let start = Vector2::new(bar_rect.left, bar_rect.top);
    let end = Vector2::new(bar_rect.left, bar_rect.bottom);
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        fill_linear_gradient(
            target,
            brush,
            start,
            end,
            &[(0.0, title_fill), (1.0, title_fill_end)],
            bar_rect,
        );
        fill_linear_gradient(
            target,
            brush,
            start,
            end,
            &[
                (0.0, Color::rgba(255, 255, 255, 195)),
                (0.10, Color::rgba(255, 255, 255, 145)),
                (0.47, Color::rgba(255, 255, 255, 70)),
                (0.50, Color::rgba(255, 255, 255, 10)),
                (0.86, Color::rgba(255, 255, 255, 28)),
                (1.0, Color::rgba(230, 246, 255, 82)),
            ],
            bar_rect,
        );
        let y = bar_rect.top + 1.5;
        if y < bar_rect.bottom {
            brush.SetColor(&color_f(Color::rgba(255, 255, 255, 175)));
            target.DrawLine(
                Vector2::new(bar_rect.left, y),
                Vector2::new(bar_rect.right, y),
                brush,
                1.0,
                None,
            );
        }
    }
}
