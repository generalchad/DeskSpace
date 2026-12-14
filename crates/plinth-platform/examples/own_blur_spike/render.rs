//! Direct2D wallpaper blur, Acrylic luminosity/tint/noise, and Composition surface drawing.

use std::mem::ManuallyDrop;
use std::time::Instant;

use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionDrawingSurface, CompositionGraphicsDevice, Compositor, ContainerVisual, SpriteVisual,
};
use windows::Win32::Foundation::{GENERIC_READ, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{
    CLSCTX_ALL, CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree,
};
use windows::Win32::System::WinRT::Composition::{
    ICompositionDrawingSurfaceInterop, ICompositorDesktopInterop, ICompositorInterop,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{
    DWPOS_CENTER, DWPOS_FILL, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH, DWPOS_TILE, DesktopWallpaper,
    IDesktopWallpaper,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
use windows::core::{Interface, PCWSTR, PWSTR, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use super::placement::{
    Position, RectI, WallpaperDraw, colorref_to_rgba, compute_placement, shown, shuffled,
};

const CORNER: f32 = 8.0;
const TITLE_H: f32 = 32.0;
const BLUR_RADIUS: f32 = 30.0;
const COLS: usize = 24;
const ROWS: usize = 16;
const FEATHER: f32 = 0.25;
const NOISE_SIDE: u32 = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Demo {
    Fade,
    Sweep,
    Dissolve,
}

struct MonitorWallpaper {
    rect: RectI,
    blurred: Option<ID2D1Bitmap1>,
}

struct Scratch {
    size: (u32, u32),
    backdrop: ID2D1Bitmap1,
    composed: ID2D1Bitmap1,
}

pub struct PaintState {
    pub dpi: u32,
    pub dark: bool,
    pub topmost: bool,
    pub running: Option<(Demo, u32)>,
}

pub struct Renderer {
    size: (u32, u32),
    order: Vec<usize>,
    position: Position,
    bg_color: D2D1_COLOR_F,
    monitors: Vec<MonitorWallpaper>,
    d2d_factory: ID2D1Factory1,
    bake_ctx: ID2D1DeviceContext,
    wic: IWICImagingFactory,
    title_format: IDWriteTextFormat,
    body_format: IDWriteTextFormat,
    noise_bmp: ID2D1Bitmap1,
    scratch: Option<Scratch>,
    root: ContainerVisual,
    sprite: SpriteVisual,
    surface_interop: ICompositionDrawingSurfaceInterop,
    _surface: CompositionDrawingSurface,
    _graphics: CompositionGraphicsDevice,
    _target: DesktopWindowTarget,
    _compositor: Compositor,
}

impl Renderer {
    pub fn new(window: HWND, size: (u32, u32)) -> Result<Self> {
        // SAFETY: creating D2D, WIC, DirectWrite, and offscreen context on this STA thread.
        let (d2d_factory, wic, bake_ctx, title_format, body_format) = unsafe {
            let f: ID2D1Factory1 = D2D1CreateFactory(
                D2D1_FACTORY_TYPE_SINGLE_THREADED,
                Some(&D2D1_FACTORY_OPTIONS::default()),
            )?;
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut d3d: Option<ID3D11Device> = None;
            for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
                if D3D11CreateDevice(
                    None,
                    driver,
                    Default::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut d3d),
                    None,
                    None,
                )
                .is_ok()
                {
                    break;
                }
            }
            let dev = f.CreateDevice(&d3d.expect("D3D11 device").cast::<IDXGIDevice>()?)?;
            let ctx = dev.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            ctx.SetDpi(96.0, 96.0);
            let tf = dw.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                13.0,
                w!(""),
            )?;
            tf.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let bf = dw.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                12.0,
                w!(""),
            )?;
            bf.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
            (f, wic, ctx, tf, bf)
        };
        let noise_bmp = make_noise_bitmap(&bake_ctx)?;
        let compositor = Compositor::new()?;
        let desktop_interop: ICompositorDesktopInterop = compositor.cast()?;
        // SAFETY: `window` is our live top-level popup window.
        let target = unsafe { desktop_interop.CreateDesktopWindowTarget(window, false)? };
        let comp_interop: ICompositorInterop = compositor.cast()?;
        // SAFETY: sharing `bake_ctx`'s Direct2D device with Composition.
        let graphics = unsafe { comp_interop.CreateGraphicsDevice(&bake_ctx.GetDevice()?)? };
        let root = compositor.CreateContainerVisual()?;
        root.SetSize(Vector2::new(size.0 as f32, size.1 as f32))?;
        target.SetRoot(&root)?;
        let surface = graphics.CreateDrawingSurface(
            Size {
                Width: size.0 as f32,
                Height: size.1 as f32,
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )?;
        let surface_interop: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let sprite = compositor.CreateSpriteVisual()?;
        sprite.SetSize(Vector2::new(size.0 as f32, size.1 as f32))?;
        sprite.SetBrush(&compositor.CreateSurfaceBrushWithSurface(&surface)?)?;
        root.Children()?.InsertAtTop(&sprite)?;

        Ok(Self {
            size,
            order: shuffled(COLS * ROWS),
            position: Position::Fill,
            bg_color: rgba(0.0, 0.0, 0.0, 1.0),
            monitors: Vec::new(),
            d2d_factory,
            bake_ctx,
            wic,
            title_format,
            body_format,
            noise_bmp,
            scratch: None,
            root,
            sprite,
            surface_interop,
            _surface: surface,
            _graphics: graphics,
            _target: target,
            _compositor: compositor,
        })
    }

    pub fn set_opacity(&self, opacity: f32) -> Result<()> {
        self.root.SetOpacity(opacity)
    }

    pub fn reload_wallpapers(&mut self) -> Result<()> {
        let started = Instant::now();
        // SAFETY: `IDesktopWallpaper` on this STA thread; freed `PWSTR`s via `take_pwstr`.
        let (pos, bg_arr, raw) = unsafe {
            let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
            let pos = match dw.GetPosition().unwrap_or(DWPOS_FILL) {
                DWPOS_CENTER => Position::Center,
                DWPOS_TILE => Position::Tile,
                DWPOS_STRETCH => Position::Stretch,
                DWPOS_FIT => Position::Fit,
                DWPOS_SPAN => Position::Span,
                _ => Position::Fill,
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
                let rect = RectI {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                };
                if rect.right <= rect.left || rect.bottom <= rect.top {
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
                        x: (rect.left + rect.right) / 2,
                        y: (rect.top + rect.bottom) / 2,
                    },
                    MONITOR_DEFAULTTONEAREST,
                );
                let dpi =
                    if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y).is_ok() && x != 0 {
                        x
                    } else {
                        96
                    };
                raw.push((rect, dpi, path));
            }
            (pos, colorref_to_rgba(bg), raw)
        };
        let bg_color = rgba(bg_arr[0], bg_arr[1], bg_arr[2], bg_arr[3]);
        let rects: Vec<RectI> = raw.iter().map(|m| m.0).collect();
        let vscreen = RectI::union_all(&rects);
        let monitors = raw
            .into_iter()
            .map(|(rect, dpi, path)| {
                let blurred = (!path.is_empty())
                    .then(|| {
                        self.bake_monitor_blur(&path, pos, bg_color, rect, vscreen, dpi)
                            .map_err(|e| println!("wallpaper decode failed for '{path}': {e:?}"))
                            .ok()
                    })
                    .flatten();
                MonitorWallpaper { rect, blurred }
            })
            .collect();
        self.position = pos;
        self.bg_color = bg_color;
        self.monitors = monitors;
        println!(
            "loaded {} monitor(s) ({:?}) in {:.1} ms",
            self.monitors.len(),
            self.position,
            started.elapsed().as_secs_f64() * 1000.0
        );
        Ok(())
    }

    fn bake_monitor_blur(
        &self,
        path: &str,
        pos: Position,
        bg: D2D1_COLOR_F,
        mon: RectI,
        vscreen: RectI,
        dpi: u32,
    ) -> Result<ID2D1Bitmap1> {
        let ctx = &self.bake_ctx;
        let wide_path: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        // SAFETY: WIC decode + PBGRA conversion, placement draw, and Gaussian blur.
        unsafe {
            let dec = self.wic.CreateDecoderFromFilename(
                PCWSTR(wide_path.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?;
            let frame = dec.GetFrame(0)?;
            let (mut iw, mut ih) = (0u32, 0u32);
            frame.GetSize(&mut iw, &mut ih)?;
            let conv = self.wic.CreateFormatConverter()?;
            conv.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )?;
            let raw_bmp = ctx.CreateBitmapFromWicBitmap(&conv, None)?;

            let (mw, mh) = (mon.width() as u32, mon.height() as u32);
            let placed = target_bitmap(ctx, mw, mh)?;
            let blurred = target_bitmap(ctx, mw, mh)?;
            ctx.SetTarget(&placed);
            ctx.BeginDraw();
            ctx.SetTransform(&Matrix3x2::identity());
            ctx.Clear(Some(&bg));
            match compute_placement(pos, iw, ih, mon, vscreen) {
                WallpaperDraw::Single(r) => {
                    ctx.DrawBitmap(
                        &raw_bmp,
                        Some(&rect_f(r[0], r[1], r[2], r[3])),
                        1.0,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        None,
                        None,
                    );
                }
                WallpaperDraw::Tiled { offset_x, offset_y } => {
                    let bp = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                        extendModeX: D2D1_EXTEND_MODE_WRAP,
                        extendModeY: D2D1_EXTEND_MODE_WRAP,
                        interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
                    };
                    let brush = ctx.CreateBitmapBrush(&raw_bmp, Some(&bp), None)?;
                    brush.SetTransform(&Matrix3x2::translation(offset_x, offset_y));
                    ctx.FillRectangle(&rect_f(0.0, 0.0, mw as f32, mh as f32), &brush);
                }
            }
            ctx.EndDraw(None, None)?;

            let blur = ctx.CreateEffect(&CLSID_D2D1GaussianBlur)?;
            blur.SetInput(0, &placed, true);
            blur.SetValue(
                D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                D2D1_PROPERTY_TYPE_FLOAT,
                &(BLUR_RADIUS * (dpi as f32 / 96.0)).to_le_bytes(),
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

            ctx.SetTarget(&blurred);
            ctx.BeginDraw();
            ctx.Clear(Some(&bg));
            ctx.DrawImage(
                &blur.GetOutput()?,
                None,
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            ctx.EndDraw(None, None)?;
            ctx.SetTarget(None);
            Ok(blurred)
        }
    }

    pub fn paint(&mut self, window: HWND, state: &PaintState) -> Result<()> {
        let mut wr = RECT::default();
        // SAFETY: `window` is a live HWND.
        unsafe { GetWindowRect(window, &mut wr)? };
        let win_rect = RectI {
            left: wr.left,
            top: wr.top,
            right: wr.right,
            bottom: wr.bottom,
        };
        let size = (
            win_rect.width().max(1) as u32,
            win_rect.height().max(1) as u32,
        );
        if size != self.size {
            self.size = size;
            self.root
                .SetSize(Vector2::new(size.0 as f32, size.1 as f32))?;
            self.sprite
                .SetSize(Vector2::new(size.0 as f32, size.1 as f32))?;
            // SAFETY: resizing our live composition surface.
            unsafe {
                self.surface_interop.Resize(SIZE {
                    cx: size.0 as i32,
                    cy: size.1 as i32,
                })?;
            }
        }
        if self.scratch.as_ref().is_none_or(|s| s.size != size) {
            self.scratch = Some(Scratch {
                size,
                backdrop: target_bitmap(&self.bake_ctx, size.0, size.1)?,
                composed: target_bitmap(&self.bake_ctx, size.0, size.1)?,
            });
        }
        self.compose_backdrop(win_rect, size, state)?;
        self.blit_surface(size, state)
    }

    fn compose_backdrop(
        &self,
        win_rect: RectI,
        size: (u32, u32),
        state: &PaintState,
    ) -> Result<()> {
        let scratch = self.scratch.as_ref().expect("scratch");
        let ctx = &self.bake_ctx;
        let scale = state.dpi as f32 / 96.0;
        let (w, h) = (size.0 as f32, size.1 as f32);
        let full = rect_f(0.0, 0.0, w, h);

        // SAFETY: drawing blurred wallpaper slice + Acrylic luminosity/tint/noise + chrome into `composed`.
        unsafe {
            ctx.SetTarget(&scratch.backdrop);
            ctx.BeginDraw();
            ctx.SetTransform(&Matrix3x2::identity());
            ctx.Clear(Some(&self.bg_color));
            for mon in &self.monitors {
                let Some(inter) = win_rect.intersection(mon.rect) else {
                    continue;
                };
                let dst = rect_f(
                    (inter.left - win_rect.left) as f32,
                    (inter.top - win_rect.top) as f32,
                    (inter.right - win_rect.left) as f32,
                    (inter.bottom - win_rect.top) as f32,
                );
                let src = rect_f(
                    (inter.left - mon.rect.left) as f32,
                    (inter.top - mon.rect.top) as f32,
                    (inter.right - mon.rect.left) as f32,
                    (inter.bottom - mon.rect.top) as f32,
                );
                if let Some(bmp) = &mon.blurred {
                    ctx.DrawBitmap(
                        bmp,
                        Some(&dst),
                        1.0,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        Some(&src),
                        None,
                    );
                }
            }
            ctx.EndDraw(None, None)?;

            let c = if state.dark {
                0x20 as f32 / 255.0
            } else {
                0xF3 as f32 / 255.0
            };
            let lum_a = 0.85f32;
            let mut flood_bytes = [0u8; 16];
            for (i, v) in [c * lum_a, c * lum_a, c * lum_a, lum_a].iter().enumerate() {
                flood_bytes[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
            let flood = ctx.CreateEffect(&CLSID_D2D1Flood)?;
            flood.SetValue(
                D2D1_FLOOD_PROP_COLOR.0 as u32,
                D2D1_PROPERTY_TYPE_VECTOR4,
                &flood_bytes,
            )?;
            let blend = ctx.CreateEffect(&CLSID_D2D1Blend)?;
            blend.SetInput(0, &scratch.backdrop, true);
            blend.SetInput(1, &flood.GetOutput()?, true);
            blend.SetValue(
                D2D1_BLEND_PROP_MODE.0 as u32,
                D2D1_PROPERTY_TYPE_ENUM,
                &(D2D1_BLEND_MODE_LUMINOSITY.0 as u32).to_le_bytes(),
            )?;

            ctx.SetTarget(&scratch.composed);
            ctx.BeginDraw();
            ctx.Clear(Some(&rgba(0.0, 0.0, 0.0, 0.0)));
            ctx.DrawImage(
                &blend.GetOutput()?,
                None,
                Some(&full),
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );

            let tint = if state.dark {
                rgba(0.125, 0.125, 0.125, 0.50)
            } else {
                rgba(0.953, 0.953, 0.953, 0.50)
            };
            let brush = ctx.CreateSolidColorBrush(&tint, None)?;
            ctx.FillRectangle(&full, &brush);
            let noise_props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                extendModeX: D2D1_EXTEND_MODE_WRAP,
                extendModeY: D2D1_EXTEND_MODE_WRAP,
                interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            };
            ctx.FillRectangle(
                &full,
                &ctx.CreateBitmapBrush(&self.noise_bmp, Some(&noise_props), None)?,
            );

            brush.SetColor(&if state.dark {
                rgba(1.0, 1.0, 1.0, 0.05)
            } else {
                rgba(0.0, 0.0, 0.0, 0.04)
            });
            ctx.FillRectangle(&rect_f(0.0, 0.0, w, TITLE_H * scale), &brush);
            brush.SetColor(&if state.dark {
                rgba(0.96, 0.96, 0.96, 0.95)
            } else {
                rgba(0.10, 0.10, 0.10, 0.95)
            });
            ctx.SetTransform(&Matrix3x2::scale(scale, scale));
            let (lw, lh) = (w / scale, h / scale);
            let theme = if state.dark { "Dark" } else { "Light" };
            let title: Vec<u16> =
                format!("Own-blur spike ({theme}, {:?}) — drag me", self.position)
                    .encode_utf16()
                    .collect();
            ctx.DrawText(
                &title,
                &self.title_format,
                &rect_f(12.0, 0.0, lw - 12.0, TITLE_H),
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
            let body: Vec<u16> = format!(
                "Wallpaper Gaussian blur ({BLUR_RADIUS:.0} px @ 96 DPI) + luminosity + tint + noise.\n\
                 DPI: {} ({:.0}%)\n\n\
                 Ctrl+Alt+Shift+F  Fade\nCtrl+Alt+Shift+G  Gradient sweep\nCtrl+Alt+Shift+D  Dissolve\n\
                 Ctrl+Alt+Shift+L  Light / Dark\nCtrl+Alt+Shift+R  Reload wallpaper\n\
                 Ctrl+Alt+Shift+T  Topmost ({})\nCtrl+Alt+Shift+Q  Quit",
                state.dpi,
                scale * 100.0,
                if state.topmost { "on" } else { "off" }
            )
            .encode_utf16()
            .collect();
            ctx.DrawText(
                &body,
                &self.body_format,
                &rect_f(12.0, TITLE_H + 10.0, lw - 12.0, lh - 10.0),
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
            ctx.SetTransform(&Matrix3x2::identity());

            brush.SetColor(&if state.dark {
                rgba(1.0, 1.0, 1.0, 0.14)
            } else {
                rgba(0.0, 0.0, 0.0, 0.14)
            });
            let radius = CORNER * scale;
            ctx.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rect_f(0.5, 0.5, w - 0.5, h - 0.5),
                    radiusX: radius,
                    radiusY: radius,
                },
                &brush,
                1.0,
                None,
            );
            ctx.EndDraw(None, None)?;
            ctx.SetTarget(None);
        }
        Ok(())
    }

    fn blit_surface(&self, size: (u32, u32), state: &PaintState) -> Result<()> {
        let scratch = self.scratch.as_ref().expect("scratch");
        let scale = state.dpi as f32 / 96.0;
        let (w, h) = (size.0 as f32, size.1 as f32);
        let full = rect_f(0.0, 0.0, w, h);
        let mut offset = POINT::default();

        // SAFETY: blitting `composed` into the Composition surface with rounded clip and demo mask.
        unsafe {
            let dc: ID2D1DeviceContext = self.surface_interop.BeginDraw(None, &mut offset)?;
            dc.SetDpi(96.0, 96.0);
            dc.SetTransform(&Matrix3x2::identity());
            let (ox, oy) = (offset.x as f32, offset.y as f32);
            dc.PushAxisAlignedClip(&rect_f(ox, oy, ox + w, oy + h), D2D1_ANTIALIAS_MODE_ALIASED);
            dc.Clear(Some(&rgba(0.0, 0.0, 0.0, 0.0)));
            dc.SetTransform(&Matrix3x2::translation(ox, oy));

            let radius = CORNER * scale;
            let geom = self
                .d2d_factory
                .CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                    rect: full,
                    radiusX: radius,
                    radiusY: radius,
                })?;
            let mask_brush = match state.running {
                Some((Demo::Sweep, tick)) => {
                    let pos = (1.0 - shown(tick)) * (1.0 + FEATHER);
                    let stops = dc.CreateGradientStopCollection(
                        &[
                            D2D1_GRADIENT_STOP {
                                position: 0.0,
                                color: rgba(0.0, 0.0, 0.0, 0.0),
                            },
                            D2D1_GRADIENT_STOP {
                                position: 1.0,
                                color: rgba(1.0, 1.0, 1.0, 1.0),
                            },
                        ],
                        D2D1_COLOR_SPACE_SRGB,
                        D2D1_COLOR_SPACE_SRGB,
                        D2D1_BUFFER_PRECISION_8BPC_UNORM,
                        D2D1_EXTEND_MODE_CLAMP,
                        D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
                    )?;
                    Some(
                        dc.CreateLinearGradientBrush(
                            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                                startPoint: Vector2::new(0.0, (pos - FEATHER) * h),
                                endPoint: Vector2::new(0.0, pos * h),
                            },
                            None,
                            &stops,
                        )?
                        .into(),
                    )
                }
                _ => None,
            };
            let params = D2D1_LAYER_PARAMETERS1 {
                contentBounds: full,
                geometricMask: ManuallyDrop::new(Some(geom.into())),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: ManuallyDrop::new(mask_brush),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            dc.PushLayer(&params, None);
            ManuallyDrop::into_inner(params.geometricMask);
            ManuallyDrop::into_inner(params.opacityBrush);

            match state.running {
                Some((Demo::Dissolve, tick)) => {
                    let gone = ((1.0 - shown(tick)) * self.order.len() as f32).round() as usize;
                    let (cw, ch) = (w / COLS as f32, h / ROWS as f32);
                    for &idx in self.order.iter().skip(gone) {
                        let (col, row) = (idx % COLS, idx / COLS);
                        let cell = rect_f(
                            col as f32 * cw,
                            row as f32 * ch,
                            (col + 1) as f32 * cw,
                            (row + 1) as f32 * ch,
                        );
                        dc.DrawBitmap(
                            &scratch.composed,
                            Some(&cell),
                            1.0,
                            D2D1_INTERPOLATION_MODE_LINEAR,
                            Some(&cell),
                            None,
                        );
                    }
                }
                _ => dc.DrawBitmap(
                    &scratch.composed,
                    Some(&full),
                    1.0,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    Some(&full),
                    None,
                ),
            }
            dc.PopLayer();
            dc.SetTransform(&Matrix3x2::identity());
            dc.PopAxisAlignedClip();
            let flushed = dc.Flush(None, None);
            flushed.and(self.surface_interop.EndDraw())?;
        }
        Ok(())
    }
}

fn make_noise_bitmap(ctx: &ID2D1DeviceContext) -> Result<ID2D1Bitmap1> {
    let mut pixels = vec![0u8; (NOISE_SIDE * NOISE_SIDE * 4) as usize];
    let mut s: u32 = 0x9E37_79B9;
    for chunk in pixels.as_chunks_mut::<4>().0 {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        let v = if (s & 1) == 0 { 6u8 } else { 0u8 };
        chunk.copy_from_slice(&[v, v, v, 6]);
    }
    let props = bitmap_props(D2D1_BITMAP_OPTIONS_NONE);
    // SAFETY: `pixels` holds `NOISE_SIDE * NOISE_SIDE * 4` bytes of premultiplied BGRA.
    unsafe {
        ctx.CreateBitmap(
            D2D_SIZE_U {
                width: NOISE_SIDE,
                height: NOISE_SIDE,
            },
            Some(pixels.as_ptr().cast()),
            NOISE_SIDE * 4,
            &props,
        )
    }
}

fn bitmap_props(options: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        ..Default::default()
    }
}

fn target_bitmap(ctx: &ID2D1DeviceContext, w: u32, h: u32) -> Result<ID2D1Bitmap1> {
    // SAFETY: creating an empty GPU-backed target bitmap.
    unsafe {
        ctx.CreateBitmap(
            D2D_SIZE_U {
                width: w.max(1),
                height: h.max(1),
            },
            None,
            0,
            &bitmap_props(D2D1_BITMAP_OPTIONS_TARGET),
        )
    }
}

fn take_pwstr(ptr: PWSTR) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: COM allocated `ptr` with `CoTaskMemAlloc`.
    unsafe {
        let s = ptr.to_string().unwrap_or_default();
        CoTaskMemFree(Some(ptr.0.cast()));
        s
    }
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn rect_f(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}
