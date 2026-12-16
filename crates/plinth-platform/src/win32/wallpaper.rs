//! Shared per-monitor blurred wallpaper cache for Mica backdrops (ROADMAP D34).
//!
//! Reads each monitor's wallpaper and placement via `IDesktopWallpaper`, bakes
//! a 1/4-resolution Gaussian-blurred premultiplied BGRA pixel buffer once per
//! wallpaper or display change, and keeps zero persistent COM objects in the
//! cache so every render target uploads its own GPU bitmap safely.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use plinth_core::geometry::Rect;
use plinth_core::theme::Color;
use windows::Win32::Foundation::{GENERIC_READ, POINT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BORDER_MODE_HARD, D2D1_COLOR_F,
    D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1_BITMAP_BRUSH_PROPERTIES1, D2D1_BITMAP_OPTIONS,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_EXTEND_MODE_WRAP,
    D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED, D2D1_GAUSSIANBLUR_PROP_BORDER_MODE,
    D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_MAP_OPTIONS_READ, D2D1_PROPERTY_TYPE_ENUM,
    D2D1_PROPERTY_TYPE_FLOAT, ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Image,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{
    DWPOS_CENTER, DWPOS_FILL, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH, DWPOS_TILE, DesktopWallpaper,
    IDesktopWallpaper,
};
use windows::core::{Interface, PCWSTR, PWSTR};
use windows_numerics::Matrix3x2;

use crate::error::PlatformError;
use crate::render::d2d;
use crate::render::wallpaper::{
    WALLPAPER_SCALE, WallpaperDraw, WallpaperPosition, baked_size, colorref_to_color,
    compute_placement, virtual_screen_rect,
};
use crate::win32::system::transparency_enabled;

/// Gaussian blur standard deviation in 1/4-resolution pixels at 96 DPI
/// (equivalent to 60 px full-res blur for smooth Mica color diffusion).
const MICA_BLUR_RADIUS_QUARTER: f32 = 15.0;

/// One monitor's baked 1/4-resolution blurred wallpaper buffer.
pub(crate) struct BakedMonitor {
    pub(crate) rect: Rect,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<u8>,
}

/// CPU-backed snapshot of all monitor wallpaper buffers at `generation`.
pub(crate) struct WallpaperCache {
    pub(crate) generation: u64,
    pub(crate) bg_color: Color,
    pub(crate) monitors: Vec<BakedMonitor>,
}

thread_local! {
    static GENERATION: Cell<u64> = const { Cell::new(1) };
    static CACHE: RefCell<Option<Rc<WallpaperCache>>> = const { RefCell::new(None) };
}

/// Returns the cached wallpaper buffers when Windows' Transparency effects are
/// enabled, baking them lazily once per wallpaper or display change.
pub(crate) fn snapshot() -> Option<Rc<WallpaperCache>> {
    if transparency_enabled() == Some(false) {
        return None;
    }
    snapshot_with(read_wallpaper).unwrap_or_else(|error| {
        tracing::debug!(%error, "wallpaper blur bake unavailable; falling back to tint");
        None
    })
}

fn snapshot_with(
    read: impl FnOnce() -> Result<WallpaperSource, PlatformError>,
) -> Result<Option<Rc<WallpaperCache>>, PlatformError> {
    let cached = || CACHE.with(|cell| cell.borrow().clone());
    if let Some(existing) = cached() {
        return Ok(Some(existing));
    }
    let generation = GENERATION.with(Cell::get);
    let source = read();
    // The shell can pump WM_PAINT during the read. Reuse a nested paint's
    // bake and never publish a snapshot invalidated during the call.
    if let Some(existing) = cached() {
        return Ok(Some(existing));
    }
    if generation != GENERATION.with(Cell::get) {
        return Ok(None);
    }
    let baked = Rc::new(bake_all(source?, generation)?);
    CACHE.with(|cell| *cell.borrow_mut() = Some(baked.clone()));
    Ok(Some(baked))
}

/// Drops the cached wallpaper buffers and advances the generation so the next
/// Mica paint reloads them from Windows.
pub(crate) fn invalidate() {
    CACHE.with(|cell| *cell.borrow_mut() = None);
    GENERATION.with(|generation| generation.set(generation.get().wrapping_add(1).max(1)));
}

struct WallpaperSource {
    position: WallpaperPosition,
    bg_color: Color,
    monitors: Vec<(Rect, u32, String)>,
}

fn read_wallpaper() -> Result<WallpaperSource, PlatformError> {
    // SAFETY: `IDesktopWallpaper` and `GetDpiForMonitor` run on the UI STA
    // thread; every returned `PWSTR` is freed immediately via `take_pwstr`.
    unsafe {
        let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let position = match dw.GetPosition().unwrap_or(DWPOS_FILL) {
            DWPOS_CENTER => WallpaperPosition::Center,
            DWPOS_TILE => WallpaperPosition::Tile,
            DWPOS_STRETCH => WallpaperPosition::Stretch,
            DWPOS_FIT => WallpaperPosition::Fit,
            DWPOS_SPAN => WallpaperPosition::Span,
            _ => WallpaperPosition::Fill,
        };
        let bg = dw.GetBackgroundColor().map(|c| c.0).unwrap_or(0);
        let mut raw = Vec::new();
        for index in 0..dw.GetMonitorDevicePathCount().unwrap_or(0) {
            let Ok(id_ptr) = dw.GetMonitorDevicePathAt(index) else {
                continue;
            };
            let id_wide: Vec<u16> = take_pwstr(id_ptr).encode_utf16().chain(Some(0)).collect();
            let Ok(r) = dw.GetMonitorRECT(PCWSTR(id_wide.as_ptr())) else {
                continue;
            };
            let rect = Rect::new(
                r.left,
                r.top,
                (r.right - r.left).max(0),
                (r.bottom - r.top).max(0),
            );
            if rect.is_empty() {
                continue;
            }
            let path = dw
                .GetWallpaper(PCWSTR(id_wide.as_ptr()))
                .map(take_pwstr)
                .unwrap_or_default();
            let mut x = 0;
            let mut y = 0;
            let mon = MonitorFromPoint(
                POINT {
                    x: rect.x + rect.width / 2,
                    y: rect.y + rect.height / 2,
                },
                MONITOR_DEFAULTTONEAREST,
            );
            let dpi = if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y).is_ok() && x != 0
            {
                x
            } else {
                96
            };
            raw.push((rect, dpi, path));
        }
        Ok(WallpaperSource {
            position,
            bg_color: colorref_to_color(bg),
            monitors: raw,
        })
    }
}

fn bake_all(source: WallpaperSource, generation: u64) -> Result<WallpaperCache, PlatformError> {
    let WallpaperSource {
        position,
        bg_color,
        monitors: raw,
    } = source;
    let has_image = raw.iter().any(|(_, _, path)| !path.is_empty());
    if !has_image {
        return Ok(WallpaperCache {
            generation,
            bg_color,
            monitors: Vec::new(),
        });
    }

    let rects: Vec<Rect> = raw.iter().map(|(rect, ..)| *rect).collect();
    let vscreen = virtual_screen_rect(&rects);
    let device = d2d::create_device()?;
    // SAFETY: `device` is a live Direct2D device on this thread; WIC and the
    // device context are used and dropped strictly within `bake_all`.
    let (ctx, wic): (ID2D1DeviceContext, IWICImagingFactory) = unsafe {
        let ctx = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        ctx.SetDpi(96.0, 96.0);
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        (ctx, wic)
    };

    let target = BakeTarget {
        ctx: &ctx,
        wic: &wic,
        position,
        bg: bg_color,
        vscreen,
    };
    let mut monitors = Vec::new();
    for (rect, dpi, path) in raw {
        if path.is_empty() {
            continue;
        }
        match bake_monitor(&target, &path, rect, dpi) {
            Ok(baked) => monitors.push(baked),
            Err(error) => {
                tracing::debug!(%error, path, "failed to bake wallpaper blur for monitor");
            }
        }
    }

    Ok(WallpaperCache {
        generation,
        bg_color,
        monitors,
    })
}

struct BakeTarget<'a> {
    ctx: &'a ID2D1DeviceContext,
    wic: &'a IWICImagingFactory,
    position: WallpaperPosition,
    bg: Color,
    vscreen: Rect,
}
fn bake_monitor(
    target: &BakeTarget<'_>,
    path: &str,
    monitor: Rect,
    dpi: u32,
) -> Result<BakedMonitor, PlatformError> {
    let BakeTarget {
        ctx,
        wic,
        position,
        bg,
        vscreen,
    } = *target;
    let (bw, bh) = baked_size(monitor);
    let bg_f = D2D1_COLOR_F {
        r: bg.r as f32 / 255.0,
        g: bg.g as f32 / 255.0,
        b: bg.b as f32 / 255.0,
        a: 1.0,
    };
    let wide_path: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let inv_scale = 1.0 / WALLPAPER_SCALE as f32;

    // SAFETY: `ctx`, `wic`, and all created bitmaps live on this thread and
    // stay valid across each BeginDraw/EndDraw and the final Map/Unmap.
    unsafe {
        let decoder = wic.CreateDecoderFromFilename(
            PCWSTR(wide_path.as_ptr()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = decoder.GetFrame(0)?;
        let (mut iw, mut ih) = (0u32, 0u32);
        frame.GetSize(&mut iw, &mut ih)?;
        let converter = wic.CreateFormatConverter()?;
        converter.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeMedianCut,
        )?;
        let raw_bmp = ctx.CreateBitmapFromWicBitmap(&converter, None)?;

        let placed = create_bitmap(ctx, bw, bh, D2D1_BITMAP_OPTIONS_TARGET)?;
        let blurred = create_bitmap(ctx, bw, bh, D2D1_BITMAP_OPTIONS_TARGET)?;
        let readback = create_bitmap(
            ctx,
            bw,
            bh,
            D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        )?;

        ctx.SetTarget(Some(&placed.cast::<ID2D1Image>()?));
        ctx.BeginDraw();
        ctx.SetTransform(&Matrix3x2::scale(inv_scale, inv_scale));
        ctx.Clear(Some(&bg_f));
        match compute_placement(position, (iw, ih), monitor, vscreen) {
            WallpaperDraw::Single(r) => {
                ctx.DrawBitmap(
                    &raw_bmp,
                    Some(&D2D_RECT_F {
                        left: r[0],
                        top: r[1],
                        right: r[2],
                        bottom: r[3],
                    }),
                    1.0,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    None,
                    None,
                );
            }
            WallpaperDraw::Tiled { offset_x, offset_y } => {
                let props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                    extendModeX: D2D1_EXTEND_MODE_WRAP,
                    extendModeY: D2D1_EXTEND_MODE_WRAP,
                    interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
                };
                let brush = ctx.CreateBitmapBrush(&raw_bmp, Some(&props), None)?;
                brush.SetTransform(&Matrix3x2::translation(offset_x, offset_y));
                ctx.FillRectangle(
                    &D2D_RECT_F {
                        left: 0.0,
                        top: 0.0,
                        right: monitor.width as f32,
                        bottom: monitor.height as f32,
                    },
                    &brush,
                );
            }
        }
        ctx.SetTransform(&Matrix3x2::identity());
        let placed_res = ctx.EndDraw(None, None);
        ctx.SetTarget(None::<&ID2D1Image>);
        placed_res?;

        let blur = ctx.CreateEffect(&CLSID_D2D1GaussianBlur)?;
        blur.SetInput(0, &placed, true);
        let radius = MICA_BLUR_RADIUS_QUARTER * (dpi as f32 / 96.0);
        blur.SetValue(
            D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
            D2D1_PROPERTY_TYPE_FLOAT,
            &radius.to_le_bytes(),
        )?;
        blur.SetValue(
            D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
            D2D1_PROPERTY_TYPE_ENUM,
            &(D2D1_BORDER_MODE_HARD.0 as u32).to_le_bytes(),
        )?;
        blur.SetValue(
            D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32,
            D2D1_PROPERTY_TYPE_ENUM,
            &(D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED.0 as u32).to_le_bytes(),
        )?;

        ctx.SetTarget(Some(&blurred.cast::<ID2D1Image>()?));
        ctx.BeginDraw();
        ctx.Clear(Some(&bg_f));
        ctx.DrawImage(
            &blur.GetOutput()?,
            None,
            None,
            D2D1_INTERPOLATION_MODE_LINEAR,
            D2D1_COMPOSITE_MODE_SOURCE_OVER,
        );
        let blur_res = ctx.EndDraw(None, None);
        ctx.SetTarget(None::<&ID2D1Image>);
        blur_res?;

        readback.CopyFromBitmap(None, &blurred, None)?;
        let map = readback.Map(D2D1_MAP_OPTIONS_READ)?;
        let row_bytes = bw as usize * 4;
        let mut pixels = vec![0u8; row_bytes * bh as usize];
        for row in 0..bh as usize {
            let src = map.bits.add(row * map.pitch as usize);
            std::ptr::copy_nonoverlapping(src, pixels[row * row_bytes..].as_mut_ptr(), row_bytes);
        }
        readback.Unmap()?;

        Ok(BakedMonitor {
            rect: monitor,
            width: bw,
            height: bh,
            pixels,
        })
    }
}

fn create_bitmap(
    ctx: &ID2D1DeviceContext,
    w: u32,
    h: u32,
    options: D2D1_BITMAP_OPTIONS,
) -> windows::core::Result<ID2D1Bitmap1> {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        ..Default::default()
    };
    // SAFETY: `props` is a valid bitmap descriptor with `w, h >= 1`.
    unsafe {
        ctx.CreateBitmap(
            D2D_SIZE_U {
                width: w.max(1),
                height: h.max(1),
            },
            None,
            0,
            &props,
        )
    }
}

fn take_pwstr(ptr: PWSTR) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: COM allocated `ptr` with `CoTaskMemAlloc` via `IDesktopWallpaper`.
    unsafe {
        let s = ptr.to_string().unwrap_or_default();
        CoTaskMemFree(Some(ptr.0.cast()));
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_wallpaper() -> WallpaperSource {
        WallpaperSource {
            position: WallpaperPosition::Fill,
            bg_color: Color::rgb(12, 34, 56),
            monitors: Vec::new(),
        }
    }

    #[test]
    fn nested_mica_paints_share_one_bake() {
        invalidate();
        let mut nested = None;
        let outer = snapshot_with(|| {
            nested = snapshot_with(|| Ok(solid_wallpaper()))?;
            Ok(solid_wallpaper())
        })
        .unwrap()
        .unwrap();
        assert!(Rc::ptr_eq(&outer, &nested.unwrap()));
        invalidate();
    }

    #[test]
    fn invalidation_during_a_shell_read_discards_the_stale_wallpaper() {
        invalidate();
        let stale = snapshot_with(|| {
            invalidate();
            Ok(solid_wallpaper())
        })
        .unwrap();
        assert!(stale.is_none());
        assert!(CACHE.with(|cell| cell.borrow().is_none()));
    }

    #[test]
    fn invalidate_clears_cache_and_advances_generation() {
        let before = GENERATION.with(Cell::get);
        invalidate();
        let after = GENERATION.with(Cell::get);
        assert_eq!(after, before.wrapping_add(1).max(1));
        assert!(CACHE.with(|cell| cell.borrow().is_none()));
    }
}
