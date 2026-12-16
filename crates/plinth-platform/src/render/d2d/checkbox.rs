//! Offscreen Direct2D rasterizer for themed modal-dialog checkboxes.

use plinth_core::theme::ControlStyle;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN};
use windows::Win32::Graphics::Direct2D::{D2D1_CAP_STYLE_ROUND, D2D1_LINE_JOIN_ROUND};

use super::frame::draw_bevel_3d;
use super::*;

const CHECK_RADIUS_SHARE: f32 = 0.19;
const CHECK_STROKE_SHARE: f32 = 0.12;
const TICK: [(f32, f32); 3] = [(0.22, 0.52), (0.43, 0.74), (0.80, 0.26)];
const TICK_COLOR: Color = Color::rgb(255, 255, 255);
const UNCHECKED_FILL: Color = Color::rgba(255, 255, 255, 210);
const UNCHECKED_BORDER: Color = Color::rgba(0, 0, 0, 150);

/// Draws one item's check box inside `(left, top, left + size, top + size)`
/// according to `control`.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
pub(super) unsafe fn draw_item_check_box(
    ctx: DrawContext,
    left: f32,
    top: f32,
    size: f32,
    checked: bool,
    check_fill: Color,
    control: ControlStyle,
) {
    let DrawContext { target, brush, .. } = ctx;
    let rect = rect_f(left, top, left + size, top + size);
    let point = |(x, y): (f32, f32)| Vector2::new(left + size * x, top + size * y);
    let draw_tick = |tick_color: Color| {
        // SAFETY: caller is inside BeginDraw/EndDraw.
        unsafe {
            brush.SetColor(&color_f(tick_color));
            let stroke = (size * CHECK_STROKE_SHARE).max(1.0);
            for [from, to] in [[TICK[0], TICK[1]], [TICK[1], TICK[2]]] {
                target.DrawLine(point(from), point(to), brush, stroke, None);
            }
        }
    };
    // SAFETY: caller is inside BeginDraw/EndDraw.
    unsafe {
        match control {
            ControlStyle::Classic => {
                brush.SetColor(&color_f(Color::rgb(255, 255, 255)));
                target.FillRectangle(&rect, brush);
                draw_bevel_3d(target, brush, rect, true);
                if checked {
                    draw_tick(Color::rgb(0, 0, 0));
                }
            }
            ControlStyle::Flat => {
                if checked {
                    brush.SetColor(&color_f(check_fill.with_alpha(255)));
                    target.FillRectangle(&rect, brush);
                    draw_tick(TICK_COLOR);
                } else {
                    brush.SetColor(&color_f(UNCHECKED_FILL));
                    target.FillRectangle(&rect, brush);
                    brush.SetColor(&color_f(UNCHECKED_BORDER));
                    target.DrawRectangle(&inset(rect, 0.5), brush, 1.0, None);
                }
            }
            ControlStyle::Luna | ControlStyle::Aero => {
                let border_color = Color::rgb(0x1C, 0x51, 0x80);
                brush.SetColor(&color_f(Color::rgb(252, 252, 252)));
                target.FillRectangle(&rect, brush);
                brush.SetColor(&color_f(border_color));
                target.DrawRectangle(&inset(rect, 0.5), brush, 1.0, None);
                if checked {
                    draw_tick(if control == ControlStyle::Luna {
                        Color::rgb(0x21, 0xA1, 0x21)
                    } else {
                        check_fill.with_alpha(255)
                    });
                }
            }
            ControlStyle::Fluent => {
                let radius = (size * CHECK_RADIUS_SHARE).max(1.0);
                let rounded = D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                };
                if checked {
                    brush.SetColor(&color_f(check_fill.with_alpha(255)));
                    target.FillRoundedRectangle(&rounded, brush);
                    draw_tick(TICK_COLOR);
                } else {
                    brush.SetColor(&color_f(UNCHECKED_FILL));
                    target.FillRoundedRectangle(&rounded, brush);
                    brush.SetColor(&color_f(UNCHECKED_BORDER));
                    let border = D2D1_ROUNDED_RECT {
                        rect: inset(rect, 0.5),
                        radiusX: radius - 0.5,
                        radiusY: radius - 0.5,
                    };
                    target.DrawRoundedRectangle(&border, brush, 1.0, None);
                }
            }
        }
    }
}

/// Renders a crisp, DPI-scaled checkbox image (`size` × `size` premultiplied
/// BGRA) matching the Settings window's rounded Fluent checkboxes.
pub(crate) fn render_checkbox(size: u32, checked: bool, dark: bool, accent: Color) -> Option<Icon> {
    let side = size.max(12);
    let graphics = graphics().ok()?;
    let empty = vec![0u8; (side * side * 4) as usize];
    let size_f = side as f32;
    let pad = (size_f * 0.06).max(1.0);
    let box_rect = rect_f(pad, pad, size_f - pad, size_f - pad);
    let radius = ((size_f - 2.0 * pad) * 0.22).max(2.0);
    // SAFETY: the WIC bitmap is sized `side * side * 4` matching `empty`;
    // drawing runs between `BeginDraw` and `EndDraw`, and `to_icon` copies the
    // pixels out before the target/bitmap drop.
    unsafe {
        let pixels = graphics
            .wic
            .CreateBitmapFromMemory(side, side, &GUID_WICPixelFormat32bppPBGRA, side * 4, &empty)
            .ok()?;
        let target = graphics
            .d2d
            .CreateWicBitmapRenderTarget(&pixels, &render_target_properties())
            .ok()?;
        target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        let brush = target
            .CreateSolidColorBrush(&color_f(Color::TRANSPARENT), None)
            .ok()?;

        target.BeginDraw();
        target.Clear(Some(&color_f(Color::TRANSPARENT)));
        if checked {
            fill_rounded(&target, &brush, box_rect, radius, accent.with_alpha(255));
            let tick_color = if accent.luminance() > 0.35 {
                Color::rgb(0x1A, 0x1A, 0x1A)
            } else {
                Color::rgb(0xFF, 0xFF, 0xFF)
            };
            let inner_w = box_rect.right - box_rect.left;
            let inner_h = box_rect.bottom - box_rect.top;
            let pt = |x: f32, y: f32| {
                Vector2::new(box_rect.left + inner_w * x, box_rect.top + inner_h * y)
            };
            let stroke_width = (inner_w * 0.12).max(1.4);
            let style_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                ..Default::default()
            };
            let style = graphics.d2d.CreateStrokeStyle(&style_props, None).ok();
            if let Ok(path) = graphics.d2d.CreatePathGeometry()
                && let Ok(sink) = path.Open()
            {
                sink.BeginFigure(pt(0.22, 0.53), D2D1_FIGURE_BEGIN_HOLLOW);
                sink.AddLine(pt(0.43, 0.74));
                sink.AddLine(pt(0.78, 0.28));
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                let _ = sink.Close();
                brush.SetColor(&color_f(tick_color));
                target.DrawGeometry(&path, &brush, stroke_width, style.as_ref());
            }
        } else {
            let fill = if dark {
                Color::rgba(0xFF, 0xFF, 0xFF, 10)
            } else {
                Color::rgba(0x00, 0x00, 0x00, 8)
            };
            let border = if dark {
                Color::rgba(0xFF, 0xFF, 0xFF, 150)
            } else {
                Color::rgba(0x00, 0x00, 0x00, 145)
            };
            fill_rounded(&target, &brush, box_rect, radius, fill);
            brush.SetColor(&color_f(border));
            target.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: inset(box_rect, 0.5),
                    radiusX: (radius - 0.5).max(0.0),
                    radiusY: (radius - 0.5).max(0.0),
                },
                &brush,
                1.0,
                None,
            );
        }
        target.EndDraw(None, None).ok()?;
        to_icon(&graphics, &pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    fn pixel(icon: &Icon, x: u32, y: u32) -> &[u8] {
        let at = ((y * icon.width() + x) * 4) as usize;
        &icon.pixels()[at..at + 4]
    }

    #[test]
    fn checked_and_unchecked_boxes_render_expected_pixels_in_both_modes() {
        // SAFETY: initialising COM for this test thread, as WIC needs.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let accent_dark = Color::rgb(0x4C, 0xC2, 0xFF);
        let accent_light = Color::rgb(0x00, 0x5F, 0xB8);

        let checked_dark = render_checkbox(16, true, true, accent_dark).expect("checked dark");
        assert_eq!((checked_dark.width(), checked_dark.height()), (16, 16));
        assert_eq!(pixel(&checked_dark, 0, 0)[3], 0, "corner stays clear");
        assert_eq!(pixel(&checked_dark, 3, 3)[3], 255, "fill is opaque");

        let unchecked_dark = render_checkbox(16, false, true, accent_dark).expect("unchecked dark");
        assert_eq!(pixel(&unchecked_dark, 0, 0)[3], 0);
        assert!(pixel(&unchecked_dark, 8, 8)[3] < 32, "center stays hollow");
        assert!(pixel(&unchecked_dark, 1, 8)[3] > 64, "border is visible");

        let checked_light = render_checkbox(24, true, false, accent_light).expect("checked light");
        assert_eq!((checked_light.width(), checked_light.height()), (24, 24));
        assert_eq!(pixel(&checked_light, 5, 5)[3], 255);
    }
}
