//! Renders live alignment lines and pixel gap badges into an offscreen
//! premultiplied-BGRA `Icon` for `GuideOverlay` (`UpdateLayeredWindow`).

use windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT;
use windows::Win32::Graphics::DirectWrite::{DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_METRICS};

use super::*;
use crate::render::guides::{GuidesVisual, badge_rect, format_gap_label, overlay_bounds};
use deskspace_core::{Color, GuideAxis};

const FONT_BASE_PX: f32 = 11.0;

pub(crate) fn render_guides(visual: &GuidesVisual) -> Option<(Rect, Icon)> {
    let overlay = overlay_bounds(visual)?;
    let width = u32::try_from(overlay.width).ok()?.max(1);
    let height = u32::try_from(overlay.height).ok()?.max(1);
    let scale = visual.scale();
    let graphics = graphics().ok()?;

    // SAFETY: WIC bitmap, render target, and DirectWrite format stay on this UI
    // thread for the duration of this call.
    unsafe {
        let pixels = graphics
            .wic
            .CreateBitmap(
                width,
                height,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapCacheOnLoad,
            )
            .ok()?;
        let target = graphics
            .d2d
            .CreateWicBitmapRenderTarget(&pixels, &render_target_properties())
            .ok()?;
        target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let brush = target
            .CreateSolidColorBrush(&color_f(Color::TRANSPARENT), None)
            .ok()?;
        let format = graphics::centered_format(
            &graphics.dwrite,
            graphics.families.text,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            FONT_BASE_PX * scale,
        )
        .ok()?;

        let line_color = visual.accent.with_alpha(230);
        let halo_color = if visual.dark {
            Color::rgba(0, 0, 0, 110)
        } else {
            Color::rgba(255, 255, 255, 130)
        };
        let stroke = (1.0 * scale).max(1.0);
        let halo_stroke = stroke + (2.0 * scale).round();
        let tick_half = (4.0 * scale).round();

        target.BeginDraw();
        target.Clear(Some(&color_f(Color::TRANSPARENT)));
        target.SetTransform(&Matrix3x2::translation(
            -(overlay.x as f32),
            -(overlay.y as f32),
        ));

        for guide in &visual.guides.alignments {
            let (p0, p1) = match guide.axis {
                GuideAxis::Vertical => {
                    let x = guide.position as f32 + 0.5;
                    (
                        Vector2 {
                            X: x,
                            Y: guide.span_start as f32,
                        },
                        Vector2 {
                            X: x,
                            Y: guide.span_end as f32,
                        },
                    )
                }
                GuideAxis::Horizontal => {
                    let y = guide.position as f32 + 0.5;
                    (
                        Vector2 {
                            X: guide.span_start as f32,
                            Y: y,
                        },
                        Vector2 {
                            X: guide.span_end as f32,
                            Y: y,
                        },
                    )
                }
            };
            brush.SetColor(&color_f(halo_color));
            target.DrawLine(p0, p1, &brush, halo_stroke, None);
            brush.SetColor(&color_f(line_color));
            target.DrawLine(p0, p1, &brush, stroke, None);
        }

        let pad_x = (6.0 * scale).round() as i32;
        let pad_y = (2.0 * scale).round() as i32;
        let offset = (12.0 * scale).round() as i32;
        let radius = 4.0 * scale;

        for gap in &visual.guides.gaps {
            let (a, b, tick_a0, tick_a1, tick_b0, tick_b1) = match gap.axis {
                GuideAxis::Horizontal => {
                    let y = gap.cross_position as f32 + 0.5;
                    let x0 = gap.start as f32 + 0.5;
                    let x1 = gap.end as f32 + 0.5;
                    (
                        Vector2 { X: x0, Y: y },
                        Vector2 { X: x1, Y: y },
                        Vector2 {
                            X: x0,
                            Y: y - tick_half,
                        },
                        Vector2 {
                            X: x0,
                            Y: y + tick_half,
                        },
                        Vector2 {
                            X: x1,
                            Y: y - tick_half,
                        },
                        Vector2 {
                            X: x1,
                            Y: y + tick_half,
                        },
                    )
                }
                GuideAxis::Vertical => {
                    let x = gap.cross_position as f32 + 0.5;
                    let y0 = gap.start as f32 + 0.5;
                    let y1 = gap.end as f32 + 0.5;
                    (
                        Vector2 { X: x, Y: y0 },
                        Vector2 { X: x, Y: y1 },
                        Vector2 {
                            X: x - tick_half,
                            Y: y0,
                        },
                        Vector2 {
                            X: x + tick_half,
                            Y: y0,
                        },
                        Vector2 {
                            X: x - tick_half,
                            Y: y1,
                        },
                        Vector2 {
                            X: x + tick_half,
                            Y: y1,
                        },
                    )
                }
            };

            brush.SetColor(&color_f(halo_color));
            target.DrawLine(a, b, &brush, halo_stroke, None);
            target.DrawLine(tick_a0, tick_a1, &brush, halo_stroke, None);
            target.DrawLine(tick_b0, tick_b1, &brush, halo_stroke, None);

            brush.SetColor(&color_f(line_color));
            target.DrawLine(a, b, &brush, stroke, None);
            target.DrawLine(tick_a0, tick_a1, &brush, stroke, None);
            target.DrawLine(tick_b0, tick_b1, &brush, stroke, None);

            let label_str = format_gap_label(gap);
            let label_utf16: Vec<u16> = label_str.encode_utf16().collect();
            let (label_w, label_h) = measure_text(&graphics.dwrite, &format, &label_utf16, scale);
            let pill = badge_rect(gap, label_w, label_h, pad_x, pad_y, offset, visual.bounds);
            let pill_f = to_rect_f(pill);

            let (fill, text_color, border) =
                pill_colors(visual.accent, visual.dark, gap.equal_to_others);
            fill_rounded(&target, &brush, pill_f, radius, fill);
            if let Some(border) = border {
                brush.SetColor(&color_f(border));
                target.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: inset(pill_f, stroke * 0.5),
                        radiusX: radius,
                        radiusY: radius,
                    },
                    &brush,
                    stroke,
                    None,
                );
            }
            draw_text(
                &target,
                &brush,
                &label_utf16,
                &format,
                pill_f,
                text_color,
                None,
            );
        }

        target.EndDraw(None, None).ok()?;
        drop(target);
        let icon = to_icon(&graphics, &pixels)?;
        Some((overlay, icon))
    }
}

unsafe fn measure_text(
    dwrite: &IDWriteFactory,
    format: &IDWriteTextFormat,
    text: &[u16],
    scale: f32,
) -> (i32, i32) {
    // SAFETY: `dwrite` and `format` are live COM objects on this thread.
    let Ok(layout) =
        (unsafe { dwrite.CreateTextLayout(text, format, 512.0 * scale, 128.0 * scale) })
    else {
        return ((36.0 * scale).ceil() as i32, (16.0 * scale).ceil() as i32);
    };
    let mut metrics = DWRITE_TEXT_METRICS::default();
    // SAFETY: `layout` is live and `metrics` is a valid out-pointer.
    if unsafe { layout.GetMetrics(&mut metrics) }.is_err() {
        return ((36.0 * scale).ceil() as i32, (16.0 * scale).ceil() as i32);
    }
    (
        metrics.widthIncludingTrailingWhitespace.ceil().max(1.0) as i32,
        metrics.height.ceil().max(1.0) as i32,
    )
}

fn pill_colors(accent: Color, dark: bool, equal: bool) -> (Color, Color, Option<Color>) {
    if equal {
        let luminance =
            (u32::from(accent.r) * 299 + u32::from(accent.g) * 587 + u32::from(accent.b) * 114)
                / 1000;
        let text = if luminance >= 145 {
            Color::rgb(20, 20, 24)
        } else {
            Color::rgb(255, 255, 255)
        };
        (accent.with_alpha(242), text, None)
    } else if dark {
        (
            Color::rgba(28, 28, 32, 238),
            Color::rgb(255, 255, 255),
            Some(accent.with_alpha(210)),
        )
    } else {
        (
            Color::rgba(248, 248, 250, 242),
            Color::rgb(24, 24, 28),
            Some(accent.with_alpha(210)),
        )
    }
}
