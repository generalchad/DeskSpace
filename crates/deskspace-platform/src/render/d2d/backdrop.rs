//! Space backdrop painting: Windows 11 Acrylic frosted grain + luminosity,
//! clean Blur, and wallpaper-sampled Mica (`Backdrop::Wallpaper`).

use std::mem::ManuallyDrop;

use deskspace_core::geometry::Rect;
use deskspace_core::theme::{Backdrop, Color};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_BRUSH_PROPERTIES,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    D2D1_EXTEND_MODE_WRAP, D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS, D2D1_ROUNDED_RECT,
    ID2D1Bitmap, ID2D1BitmapBrush, ID2D1Layer, ID2D1RenderTarget,
};
use windows_numerics::Matrix3x2;

use crate::render::wallpaper::slice_rects;
use crate::win32::wallpaper::WallpaperCache;

use super::geometry::{bitmap_properties, color_f, fill_rounded, rect_f};
use super::{DrawContext, PaintFrame, Painter};

const NOISE_SIDE: u32 = 256;
/// Subtle frosted grain alpha (out of 255) layered onto Acrylic on Composition.
const ACRYLIC_NOISE_ALPHA: u8 = 7;
/// Light/dark luminosity stabilization veils for Acrylic and Mica.
const ACRYLIC_DARK_VEIL: Color = Color::rgba(0x20, 0x20, 0x20, 38);
const ACRYLIC_LIGHT_VEIL: Color = Color::rgba(0xF3, 0xF3, 0xF3, 46);
const MICA_DARK_VEIL: Color = Color::rgba(0x20, 0x20, 0x20, 135);
const MICA_LIGHT_VEIL: Color = Color::rgba(0xF3, 0xF3, 0xF3, 165);

/// Per-painter GPU resources for Acrylic noise and Mica monitor bitmaps.
#[derive(Default)]
pub(super) struct BackdropCache {
    noise: Option<ID2D1BitmapBrush>,
    layer: Option<ID2D1Layer>,
    wallpaper_gen: u64,
    wallpapers: Vec<(Rect, (u32, u32), ID2D1Bitmap)>,
}

impl BackdropCache {
    pub(super) fn release(&mut self) {
        self.noise = None;
        self.layer = None;
        self.wallpaper_gen = 0;
        self.wallpapers.clear();
    }

    fn noise_brush(&mut self, target: &ID2D1RenderTarget) -> Option<ID2D1BitmapBrush> {
        if let Some(brush) = &self.noise {
            return Some(brush.clone());
        }
        let pixels = make_noise_pixels();
        // SAFETY: `pixels` contains `NOISE_SIDE * NOISE_SIDE * 4` premultiplied
        // BGRA bytes; `target` is live and copies the bytes on CreateBitmap.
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
                        interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    }),
                    None,
                )
                .ok()?
        };
        self.noise = Some(brush.clone());
        Some(brush)
    }

    fn layer(&mut self, target: &ID2D1RenderTarget) -> Option<ID2D1Layer> {
        if let Some(layer) = &self.layer {
            return Some(layer.clone());
        }
        // SAFETY: `target` is a live Direct2D render target on this thread.
        let layer = unsafe { target.CreateLayer(None) }.ok()?;
        self.layer = Some(layer.clone());
        Some(layer)
    }

    fn sync_wallpapers(&mut self, target: &ID2D1RenderTarget, cache: &WallpaperCache) {
        if self.wallpaper_gen == cache.generation {
            return;
        }
        self.wallpapers.clear();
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
                self.wallpapers
                    .push((mon.rect, (mon.width, mon.height), bitmap));
            }
        }
        self.wallpaper_gen = cache.generation;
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
        tint: Color,
        whole: D2D_RECT_F,
        radius: f32,
        size: (f32, f32),
    ) {
        let DrawContext { target, brush, .. } = ctx;
        // SAFETY: caller is inside BeginDraw/EndDraw on `target`.
        unsafe {
            match frame.backdrop {
                Backdrop::Acrylic if !frame.opaque && frame.composed => {
                    let veil = if frame.dark {
                        ACRYLIC_DARK_VEIL
                    } else {
                        ACRYLIC_LIGHT_VEIL
                    };
                    fill_rounded(target, brush, whole, radius, veil);
                    fill_rounded(target, brush, whole, radius, tint);
                    if let Some(noise) = self.backdrop.noise_brush(target) {
                        if radius > 0.0 {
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
                    if let Some(cache) = crate::win32::wallpaper::snapshot() {
                        self.draw_mica(ctx, frame, tint, radius, size, &cache);
                    } else if !frame.opaque {
                        fill_rounded(target, brush, whole, radius, tint.with_alpha(255));
                    }
                }
                Backdrop::Acrylic | Backdrop::Blur | Backdrop::Solid | Backdrop::Clear => {
                    if !frame.opaque {
                        fill_rounded(target, brush, whole, radius, tint);
                    }
                }
            }
        }
    }

    /// # Safety
    /// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
    unsafe fn draw_mica(
        &mut self,
        ctx: DrawContext,
        frame: PaintFrame,
        tint: Color,
        radius: f32,
        (width, height): (f32, f32),
        cache: &WallpaperCache,
    ) {
        let DrawContext {
            graphics,
            target,
            brush,
            ..
        } = ctx;
        let whole = rect_f(0.0, 0.0, width, height);
        self.backdrop.sync_wallpapers(target, cache);
        let win_rect = Rect::new(
            frame.screen_origin.x,
            frame.screen_origin.y,
            width.round().max(1.0) as i32,
            height.round().max(1.0) as i32,
        );

        // SAFETY: caller is inside BeginDraw/EndDraw on `target`.
        unsafe {
            let pushed = if radius > 0.0
                && let Some(layer) = self.backdrop.layer(target)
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
                target.PushLayer(&params, &layer);
                drop(ManuallyDrop::into_inner(params.geometricMask));
                drop(ManuallyDrop::into_inner(params.opacityBrush));
                true
            } else {
                false
            };

            brush.SetColor(&color_f(cache.bg_color));
            target.FillRectangle(&whole, brush);
            for (mon_rect, bmp_size, bmp) in &self.backdrop.wallpapers {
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

fn make_noise_pixels() -> Vec<u8> {
    let mut pixels = vec![0u8; (NOISE_SIDE * NOISE_SIDE * 4) as usize];
    let mut state: u32 = 0x9E37_79B9;
    for chunk in pixels.as_chunks_mut::<4>().0 {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let v = if (state & 1) == 0 {
            ACRYLIC_NOISE_ALPHA
        } else {
            0
        };
        chunk.copy_from_slice(&[v, v, v, ACRYLIC_NOISE_ALPHA]);
    }
    pixels
}
