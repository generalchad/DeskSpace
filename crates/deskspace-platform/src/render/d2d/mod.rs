//! Direct2D + DirectWrite painter for space windows.
//!
//! Each space window owns a `Painter` that draws with premultiplied alpha,
//! on an `ID2D1HwndRenderTarget` or on the composition drawing surface the
//! window shows (`canvas.rs`). Either way the window's pixels are composited
//! over the blur material: transparent pixels show the acrylic/blur material
//! and the tint is laid on top of it.
//! https://learn.microsoft.com/en-us/windows/win32/direct2d/supported-pixel-formats-and-alpha-modes

mod backdrop;
mod badge;
mod bitmap;
mod canvas;
mod chrome;
mod color_picker;
mod drag_image;
mod edit;
mod effects;
mod geometry;
mod glyph;
mod graphics;
mod guides;
mod item;
mod label_lines;
mod label_widths;
#[cfg(test)]
pub(crate) mod png;
mod prepared;
mod privacy;
mod snapshot;
mod text_formats;
mod title;
mod zoom_bar;

pub(crate) use badge::debug_badge;
pub(crate) use bitmap::{decode_bitmap, decode_icon, decode_thumbnail_bitmap};
pub(crate) use color_picker::ColorPickerPainter;
pub(crate) use drag_image::render_items;
pub(crate) use glyph::rasterize;
pub(crate) use guides::render_guides;
pub(crate) use label_widths::{measure_label_widths, measure_title_width};
pub use prepared::PreparedScene;
pub(crate) use snapshot::{Snapshot, render_snapshot};
pub(crate) use zoom_bar::ZoomBarPainter;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use deskspace_core::geometry::{Point, Rect};
use deskspace_core::theme::{Backdrop, Color, EditColors, LABEL_SIZE_RANGE};
use windows::UI::Composition::{CompositionDrawingSurface, CompositionGraphicsDevice};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    D2D1_BITMAP_PROPERTIES, D2D1_DASH_STYLE_DOT, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_FACTORY_OPTIONS,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Bitmap, ID2D1Brush, ID2D1Device,
    ID2D1Factory, ID2D1HwndRenderTarget, ID2D1Layer, ID2D1RenderTarget, ID2D1SolidColorBrush,
    ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_HIT_TEST_METRICS, DWRITE_LINE_METRICS, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TEXT_RANGE, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory,
    IDWriteFontCollection, IDWriteTextFormat, IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, HBITMAP, HPALETTE, InvalidateRect, PAINTSTRUCT,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA,
    IWICBitmap, IWICImagingFactory, WICBitmapCacheOnLoad, WICBitmapDitherTypeNone,
    WICBitmapPaletteTypeMedianCut, WICBitmapUseAlpha,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows::core::{BOOL, HRESULT, PCWSTR, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::edit::TextEdit;
use crate::error::PlatformError;
use crate::render::Icon;
use crate::render::scene::{ColumnAlign, ItemState, ItemVisual, SpaceScene};
use crate::render::scroll::{self, SCROLL_STRIPS, Strip};
use crate::render::transition::{Content, TransitionFrame};

use bitmap::to_icon;
use canvas::{Canvas, HwndCanvas, SurfaceCanvas};
use effects::Effects;
use geometry::{
    PIXEL_DPI, PREMULTIPLIED_BGRA, bitmap_properties, color_f, draw_text, fill_rounded, inset,
    notice_rect, rect_f, render_target_properties, to_rect_f, upload_icon,
};
pub(crate) use graphics::rebuild_text_formats;
use graphics::{GRAPHICS, Graphics, graphics};
use item::{ItemText, draw_item, draw_marquee};
use label_lines::LabelLines;
use text_formats::TextFormats;

const SCROLL_THUMB_ALPHA: u8 = 110;
/// The placeholder text's alpha factor: about 60 % of the label color.
const PLACEHOLDER_ALPHA: u8 = 153;
/// Space kept between the placeholder text and the item area's edges.
const PLACEHOLDER_INSET: f32 = 12.0;
/// Opacity of an item's slot while the item itself is dragged.
const DRAGGED_ALPHA: u8 = 90;
/// Opacity of a cut item, shown ghosted until it is pasted, as Explorer does.
const CUT_ALPHA: u8 = 110;
/// The outline marking the space selected in the settings window: its gap
/// inside the frame and its width.
const HIGHLIGHT_GAP: f32 = 1.5;
const HIGHLIGHT_WIDTH: f32 = 2.0;

/// D2DERR_RECREATE_TARGET: the device was lost and every device-dependent
/// resource must be recreated.
/// https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-error-codes
const D2DERR_RECREATE_TARGET: HRESULT = HRESULT(0x8899_000C_u32 as i32);

/// A new Direct2D device for composition drawing surfaces (`Painter::on_surface`),
/// from the shared factory.
pub(crate) fn create_device() -> Result<ID2D1Device, PlatformError> {
    graphics()?.create_device()
}

/// Whether `code` means the device is gone, and every device resource with
/// it: Direct2D's own error, or the Direct3D device under a composition
/// surface removed or reset.
fn is_device_lost(code: HRESULT) -> bool {
    [
        D2DERR_RECREATE_TARGET,
        DXGI_ERROR_DEVICE_REMOVED,
        DXGI_ERROR_DEVICE_RESET,
    ]
    .contains(&code)
}

/// Releases the shared factories. Must run before `CoUninitialize`, because
/// thread-local destructors would otherwise release COM objects after COM is
/// gone.
pub(crate) fn release_graphics() {
    crate::win32::wallpaper::invalidate();
    glyph::release();
    GRAPHICS.with(|cell| cell.borrow_mut().take());
}

/// The render target, brush, and shared factories every draw helper uses,
/// gathered once per paint (and once in `render_items`).
#[derive(Clone, Copy)]
pub(super) struct DrawContext<'a> {
    graphics: &'a Graphics,
    /// The formats for the display the scene is drawn for.
    text: &'a TextFormats,
    target: &'a ID2D1RenderTarget,
    brush: &'a ID2D1SolidColorBrush,
}

/// What one frame of a transition is drawn with, made before the window's
/// draw begins.
struct FrameResources {
    /// The whole space's size, which the window may crop.
    size: (f32, f32),
    /// The layer the contents go through, with the frame's opacity.
    layer: ID2D1Layer,
    /// The frame's mask, if it has one.
    mask: Option<ID2D1Brush>,
    /// Pixelate's small scene, and the part of it the scene covers.
    pixelated: Option<(ID2D1Bitmap, D2D_RECT_F)>,
    /// Full-size snapshot of the space for strip-deformed effects (Scroll).
    snapshot: Option<ID2D1Bitmap>,
    /// Burn's glow, char, and scorch, laid over the contents: the bitmap,
    /// the part of it to draw, and where that goes on the space.
    burn_marks: Option<(ID2D1Bitmap, D2D_RECT_F, D2D_RECT_F)>,
}

/// Clears `target` for a new frame: to the opaque tint on a window with no
/// per-pixel alpha, else to transparent.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `target`.
unsafe fn clear(target: &ID2D1RenderTarget, opaque: bool, tint: Color) {
    // SAFETY: the caller is inside BeginDraw/EndDraw on `target`.
    unsafe {
        if opaque {
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE);
            target.Clear(Some(&color_f(tint.with_alpha(255))));
        } else {
            // ClearType needs an opaque background to blend against; on a
            // translucent surface it leaves colored fringes.
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            target.Clear(Some(&color_f(Color::TRANSPARENT)));
        }
    }
}

#[derive(Default)]
pub struct Painter {
    canvas: Canvas,
    backdrop: backdrop::BackdropCache,
    /// GPU copies of `Icon`s, keyed by `Icon::id`.
    icons: HashMap<u64, ID2D1Bitmap>,
    /// The pictures a masked scene draws in its icons' place.
    masked: privacy::MaskedIcons,
    /// What an animation's frames are drawn with.
    effects: Effects,
    /// Reusable buffer for Scroll's cylinder strips so frames allocate nothing.
    scroll_strips: [Strip; SCROLL_STRIPS],
    /// The last title cut from its start, so a repaint measures nothing.
    title_cut: Option<title::TitleCut>,
}

impl Painter {
    pub fn new() -> Self {
        Self::default()
    }

    /// A painter that draws into `surface`, the composition drawing surface
    /// its window shows (`win32::composition`), made on `device`, instead of
    /// the window, and an animation's frames into `blur_mask` too.
    pub(crate) fn on_surface(
        surface: &CompositionDrawingSurface,
        blur_mask: &CompositionDrawingSurface,
        device: &CompositionGraphicsDevice,
    ) -> Result<Self, PlatformError> {
        Ok(Self {
            canvas: Canvas::Surface(SurfaceCanvas::new(surface, blur_mask, device)?),
            ..Self::default()
        })
    }

    /// Paints `scene` in response to `WM_PAINT`, through `transition`'s
    /// frame while one is running (ROADMAP D12).
    pub(crate) fn paint(
        &mut self,
        hwnd: HWND,
        scene: Option<&PreparedScene>,
        frame: PaintFrame,
        transition: Option<&TransitionFrame>,
    ) -> Result<(), PlatformError> {
        let mut ps = PAINTSTRUCT::default();
        // SAFETY: BeginPaint/EndPaint bracket the paint for this window; the
        // render target draws to the same HWND in between.
        unsafe { BeginPaint(hwnd, &mut ps) };
        let result = match scene {
            Some(scene) => self.render(hwnd, scene, frame, transition),
            None => Ok(()),
        };
        // SAFETY: matches the BeginPaint above.
        unsafe {
            let _ = EndPaint(hwnd, &ps);
        }
        result
    }

    /// Renders, and starts over with new device resources when the device
    /// was lost.
    fn render(
        &mut self,
        hwnd: HWND,
        prepared: &PreparedScene,
        frame: PaintFrame,
        transition: Option<&TransitionFrame>,
    ) -> Result<(), PlatformError> {
        match self.draw(hwnd, prepared, frame, transition) {
            Err(PlatformError::Win32(error)) if is_device_lost(error.code()) => {
                tracing::debug!("direct2d device lost; recreating on next paint");
                self.release_device_resources(hwnd);
                Ok(())
            }
            result => result,
        }
    }

    fn draw(
        &mut self,
        hwnd: HWND,
        prepared: &PreparedScene,
        frame: PaintFrame,
        transition: Option<&TransitionFrame>,
    ) -> Result<(), PlatformError> {
        let graphics = graphics()?;
        let (resources, brush) = self.canvas.ensure(&graphics, hwnd)?;
        let text = graphics.text_at(prepared.scene.metrics.text_dpi);
        let ctx = DrawContext {
            graphics: &graphics,
            text: &text,
            target: &resources,
            brush: &brush,
        };
        self.mask_icons(&resources, prepared);
        // The space is drawn whole even while the window around it is smaller
        // (a roll crops it, a fly clips it at the screen's edge).
        let size = match transition {
            Some(transition) => (
                transition.space.width as f32,
                transition.space.height as f32,
            ),
            None => {
                let (width, height) = self.canvas.size();
                (width as f32, height as f32)
            }
        };
        let animated = match transition {
            Some(transition) => {
                let resources = self.frame_resources(ctx, prepared, frame, transition, size)?;
                Some((transition, resources))
            }
            None => None,
        };

        let (target, origin) = self.canvas.begin()?;
        let ctx = DrawContext {
            target: &target,
            ..ctx
        };
        // SAFETY: all calls are on live COM objects owned by this painter,
        // between the canvas's begin and end on the UI thread.
        unsafe {
            target.SetTransform(&Matrix3x2::translation(origin.X, origin.Y));
            clear(&target, frame.opaque, prepared.scene.tint);
            match &animated {
                Some((transition, resources)) => {
                    self.draw_transition(ctx, prepared, frame, transition, resources, origin)
                }
                None => self.draw_scene(ctx, prepared, frame, size),
            }
        }
        self.canvas.end()?;
        if let Some((transition, resources)) = animated
            && !transition.covers_window()
        {
            self.draw_blur_mask(transition, resources, &brush)?;
        }
        Ok(())
    }

    /// What `transition`'s frame is drawn with, updated for this frame.
    /// Pixelate draws the scene small on its own target here, since that
    /// must finish before the window's target begins.
    fn frame_resources(
        &mut self,
        window: DrawContext,
        prepared: &PreparedScene,
        frame: PaintFrame,
        transition: &TransitionFrame,
        size: (f32, f32),
    ) -> Result<FrameResources, PlatformError> {
        let (pixelated, snapshot) = match transition.content {
            Content::Pixelated { block } => (
                Some(self.draw_small(window, prepared, frame, size, block)?),
                None,
            ),
            Content::Strips { .. } => (
                None,
                Some(self.draw_snapshot(window, prepared, frame, size)?),
            ),
            Content::Whole | Content::Lit { .. } => (None, None),
        };
        Ok(FrameResources {
            size,
            layer: self.effects.layer(window.target)?,
            mask: self
                .effects
                .mask_brush(window.target, transition.mask, size)?,
            pixelated,
            snapshot,
            burn_marks: self.effects.burn_marks(transition.mask, size),
        })
    }

    /// Draws the whole space at 1:1 onto the reusable offscreen bitmap target,
    /// for effects that slice or deform the snapshot (Scroll).
    fn draw_snapshot(
        &mut self,
        window: DrawContext,
        prepared: &PreparedScene,
        frame: PaintFrame,
        size: (f32, f32),
    ) -> Result<ID2D1Bitmap, PlatformError> {
        let offscreen = self.effects.pixel_target(window.target, size)?;
        let ctx = DrawContext {
            target: &offscreen,
            ..window
        };
        // SAFETY: drawing on a live offscreen target between its own
        // BeginDraw and EndDraw, before the window's target begins.
        unsafe {
            offscreen.BeginDraw();
            offscreen.Clear(Some(&color_f(Color::TRANSPARENT)));
            offscreen.SetTransform(&Matrix3x2::identity());
            self.draw_scene(ctx, prepared, frame, size);
            offscreen.EndDraw(None, None)?;
            Ok(offscreen.GetBitmap()?)
        }
    }

    /// Draws the scene at 1 / `block` of `size` on Pixelate's offscreen
    /// target, made from `window`'s, and returns that bitmap with the part of
    /// it the scene covers.
    fn draw_small(
        &mut self,
        window: DrawContext,
        prepared: &PreparedScene,
        frame: PaintFrame,
        size: (f32, f32),
        block: u32,
    ) -> Result<(ID2D1Bitmap, D2D_RECT_F), PlatformError> {
        let offscreen = self.effects.pixel_target(window.target, size)?;
        let (scale, source) = effects::pixelated(size, block);
        let ctx = DrawContext {
            target: &offscreen,
            ..window
        };
        // SAFETY: drawing on a live offscreen target between its own
        // BeginDraw and EndDraw, before the window's target begins.
        unsafe {
            offscreen.BeginDraw();
            offscreen.Clear(Some(&color_f(Color::TRANSPARENT)));
            offscreen.SetTransform(&Matrix3x2::scale(scale.0, scale.1));
            self.draw_scene(ctx, prepared, frame, size);
            offscreen.SetTransform(&Matrix3x2::identity());
            offscreen.EndDraw(None, None)?;
            Ok((offscreen.GetBitmap()?, source))
        }
    }

    /// Draws the whole space, `size` large, on `ctx`'s target under its
    /// current transform: the tint (unless the window is opaque, which its
    /// clear already filled), the title bar, the items, the border, and the
    /// highlight.
    ///
    /// # Safety
    /// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
    unsafe fn draw_scene(
        &mut self,
        ctx: DrawContext,
        prepared: &PreparedScene,
        frame: PaintFrame,
        (width, height): (f32, f32),
    ) {
        let DrawContext { target, brush, .. } = ctx;
        let scene = &prepared.scene;
        let whole = rect_f(0.0, 0.0, width, height);
        let radius = frame.radius as f32;

        // SAFETY: the caller is inside BeginDraw/EndDraw on `target`.
        unsafe {
            self.draw_backdrop(ctx, frame, scene.tint, whole, radius, (width, height));

            // The title fill is the body's rounded shape cut at the title's
            // bottom edge, so its top corners follow the space's corners.
            let title_height = scene.title_height as f32;
            if scene.chrome {
                target.PushAxisAlignedClip(
                    &rect_f(0.0, 0.0, width, title_height.min(height)),
                    D2D1_ANTIALIAS_MODE_ALIASED,
                );
                fill_rounded(target, brush, whole, radius, scene.title_fill);
                target.PopAxisAlignedClip();
                title::draw_title(self, ctx, prepared, width, title_height);
            }

            let (content_left, content_right) = if scene.folded {
                (0.0, width)
            } else {
                scene.content_x_bounds(width)
            };
            let strip_top = if !scene.chrome || scene.folded {
                title_height
            } else if let Some(strip) = scene
                .tab_strip
                .as_ref()
                .filter(|strip| strip.orientation == deskspace_core::TabOrientation::Top)
            {
                strip.rect.bottom() as f32
            } else {
                title_height
            };
            let strip_bottom = if scene.chrome
                && !scene.folded
                && let Some(strip) = scene
                    .tab_strip
                    .as_ref()
                    .filter(|strip| strip.orientation == deskspace_core::TabOrientation::Bottom)
            {
                strip.rect.y as f32
            } else {
                height
            };
            // A chrome-less layer (the desktop layer) draws its items from the
            // top; a space leaves room for the title bar and any Top tab strip.
            // Details leaves the fixed header row above the items.
            let content_top = if !scene.chrome {
                0.0
            } else if let Some(bar) = &scene.filter_bar {
                bar.content_top as f32
            } else {
                strip_top
            };
            let header_height = scene
                .details
                .as_ref()
                .map_or(0.0, |details| details.header_height as f32);
            let status_height = scene
                .status
                .as_ref()
                .map_or(0.0, |status| status.height as f32);
            let items_top = content_top + header_height;
            let content_bottom = strip_bottom.min(height - status_height).max(items_top);
            if !scene.folded && content_bottom > items_top && content_right > content_left {
                target.PushAxisAlignedClip(
                    &rect_f(content_left, items_top, content_right, content_bottom),
                    D2D1_ANTIALIAS_MODE_ALIASED,
                );
                // Details rows stop where their columns do, so a row scrolled
                // sideways never runs into the padding.
                let columns_clip = scene.details.as_ref().map(|details| {
                    let (left, right) = details.visible;
                    rect_f(
                        content_left + left as f32,
                        items_top,
                        content_left + right as f32,
                        content_bottom,
                    )
                });
                if let Some(clip) = &columns_clip {
                    target.PushAxisAlignedClip(clip, D2D1_ANTIALIAS_MODE_ALIASED);
                }
                self.draw_items(ctx, prepared);
                if columns_clip.is_some() {
                    target.PopAxisAlignedClip();
                }
                self.draw_group_headers(ctx, prepared, content_right);
                if let Some(text) = &prepared.placeholder {
                    draw_text(
                        target,
                        brush,
                        text,
                        &ctx.text.placeholder_format,
                        inset(
                            rect_f(content_left, items_top, content_right, content_bottom),
                            PLACEHOLDER_INSET,
                        ),
                        scene.item_text.fade(PLACEHOLDER_ALPHA),
                        scene
                            .text_shadow
                            .map(|shadow| shadow.fade(PLACEHOLDER_ALPHA)),
                    );
                }
                if let Some(text) = &prepared.notice {
                    let area = rect_f(content_left, items_top, content_right, content_bottom);
                    draw_text(
                        target,
                        brush,
                        text,
                        &ctx.text.placeholder_format,
                        notice_rect(area, scene.title_height as f32),
                        scene.item_text.fade(PLACEHOLDER_ALPHA),
                        scene
                            .text_shadow
                            .map(|shadow| shadow.fade(PLACEHOLDER_ALPHA)),
                    );
                }
                if let Some(marquee) = scene.marquee {
                    draw_marquee(
                        target,
                        brush,
                        marquee,
                        scene.marquee_color,
                        scene.show_marquee_border,
                    );
                }
                target.PopAxisAlignedClip();
                if scene.details.is_some() {
                    self.draw_details_header(
                        ctx,
                        prepared,
                        content_left,
                        content_right,
                        content_top,
                    );
                }
                if scene.chrome {
                    for thumb in [scene.scroll_thumb, scene.scroll_thumb_x]
                        .into_iter()
                        .flatten()
                    {
                        let thumb = to_rect_f(thumb);
                        let thumb_radius =
                            (thumb.right - thumb.left).min(thumb.bottom - thumb.top) / 2.0;
                        fill_rounded(
                            target,
                            brush,
                            thumb,
                            thumb_radius,
                            scene.item_text.fade(SCROLL_THUMB_ALPHA),
                        );
                    }
                }
            }

            if !scene.folded
                && let Some(bar) = &scene.filter_bar
            {
                self.draw_filter_bar(ctx, prepared, bar);
            }

            if !scene.folded
                && let Some(strip) = &scene.tab_strip
            {
                self.draw_tab_strip(ctx, prepared, strip);
            }

            if let Some(status) = &scene.status {
                self.draw_status(ctx, prepared, status);
            }

            if let Some(border) = frame.border
                && scene.border.a > 0
            {
                // The stroke is centred on its rect, so a half-width inset
                // and radius keep its outer edge on the window's.
                let half = border.width / 2.0;
                let radius = (frame.outline_radius - half).max(0.0);
                brush.SetColor(&color_f(scene.border));
                target.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: inset(whole, half),
                        radiusX: radius,
                        radiusY: radius,
                    },
                    brush,
                    border.width,
                    None,
                );
            }

            // Drawn last, so the settings window's highlight sits over the
            // border. Its level comes from the window, which fades it (D26).
            if frame.highlight > 0.0 {
                let radius = (frame.outline_radius - HIGHLIGHT_GAP).max(0.0);
                let alpha = (255.0 * frame.highlight.clamp(0.0, 1.0)).round() as u8;
                brush.SetColor(&color_f(scene.selected_fill.with_alpha(alpha)));
                target.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: inset(whole, HIGHLIGHT_GAP),
                        radiusX: radius,
                        radiusY: radius,
                    },
                    brush,
                    HIGHLIGHT_WIDTH,
                    None,
                );
            }
        }
    }

    unsafe fn draw_items(&mut self, ctx: DrawContext, prepared: &PreparedScene) {
        let scene = &prepared.scene;
        let editing = prepared.edit_item.as_ref().map(|(id, _)| *id);
        for (item, text) in scene.items.iter().zip(prepared.item_texts()) {
            if Some(item.id) == editing {
                continue;
            }
            let bitmap = item
                .icon
                .as_ref()
                .and_then(|icon| self.item_bitmap(ctx.target, icon, scene.masked.icons));
            // SAFETY: caller is inside BeginDraw/EndDraw.
            unsafe { draw_item(ctx, scene, item, text, bitmap.as_ref(), None) };
        }
        // The rename box grows over the items below it, as Explorer's does, so
        // draw the item being renamed last.
        let Some((id, buffer)) = &prepared.edit_item else {
            return;
        };
        let Some((item, text)) = scene
            .items
            .iter()
            .zip(prepared.item_texts())
            .find(|(item, _)| item.id == *id)
        else {
            return;
        };
        let bitmap = item
            .icon
            .as_ref()
            .and_then(|icon| self.item_bitmap(ctx.target, icon, scene.masked.icons));
        // SAFETY: caller is inside BeginDraw/EndDraw.
        unsafe {
            draw_item(
                ctx,
                scene,
                item,
                text,
                bitmap.as_ref(),
                Some(buffer.as_slice()),
            )
        };
    }

    /// `icon` on the GPU, uploaded through `target` the first time.
    pub(super) fn bitmap_for(
        &mut self,
        target: &ID2D1RenderTarget,
        icon: &Icon,
    ) -> Option<ID2D1Bitmap> {
        if let Some(bitmap) = self.icons.get(&icon.id()) {
            return Some(bitmap.clone());
        }
        let bitmap = upload_icon(target, icon)?;
        self.icons.insert(icon.id(), bitmap.clone());
        Some(bitmap)
    }

    /// Drops cached bitmaps for icons `scene` no longer shows, so the cache
    /// is bounded by what is on screen rather than by everything ever shown.
    pub fn retain_icons(&mut self, scene: &SpaceScene) {
        self.masked.retain(scene);
        if self.icons.is_empty() {
            return;
        }
        let tab_icons = scene
            .title_tabs
            .iter()
            .flat_map(|tabs| &tabs.tabs)
            .filter_map(|tab| tab.icon.as_ref()?.image());
        self.icons.retain(|id, _| {
            scene
                .title_icon
                .as_ref()
                .and_then(|title| title.picture.as_ref()?.image())
                .is_some_and(|icon| icon.id() == *id)
                || tab_icons.clone().any(|icon| icon.id() == *id)
                || scene
                    .items
                    .iter()
                    .any(|item| item.icon.as_ref().is_some_and(|icon| icon.id() == *id))
        });
    }

    fn release_device_resources(&mut self, hwnd: HWND) {
        self.canvas.release(hwnd);
        self.backdrop.release();
        self.icons.clear();
        self.masked.clear();
        self.effects.release();
    }
}

/// How a space window's edge is drawn; decided by the window from its style
/// and placement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PaintFrame {
    /// Desktop-hosted windows get no per-pixel alpha; paint them opaque.
    pub opaque: bool,
    /// Space backdrop material, used by the painter for Acrylic grain and Mica
    /// wallpaper rendering.
    pub backdrop: Backdrop,
    /// Resolved dark/light mode for luminosity stabilization on Acrylic/Mica.
    pub dark: bool,
    /// Whether the window renders through Windows.UI.Composition.
    pub composed: bool,
    /// Window top-left origin in desktop coordinates, for sampling Mica wallpapers.
    pub screen_origin: Point,
    /// Corner radius the painter rounds the body to; 0 when DWM rounds the
    /// window or the corners are square.
    pub radius: i32,
    /// The radius of the window's visible corners, in window pixels, which
    /// the border and the highlight follow. It can differ from `radius`:
    /// where DWM rounds the window, the body is not rounded but the outlines
    /// follow DWM's corners.
    pub outline_radius: f32,
    pub border: Option<BorderStroke>,
    /// The settings window's highlight outline's level, 0 (off) to 1 (full).
    /// The space window fills it from its own fade.
    pub highlight: f32,
}

/// The border a painter draws, in window pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BorderStroke {
    pub width: f32,
}

#[cfg(test)]
mod tests {
    use windows::Foundation::Size;
    use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
    use windows::UI::Composition::Compositor;
    use windows::Win32::System::WinRT::Composition::ICompositorInterop;
    use windows::Win32::System::WinRT::{
        CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
        DispatcherQueueOptions, RO_INIT_SINGLETHREADED, RoInitialize, RoUninitialize,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
    };
    use windows::core::Interface;

    use super::*;
    use crate::render::ItemMetrics;
    use crate::render::scene::{DropInto, ItemLayout, Masking};

    /// `D2DERR_WRONG_FACTORY`: an object from another Direct2D factory was
    /// passed to this target.
    /// https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-error-codes
    const D2DERR_WRONG_FACTORY: HRESULT = HRESULT(0x8899_0012_u32 as i32);

    struct TestWindow(HWND);

    impl Drop for TestWindow {
        fn drop(&mut self) {
            // SAFETY: `self.0` was created on this thread and is destroyed once.
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }

    fn focused_item_scene() -> PreparedScene {
        let scene = SpaceScene {
            chrome: true,
            title: "Test".into(),
            title_keeps_end: false,
            title_icon: None,
            back_button: None,
            fold_button: None,
            title_height: 28,
            tint: Color::rgba(32, 32, 32, 180),
            title_fill: Color::rgba(32, 32, 32, 200),
            title_text: Color::rgb(255, 255, 255),
            item_text: Color::rgb(255, 255, 255),
            hover_fill: Color::rgba(255, 255, 255, 30),
            selected_fill: Color::rgba(255, 255, 255, 50),
            marquee_color: Color::rgb(0, 120, 212),
            show_marquee_border: true,
            check_fill: Color::rgb(0, 120, 212),
            border: Color::TRANSPARENT,
            text_shadow: None,
            label_lines: 1,
            label_size: 100,
            locked: false,
            folded: false,
            highlight: false,
            highlight_fades: false,
            masked: Masking::default(),
            exclude_capture: false,
            drop_into: DropInto::Space,
            placeholder: None,
            notice: None,
            focused_item: Some(1),
            details: None,
            status: None,
            tab_strip: None,
            title_tabs: None,
            title_drop: None,
            filter_bar: None,
            editing: None,
            editing_item: None,
            edit: EditColors {
                fill: Color::TRANSPARENT,
                text: Color::TRANSPARENT,
                selection: Color::TRANSPARENT,
                selection_text: Color::TRANSPARENT,
                border: Color::TRANSPARENT,
            },
            caret_visible: true,
            metrics: ItemMetrics::for_scale(1.0),
            item_layout: ItemLayout::Grid,
            items: vec![ItemVisual {
                id: 1,
                rect: Rect::new(8, 36, 74, 62),
                label: "Item".into(),
                icon: None,
                state: ItemState::Selected,
                hovered: false,
                checked: false,
                cut: false,
                label_color: None,
                cloud_status: deskspace_core::CloudStatus::None,
                cells: Vec::new(),
            }],
            group_headers: Vec::new(),
            show_check_boxes: false,
            check_boxes_persistent: false,
            marquee: None,
            scroll_thumb: None,
            scroll_thumb_x: None,
        };
        PreparedScene::new(scene)
    }

    #[test]
    fn surface_draw_reports_a_wrong_factory_stroke_error() {
        std::thread::spawn(|| {
            // SAFETY: initializes WinRT STA on this fresh test thread; balanced
            // with `RoUninitialize` below if it succeeded.
            let winrt_init = unsafe { RoInitialize(RO_INIT_SINGLETHREADED) };
            // SAFETY: called on this WinRT STA thread with a valid options struct.
            let queue = unsafe {
                CreateDispatcherQueueController(DispatcherQueueOptions {
                    dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_STA,
                })
            }
            .expect("dispatcher queue");
            let compositor = Compositor::new().expect("compositor");
            let device = create_device().expect("d2d device");
            let interop: ICompositorInterop = compositor.cast().expect("compositor interop");
            // SAFETY: `compositor` is live and `device` came from this thread's factory.
            let comp_graphics =
                unsafe { interop.CreateGraphicsDevice(&device) }.expect("composition graphics");
            drop(device);
            let content = comp_graphics
                .CreateDrawingSurface(
                    Size {
                        Width: 1.0,
                        Height: 1.0,
                    },
                    DirectXPixelFormat::B8G8R8A8UIntNormalized,
                    DirectXAlphaMode::Premultiplied,
                )
                .expect("content surface");
            let blur_mask = comp_graphics
                .CreateDrawingSurface(
                    Size {
                        Width: 1.0,
                        Height: 1.0,
                    },
                    DirectXPixelFormat::B8G8R8A8UIntNormalized,
                    DirectXAlphaMode::Premultiplied,
                )
                .expect("blur mask surface");
            // SAFETY: message-only window of the system "Static" class on this thread.
            let hwnd = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("Static"),
                    w!(""),
                    WINDOW_STYLE(0),
                    0,
                    0,
                    160,
                    120,
                    Some(HWND_MESSAGE),
                    None,
                    None,
                    None,
                )
            }
            .expect("message-only test window");
            let window = TestWindow(hwnd);
            let prepared = focused_item_scene();
            let frame = PaintFrame {
                opaque: false,
                backdrop: Backdrop::Acrylic,
                dark: true,
                composed: true,
                screen_origin: Point::default(),
                radius: 8,
                outline_radius: 8.0,
                border: None,
                highlight: 0.0,
            };
            let mut painter =
                Painter::on_surface(&content, &blur_mask, &comp_graphics).expect("surface painter");
            let first = painter.draw(window.0, &prepared, frame, None);
            // Recreate the thread's factories so `focus_stroke` belongs to a
            // different factory than the composition graphics device's.
            release_graphics();
            let second = painter.draw(window.0, &prepared, frame, None);

            drop(painter);
            drop(content);
            drop(blur_mask);
            drop(comp_graphics);
            drop(compositor);
            drop(queue);
            drop(window);
            release_graphics();
            if winrt_init.is_ok() {
                // SAFETY: balances the successful `RoInitialize` above.
                unsafe { RoUninitialize() };
            }

            assert!(first.is_ok(), "matching factory draw failed: {first:?}");
            assert!(
                matches!(
                    second,
                    Err(PlatformError::Win32(ref err)) if err.code() == D2DERR_WRONG_FACTORY
                ),
                "expected D2DERR_WRONG_FACTORY, got {second:?}"
            );
            assert!(!is_device_lost(D2DERR_WRONG_FACTORY));
        })
        .join()
        .unwrap();
    }

    /// A `side` px icon of 1 px black and white squares: as sharp as an
    /// icon gets.
    fn checker_icon(side: u32) -> Icon {
        let pixels: Vec<u8> = (0..side * side)
            .flat_map(|index| match (index % side + index / side) % 2 {
                0 => [0, 0, 0, 255],
                _ => [255, 255, 255, 255],
            })
            .collect();
        Icon::new(side, side, pixels.into_boxed_slice())
    }

    /// The darkest and lightest green among `snapshot`'s opaque pixels in
    /// `rect`, unpremultiplied, if it has any.
    fn green_range(snapshot: &Snapshot, rect: Rect) -> Option<(u32, u32)> {
        let mut range: Option<(u32, u32)> = None;
        for y in rect.y..rect.bottom() {
            for x in rect.x..rect.right() {
                let pixel = snapshot.pixels[(y * snapshot.width + x) as usize];
                let alpha = pixel >> 24;
                if alpha < 240 {
                    continue;
                }
                let green = ((pixel >> 8) & 0xFF) * 255 / alpha;
                range = Some(range.map_or((green, green), |(low, high)| {
                    (low.min(green), high.max(green))
                }));
            }
        }
        range
    }

    /// The longest run of clearly drawn pixels along any row of `rect`.
    fn longest_run(snapshot: &Snapshot, rect: Rect) -> i32 {
        let mut longest = 0;
        for y in rect.y..rect.bottom() {
            let mut run = 0;
            for x in rect.x..rect.right() {
                let alpha = snapshot.pixels[(y * snapshot.width + x) as usize] >> 24;
                run = if alpha > 100 { run + 1 } else { 0 };
                longest = longest.max(run);
            }
        }
        longest
    }

    #[test]
    fn a_masked_scene_draws_what_it_hides_blurred_or_as_bars_and_the_rest_as_it_is() {
        // SAFETY: initialises COM on the test thread; a repeat call is
        // harmless.
        let _ = unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            )
        };
        let mut scene = focused_item_scene().scene().clone();
        scene.focused_item = None;
        scene.tint = Color::TRANSPARENT;
        scene.title_fill = Color::TRANSPARENT;
        scene.title = "Quarterly".into();
        let title = Rect::new(0, 0, 160, scene.title_height);
        let metrics = scene.metrics;
        let item = &mut scene.items[0];
        item.state = ItemState::Normal;
        item.icon = Some(checker_icon(metrics.icon_size as u32));
        item.label = "Quarterly".into();
        let cell = item.rect;
        let icon = Rect::new(
            cell.x + metrics.grid_icon_left(cell.width),
            cell.y + metrics.icon_top,
            metrics.icon_size,
            metrics.icon_size,
        );
        let label = Rect::new(
            cell.x,
            icon.bottom(),
            cell.width,
            cell.bottom() - icon.bottom(),
        );
        // A blur backdrop with no tint draws nothing behind the items.
        let frame = PaintFrame {
            opaque: false,
            backdrop: Backdrop::Blur,
            dark: true,
            composed: false,
            screen_origin: Point::default(),
            radius: 0,
            outline_radius: 0.0,
            border: None,
            highlight: 0.0,
        };
        let render = |masked| {
            let scene = SpaceScene {
                masked,
                ..scene.clone()
            };
            render_snapshot(&PreparedScene::new(scene), frame, 160, 120).expect("a snapshot")
        };
        let sharp = |snapshot: &Snapshot| {
            let (low, high) = green_range(snapshot, icon).expect("the icon is drawn");
            high - low > 200
        };
        // "Quarterly" is about 50 px of 12 px text: one bar, where letters
        // leave gaps.
        let barred = |snapshot: &Snapshot, rect| longest_run(snapshot, rect) >= 30;

        let plain = render(Masking::default());
        assert!(sharp(&plain), "the icon itself is sharp");
        assert!(!barred(&plain, label), "a plain name is letters");
        assert!(!barred(&plain, title), "a plain title is letters");

        let all = render(Masking {
            icons: true,
            names: true,
            titles: true,
        });
        let (low, high) = green_range(&all, icon).expect("a masked icon is drawn blurred");
        assert!(
            high - low < 40,
            "a masked icon is a soft patch: {low}..{high}"
        );
        assert!(barred(&all, label), "a masked name is a bar");
        assert!(barred(&all, title), "a masked title is a bar");

        let names = render(Masking {
            names: true,
            ..Masking::default()
        });
        assert!(sharp(&names), "icons not hidden stay sharp");
        assert!(barred(&names, label), "the names are bars");
        assert!(!barred(&names, title), "a title not hidden is letters");
    }
}
