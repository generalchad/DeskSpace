//! Space backdrop painting: Windows 11 Acrylic frosted grain + luminosity,
//! clean Blur, and wallpaper-sampled Mica (`Backdrop::Wallpaper`).

use std::mem::ManuallyDrop;

use plinth_core::geometry::Rect;
use plinth_core::theme::{Backdrop, Color, CornerRounding};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_BRUSH_PROPERTIES,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BRUSH_PROPERTIES, D2D1_EXTEND_MODE_WRAP,
    D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS, D2D1_ROUNDED_RECT, ID2D1Bitmap,
    ID2D1BitmapBrush, ID2D1Layer, ID2D1RenderTarget,
};
use windows_numerics::{Matrix3x2, Vector2};

use crate::render::wallpaper::slice_rects;
use crate::win32::wallpaper;

use super::frame::{fill_body_shape, fill_linear_gradient};
use super::geometry::{bitmap_properties, color_f, fill_rounded, rect_f};
use super::{DrawContext, ID2D1SolidColorBrush, PaintFrame, Painter};
use crate::render::SpaceScene;

const NOISE_SIDE: u32 = 256;
/// Floating-point brush opacity for the Acrylic frosted micro-texture,
/// keeping grain subtle enough to smooth banding without visible static.
const ACRYLIC_NOISE_OPACITY: f32 = 0.015;
/// Light/dark luminosity stabilization veils for Acrylic and Mica.
const ACRYLIC_DARK_VEIL: Color = Color::rgba(0x20, 0x20, 0x20, 38);
const ACRYLIC_LIGHT_VEIL: Color = Color::rgba(0xF3, 0xF3, 0xF3, 46);
const MICA_DARK_VEIL: Color = Color::rgba(0x20, 0x20, 0x20, 135);
const MICA_LIGHT_VEIL: Color = Color::rgba(0xF3, 0xF3, 0xF3, 165);

/// Per-painter GPU resources for Acrylic noise and Mica monitor bitmaps.
#[derive(Default)]
pub(super) struct BackdropCache {
    noise: Option<ID2D1BitmapBrush>,
    mica: Option<Mica>,
}

struct Mica {
    layer: Option<ID2D1Layer>,
    generation: u64,
    bg_color: Color,
    wallpapers: Vec<(Rect, (u32, u32), ID2D1Bitmap)>,
}

impl BackdropCache {
    pub(super) fn release(&mut self) {
        self.noise = None;
        self.mica = None;
    }

    fn noise_brush(&mut self, target: &ID2D1RenderTarget) -> Option<ID2D1BitmapBrush> {
        if let Some(brush) = &self.noise {
            return Some(brush.clone());
        }
        let pixels = make_noise_pixels();
        // SAFETY: `pixels` contains `NOISE_SIDE * NOISE_SIDE * 4` opaque
        // premultiplied BGRA bytes; `target` is live and copies the bytes on
        // CreateBitmap.
        let brush = unsafe {
            let bitmap = target
                .CreateBitmap(
                    D2D_SIZE_U {
                        width: NOISE_SIDE,
                        height: NOISE_SIDE,
                    },
                    Some(pixels.as_ptr().cast()),
                    NOISE_SIDE * 4,
                    &bitmap_properties(),
                )
                .ok()?;
            target
                .CreateBitmapBrush(
                    &bitmap,
                    Some(&D2D1_BITMAP_BRUSH_PROPERTIES {
                        extendModeX: D2D1_EXTEND_MODE_WRAP,
                        extendModeY: D2D1_EXTEND_MODE_WRAP,
                        interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    }),
                    Some(&D2D1_BRUSH_PROPERTIES {
                        opacity: ACRYLIC_NOISE_OPACITY,
                        transform: Matrix3x2::identity(),
                    }),
                )
                .ok()?
        };
        self.noise = Some(brush.clone());
        Some(brush)
    }

    /// Query the shell before BeginDraw. Creating IDesktopWallpaper can dispatch
    /// another space's WM_PAINT, and two active draws on one composition
    /// graphics device fail with 0x80131509.
    /// https://learn.microsoft.com/en-us/windows/apps/develop/composition/composition-native-interop
    pub(super) fn prepare(&mut self, target: &ID2D1RenderTarget, backdrop: Backdrop) {
        if backdrop != Backdrop::Wallpaper {
            return;
        }
        let Some(cache) = wallpaper::snapshot() else {
            self.mica = None;
            return;
        };
        if self
            .mica
            .as_ref()
            .is_some_and(|mica| mica.generation == cache.generation)
        {
            return;
        }
        let mut wallpapers = Vec::with_capacity(cache.monitors.len());
        for mon in &cache.monitors {
            if mon.width == 0 || mon.height == 0 || mon.pixels.is_empty() {
                continue;
            }
            // SAFETY: `mon.pixels` has `mon.width * mon.height * 4` premultiplied
            // BGRA bytes; `target` copies them synchronously into a GPU bitmap.
            let bitmap = unsafe {
                target.CreateBitmap(
                    D2D_SIZE_U {
                        width: mon.width,
                        height: mon.height,
                    },
                    Some(mon.pixels.as_ptr().cast()),
                    mon.width * 4,
                    &bitmap_properties(),
                )
            };
            if let Ok(bitmap) = bitmap {
                wallpapers.push((mon.rect, (mon.width, mon.height), bitmap));
            }
        }
        self.mica = Some(Mica {
            layer: None,
            generation: cache.generation,
            bg_color: cache.bg_color,
            wallpapers,
        });
    }
}

impl Painter {
    /// Paints the space's backdrop material inside `whole` with corner `radius`.
    ///
    /// # Safety
    /// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
    pub(super) unsafe fn draw_backdrop(
        &mut self,
        ctx: DrawContext,
        frame: PaintFrame,
        scene: &SpaceScene,
        whole: D2D_RECT_F,
        radius: f32,
        size: (f32, f32),
    ) {
        let DrawContext { target, brush, .. } = ctx;
        let tint = scene.tint;
        let rounding = scene.style.corner_rounding;
        let surface_sheen = scene.style.surface_sheen;
        // SAFETY: caller is inside BeginDraw/EndDraw on `target`.
        unsafe {
            match frame.backdrop {
                Backdrop::Acrylic if !frame.opaque && frame.composed => {
                    let veil = if frame.dark {
                        ACRYLIC_DARK_VEIL
                    } else {
                        ACRYLIC_LIGHT_VEIL
                    };
                    fill_body_shape(target, brush, whole, radius, rounding, veil);
                    fill_body_shape(target, brush, whole, radius, rounding, tint);
                    if let Some(noise) = self.backdrop.noise_brush(target) {
                        if radius > 0.0 && rounding == CornerRounding::All {
                            target.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: whole,
                                    radiusX: radius,
                                    radiusY: radius,
                                },
                                &noise,
                            );
                        } else {
                            target.FillRectangle(&whole, &noise);
                        }
                    }
                }
                Backdrop::Wallpaper => {
                    if let Some(mica) = &mut self.backdrop.mica {
                        mica.draw(ctx, frame, tint, radius, size);
                    } else if !frame.opaque {
                        fill_body_shape(
                            target,
                            brush,
                            whole,
                            radius,
                            rounding,
                            tint.with_alpha(255),
                        );
                    }
                }
                Backdrop::Acrylic | Backdrop::Blur | Backdrop::Solid | Backdrop::Clear => {
                    if !frame.opaque {
                        fill_body_shape(target, brush, whole, radius, rounding, tint);
                    }
                }
            }
            if surface_sheen > 0 && frame.backdrop != Backdrop::Clear {
                draw_aero_sheen(target, brush, whole, surface_sheen);
            }
        }
    }
}

impl Mica {
    fn layer(&mut self, target: &ID2D1RenderTarget) -> Option<&ID2D1Layer> {
        if self.layer.is_none() {
            // SAFETY: `target` is a live Direct2D render target on this thread.
            self.layer = unsafe { target.CreateLayer(None) }.ok();
        }
        self.layer.as_ref()
    }

    /// # Safety
    /// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
    unsafe fn draw(
        &mut self,
        ctx: DrawContext,
        frame: PaintFrame,
        tint: Color,
        radius: f32,
        (width, height): (f32, f32),
    ) {
        let DrawContext {
            graphics,
            target,
            brush,
            ..
        } = ctx;
        let whole = rect_f(0.0, 0.0, width, height);
        let win_rect = Rect::new(
            frame.screen_origin.x,
            frame.screen_origin.y,
            width.round().max(1.0) as i32,
            height.round().max(1.0) as i32,
        );

        // SAFETY: caller is inside BeginDraw/EndDraw on `target`.
        unsafe {
            let pushed = if radius > 0.0
                && let Some(layer) = self.layer(target)
                && let Ok(geom) = graphics
                    .d2d
                    .CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                        rect: whole,
                        radiusX: radius,
                        radiusY: radius,
                    }) {
                let params = D2D1_LAYER_PARAMETERS {
                    contentBounds: whole,
                    geometricMask: ManuallyDrop::new(Some(geom.into())),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: 1.0,
                    opacityBrush: ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS_NONE,
                };
                target.PushLayer(&params, layer);
                drop(ManuallyDrop::into_inner(params.geometricMask));
                drop(ManuallyDrop::into_inner(params.opacityBrush));
                true
            } else {
                false
            };

            brush.SetColor(&color_f(self.bg_color));
            target.FillRectangle(&whole, brush);
            for (mon_rect, bmp_size, bmp) in &self.wallpapers {
                let Some((dst, src)) = slice_rects(win_rect, *mon_rect, *bmp_size) else {
                    continue;
                };
                target.DrawBitmap(
                    bmp,
                    Some(&rect_f(dst[0], dst[1], dst[2], dst[3])),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    Some(&rect_f(src[0], src[1], src[2], src[3])),
                );
            }

            if pushed {
                target.PopLayer();
            }

            let veil = if frame.dark {
                MICA_DARK_VEIL
            } else {
                MICA_LIGHT_VEIL
            };
            fill_rounded(target, brush, whole, radius, veil);
            fill_rounded(target, brush, whole, radius, tint);
        }
    }
}

fn next_byte(state: &mut u32) -> u8 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state >> 24) as u8
}

fn make_noise_pixels() -> Vec<u8> {
    let side = NOISE_SIDE as usize;
    let mask = side - 1;
    let mut raw = vec![0.0f32; side * side];
    let mut state: u32 = 0x9E37_79B9;
    for sample in &mut raw {
        // Sum 4 uniform bytes (Irwin-Hall) for a bell-shaped distribution
        // centered at 0 without external RNG dependencies.
        let sum = u32::from(next_byte(&mut state))
            + u32::from(next_byte(&mut state))
            + u32::from(next_byte(&mut state))
            + u32::from(next_byte(&mut state));
        *sample = sum as f32 / (4.0 * 255.0) - 0.5;
    }

    let mut pixels = vec![0u8; side * side * 4];
    for y in 0..side {
        for x in 0..side {
            let mut neighbor_sum = 0.0f32;
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = (x as isize + dx) as usize & mask;
                    let ny = (y as isize + dy) as usize & mask;
                    neighbor_sum += raw[ny * side + nx];
                }
            }
            let hp = raw[y * side + x] - neighbor_sum / 8.0;
            let v = (128.0 + hp * 255.0).round().clamp(0.0, 255.0) as u8;
            let offset = (y * side + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[v, v, v, 255]);
        }
    }
    pixels
}

unsafe fn draw_aero_sheen(
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    whole: D2D_RECT_F,
    sheen: u8,
) {
    let alpha_peak = ((f32::from(sheen.min(100)) / 100.0) * 115.0).round() as u8;
    if alpha_peak == 0 {
        return;
    }
    let width = whole.right - whole.left;
    let height = whole.bottom - whole.top;
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    // Soft skylight wash plus diagonal Vista Aero glass reflections.
    let end = Vector2::new(whole.left + width * 0.72, whole.top + height * 0.65);
    // SAFETY: caller guarantees `BeginDraw`/`EndDraw`.
    unsafe {
        target.PushAxisAlignedClip(&whole, D2D1_ANTIALIAS_MODE_ALIASED);
        fill_linear_gradient(
            target,
            brush,
            Vector2::new(whole.left, whole.top),
            Vector2::new(whole.left, whole.top + height * 0.45),
            &[
                (0.0, Color::rgba(255, 255, 255, alpha_peak / 3)),
                (1.0, Color::rgba(255, 255, 255, 0)),
            ],
            whole,
        );
        fill_linear_gradient(
            target,
            brush,
            Vector2::new(whole.left, whole.top),
            end,
            &[
                (0.0, Color::rgba(255, 255, 255, alpha_peak / 2)),
                (0.26, Color::rgba(255, 255, 255, alpha_peak)),
                (0.42, Color::rgba(255, 255, 255, 0)),
                (0.58, Color::rgba(255, 255, 255, (alpha_peak * 2) / 3)),
                (0.75, Color::rgba(255, 255, 255, 0)),
            ],
            whole,
        );
        target.PopAxisAlignedClip();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acrylic_noise_is_opaque_grayscale_and_deterministic() {
        let first = make_noise_pixels();
        let second = make_noise_pixels();
        assert_eq!(first.len(), (NOISE_SIDE * NOISE_SIDE * 4) as usize);
        assert_eq!(first, second);
        for chunk in first.as_chunks::<4>().0 {
            assert_eq!(chunk[0], chunk[1]);
            assert_eq!(chunk[1], chunk[2]);
            assert_eq!(chunk[3], 255);
        }
    }

    #[test]
    fn acrylic_noise_is_centered_continuous_and_subtle() {
        let pixels = make_noise_pixels();
        let side = NOISE_SIDE as usize;
        let grays: Vec<u8> = pixels.as_chunks::<4>().0.iter().map(|c| c[0]).collect();

        let n = grays.len() as f64;
        let mean = grays.iter().map(|&v| f64::from(v)).sum::<f64>() / n;
        assert!(
            (126.0..=130.0).contains(&mean),
            "expected mean near 128, got {mean}"
        );

        let mut seen = [false; 256];
        for &v in &grays {
            seen[usize::from(v)] = true;
        }
        let distinct = seen.iter().filter(|&&b| b).count();
        assert!(
            distinct >= 100,
            "expected continuous grayscale (>= 100 levels), got {distinct}"
        );

        let var = grays
            .iter()
            .map(|&v| {
                let d = f64::from(v) - mean;
                d * d
            })
            .sum::<f64>()
            / n;
        let std_dev = var.sqrt();
        let blended_std_dev = std_dev * f64::from(ACRYLIC_NOISE_OPACITY);
        assert!(
            (0.2..=0.8).contains(&blended_std_dev),
            "expected blended std-dev in 0.2..=0.8, got {blended_std_dev}"
        );

        let mut block_means = Vec::with_capacity((side / 4) * (side / 4));
        for by in (0..side).step_by(4) {
            for bx in (0..side).step_by(4) {
                let mut sum = 0.0f64;
                for dy in 0..4 {
                    for dx in 0..4 {
                        sum += f64::from(grays[(by + dy) * side + (bx + dx)]);
                    }
                }
                block_means.push(sum / 16.0);
            }
        }
        let bm_mean = block_means.iter().sum::<f64>() / block_means.len() as f64;
        let bm_std = (block_means
            .iter()
            .map(|&m| (m - bm_mean) * (m - bm_mean))
            .sum::<f64>()
            / block_means.len() as f64)
            .sqrt();
        assert!(
            bm_std < std_dev * 0.25,
            "expected 4x4 block std-dev ({bm_std}) < 0.25 * pixel std-dev ({std_dev})"
        );
    }
}
