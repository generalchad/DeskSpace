//! Offscreen snapshot of a prepared space scene for the Magic lamp overlay.

use super::*;

/// Premultiplied BGRA pixels of a space window captured at rest.
pub(crate) struct Snapshot {
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) title_height: i32,
    pub(crate) title_right_keep: i32,
    pub(crate) corner_radius: f32,
    pub(crate) pixels: Vec<u32>,
}

/// Renders `prepared` at `(width, height)` into a top-down premultiplied BGRA
/// pixel buffer using a fresh `Painter` so the window's own device-dependent
/// icon cache is untouched.
pub(crate) fn render_snapshot(
    prepared: &PreparedScene,
    mut frame: PaintFrame,
    width: i32,
    height: i32,
) -> Option<Snapshot> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let graphics = graphics().ok()?;
    let w = width as u32;
    let h = height as u32;

    // A layered overlay has no DWM blur or DWM corner rounding behind it, so
    // draw the tint itself and keep the visible corner radius.
    frame.opaque = false;
    if frame.radius == 0 && frame.outline_radius > 0.0 {
        frame.radius = frame.outline_radius.round() as i32;
    }

    // SAFETY: `bitmap`, `target`, and `brush` are created for this call only,
    // drawn between BeginDraw and EndDraw, and read via CopyPixels afterwards.
    unsafe {
        let bitmap = graphics
            .wic
            .CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)
            .ok()?;
        let target = graphics
            .d2d
            .CreateWicBitmapRenderTarget(&bitmap, &render_target_properties())
            .ok()?;
        target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let brush = target
            .CreateSolidColorBrush(&color_f(Color::TRANSPARENT), None)
            .ok()?;

        let text = graphics.text_for(
            prepared.scene.metrics.text_dpi,
            prepared.scene.typography.as_ref(),
        );
        let ctx = DrawContext {
            graphics: &graphics,
            text: &text,
            target: &target,
            brush: &brush,
        };
        let mut scratch = Painter::new();
        scratch.backdrop.prepare(&target, frame.backdrop);
        scratch.mask_icons(&target, prepared);

        target.BeginDraw();
        target.SetTransform(&Matrix3x2::identity());
        target.Clear(Some(&color_f(Color::TRANSPARENT)));
        scratch.draw_scene(ctx, prepared, frame, (width as f32, height as f32));
        target.EndDraw(None, None).ok()?;

        let mut bytes = vec![0u8; w as usize * h as usize * 4];
        bitmap
            .CopyPixels(std::ptr::null(), w * 4, &mut bytes)
            .ok()?;
        let pixels = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect();
        let title_height = if prepared.scene.chrome {
            prepared.scene.title_height.clamp(0, height)
        } else {
            0
        };
        let title_right_keep = if !prepared.scene.chrome || prepared.scene.title_tabs.is_some() {
            0
        } else if let Some(button) = prepared.scene.fold_button {
            (width - button.rect.x + 4).clamp(0, width)
        } else if prepared.scene.locked {
            (title_height + 4).clamp(0, width)
        } else {
            frame.radius.max(12).clamp(0, width)
        };
        Some(Snapshot {
            width,
            height,
            title_height,
            title_right_keep,
            corner_radius: frame.radius as f32,
            pixels,
        })
    }
}
