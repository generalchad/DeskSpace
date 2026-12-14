//! Privacy mode's drawing (ROADMAP D34): a masked space's icons, blurred or
//! pixelated, and its names and titles as bars, as `SpaceScene::masked`
//! says. A hidden text arrives already redacted, so no name reaches the
//! painter; the bars keep the placeholders from reading as text.

use windows::Win32::Graphics::Direct2D::Common::{
    D2D_SIZE_F, D2D1_BORDER_MODE_HARD, D2D1_COMPOSITE_MODE_SOURCE_OVER,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
    D2D1_GAUSSIANBLUR_PROP_BORDER_MODE, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_PROPERTY_TYPE_ENUM, D2D1_PROPERTY_TYPE_FLOAT,
    ID2D1DeviceContext,
};
use windows::Win32::Graphics::DirectWrite::DWRITE_PARAGRAPH_ALIGNMENT_FAR;
use windows::core::Interface;

use super::*;
use crate::render::privacy::{self, Align, BarBox, LETTER_SHARE, PIXELATE_BLOCKS, SPACE_SHARE};

/// The blur's standard deviation as a share of the icon's longer side: the
/// icon becomes a soft patch of its colors, and its shape is gone.
const BLUR_SHARE: f32 = 1.0 / 8.0;
/// A bar's height as a share of the font size: between a lowercase letter's
/// height and a capital's, centered in its line.
const BAR_HEIGHT_SHARE: f32 = 0.6;
/// A line's height as a share of the font size: Segoe UI's line spacing, the
/// 16 px a label line gets for the label's 12 px font.
const LINE_SHARE: f32 = 4.0 / 3.0;
/// How opaque a bar is against the text's color, so it reads as a stand-in
/// rather than as text.
const BAR_ALPHA: u8 = 150;

/// The masked pictures of a painter's item icons, keyed by `Icon::id` as its
/// icon cache is. Each is made once, before a paint's draw begins, and they
/// go with the device.
#[derive(Default)]
pub(super) struct MaskedIcons(HashMap<u64, ID2D1Bitmap>);

impl MaskedIcons {
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// Drops the pictures of icons `scene` no longer shows.
    pub(super) fn retain(&mut self, scene: &SpaceScene) {
        if self.0.is_empty() {
            return;
        }
        self.0.retain(|id, _| {
            scene
                .items
                .iter()
                .any(|item| item.icon.as_ref().is_some_and(|icon| icon.id() == *id))
        });
    }
}

impl Painter {
    /// Makes the masked picture of each icon `prepared` shows that has none
    /// yet, through `target`, when the scene hides its icons. Blurring draws
    /// on a target of its own, so this runs before the window's draw begins,
    /// as Pixelate's small scene does.
    pub(super) fn mask_icons(&mut self, target: &ID2D1RenderTarget, prepared: &PreparedScene) {
        if !prepared.scene.masked.icons {
            return;
        }
        let icons = prepared
            .scene
            .items
            .iter()
            .filter_map(|item| item.icon.as_ref());
        for icon in icons {
            if self.masked.0.contains_key(&icon.id()) {
                continue;
            }
            let Some(source) = self.bitmap_for(target, icon) else {
                continue;
            };
            if let Some(picture) = masked_picture(target, icon, &source) {
                self.masked.0.insert(icon.id(), picture);
            }
        }
    }

    /// What an item's `icon` is drawn with: while `masked` hides icons its
    /// masked picture, and nothing while it has none, since a masked icon is
    /// never shown itself.
    pub(super) fn item_bitmap(
        &mut self,
        target: &ID2D1RenderTarget,
        icon: &Icon,
        masked: bool,
    ) -> Option<ID2D1Bitmap> {
        if masked {
            self.masked.0.get(&icon.id()).cloned()
        } else {
            self.bitmap_for(target, icon)
        }
    }
}

/// `icon`'s masked picture, made through `target` from `source`, its bitmap:
/// blurred where the target can run a Direct2D effect, else pixelated on the
/// CPU.
fn masked_picture(
    target: &ID2D1RenderTarget,
    icon: &Icon,
    source: &ID2D1Bitmap,
) -> Option<ID2D1Bitmap> {
    match blurred(target, icon, source) {
        Ok(picture) => Some(picture),
        Err(error) => {
            tracing::debug!(%error, "icon not blurred; pixelating it");
            let (width, height) = (icon.width(), icon.height());
            let pixels = privacy::pixelate(icon.pixels(), width, height, PIXELATE_BLOCKS);
            upload_icon(target, &Icon::new(width, height, pixels.into_boxed_slice()))
        }
    }
}

/// `source`, `icon`'s bitmap, blurred on a target compatible with `target`,
/// so the picture draws wherever `source` does. Fails where that target is
/// no device context, which an effect needs.
/// https://learn.microsoft.com/en-us/windows/win32/direct2d/gaussian-blur
fn blurred(
    target: &ID2D1RenderTarget,
    icon: &Icon,
    source: &ID2D1Bitmap,
) -> windows::core::Result<ID2D1Bitmap> {
    let deviation = icon.width().max(icon.height()) as f32 * BLUR_SHARE;
    // SAFETY: live objects of this painter's device and fully initialised
    // locals; the scratch target's draw ends before its bitmap is taken.
    unsafe {
        // The format is named, as for Pixelate's target: a composition
        // surface's resources come from a context with none to inherit.
        let scratch = target.CreateCompatibleRenderTarget(
            Some(&D2D_SIZE_F {
                width: icon.width() as f32,
                height: icon.height() as f32,
            }),
            None,
            Some(&PREMULTIPLIED_BGRA),
            D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
        )?;
        let context: ID2D1DeviceContext = scratch.cast()?;
        let blur = context.CreateEffect(&CLSID_D2D1GaussianBlur)?;
        blur.SetInput(0, source, true);
        blur.SetValue(
            D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
            D2D1_PROPERTY_TYPE_FLOAT,
            &deviation.to_le_bytes(),
        )?;
        // A hard border keeps the picture the icon's size: it fades toward
        // its edges instead of spilling past them.
        blur.SetValue(
            D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
            D2D1_PROPERTY_TYPE_ENUM,
            &(D2D1_BORDER_MODE_HARD.0 as u32).to_le_bytes(),
        )?;
        let output = blur.GetOutput()?;
        scratch.BeginDraw();
        scratch.Clear(Some(&color_f(Color::TRANSPARENT)));
        context.DrawImage(
            &output,
            None,
            None,
            D2D1_INTERPOLATION_MODE_LINEAR,
            D2D1_COMPOSITE_MODE_SOURCE_OVER,
        );
        scratch.EndDraw(None, None)?;
        scratch.GetBitmap()
    }
}

/// Draws `text` as `draw_text` does, unless it is `hidden`, as the scene's
/// `Masking` says for the part it names: then each of its words is a bar
/// (`draw_bars`).
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
pub(super) unsafe fn draw_name(
    ctx: DrawContext,
    hidden: bool,
    text: &[u16],
    format: &IDWriteTextFormat,
    rect: D2D_RECT_F,
    color: Color,
    shadow: Option<Color>,
) {
    // SAFETY: the caller is inside BeginDraw/EndDraw.
    unsafe {
        if hidden {
            draw_bars(ctx, text, format, rect, color, shadow);
        } else {
            draw_text(ctx.target, ctx.brush, text, format, rect, color, shadow);
        }
    }
}

/// Draws the redacted `text` as rounded bars, one per word, where `format`
/// would set its words in `rect`: at the format's size and alignment, on as
/// many lines as `rect` holds when the format wraps, with `draw_text`'s
/// shadow. A format's settings are plain reads, so nothing is allocated.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
unsafe fn draw_bars(
    ctx: DrawContext,
    text: &[u16],
    format: &IDWriteTextFormat,
    rect: D2D_RECT_F,
    color: Color,
    shadow: Option<Color>,
) {
    let DrawContext { target, brush, .. } = ctx;
    // SAFETY: reads of a live text format.
    let (size, align, wrapping, paragraph) = unsafe {
        (
            format.GetFontSize(),
            format.GetTextAlignment(),
            format.GetWordWrapping(),
            format.GetParagraphAlignment(),
        )
    };
    let pitch = size * LINE_SHARE;
    let height = rect.bottom - rect.top;
    let layout = BarBox {
        width: rect.right - rect.left,
        letter: size * LETTER_SHARE,
        space: size * SPACE_SHARE,
        align: if align == DWRITE_TEXT_ALIGNMENT_CENTER {
            Align::Center
        } else if align == DWRITE_TEXT_ALIGNMENT_TRAILING {
            Align::Trailing
        } else {
            Align::Leading
        },
        lines: if wrapping == DWRITE_WORD_WRAPPING_NO_WRAP {
            1
        } else {
            ((height / pitch).round() as u32).max(1)
        },
    };
    let block = privacy::line_count(text, layout) as f32 * pitch;
    let top = if paragraph == DWRITE_PARAGRAPH_ALIGNMENT_CENTER {
        rect.top + (height - block) / 2.0
    } else if paragraph == DWRITE_PARAGRAPH_ALIGNMENT_FAR {
        rect.bottom - block
    } else {
        rect.top
    };
    let thickness = (size * BAR_HEIGHT_SHARE).round().max(1.0);
    for bar in privacy::bars(text, layout) {
        let middle = top + (bar.line as f32 + 0.5) * pitch;
        let left = (rect.left + bar.left).round();
        let right = (rect.left + bar.left + bar.width).round().max(left + 1.0);
        let bar_top = (middle - thickness / 2.0).round();
        let bar_rect = rect_f(left, bar_top, right, bar_top + thickness);
        let radius = thickness.min(right - left) / 2.0;
        // SAFETY: the caller is inside BeginDraw/EndDraw.
        unsafe {
            if let Some(shadow) = shadow {
                let below = rect_f(
                    left + 1.0,
                    bar_top + 1.0,
                    right + 1.0,
                    bar_top + thickness + 1.0,
                );
                fill_rounded(target, brush, below, radius, shadow.fade(BAR_ALPHA));
            }
            fill_rounded(target, brush, bar_rect, radius, color.fade(BAR_ALPHA));
        }
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Graphics::Direct2D::D2D1_DEVICE_CONTEXT_OPTIONS_NONE;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
    };

    use super::*;

    /// Blurs a 40 x 24 icon on `target`, and says how large the picture is.
    fn blurred_size(target: &ID2D1RenderTarget) -> (u32, u32) {
        let icon = Icon::new(40, 24, vec![200; 40 * 24 * 4].into_boxed_slice());
        let source = upload_icon(target, &icon).expect("the icon uploads");
        let picture = blurred(target, &icon, &source).expect("the target blurs");
        // SAFETY: a live bitmap.
        let size = unsafe { picture.GetPixelSize() };
        (size.width, size.height)
    }

    #[test]
    fn every_target_a_space_draws_on_blurs_an_icon_to_its_size() {
        // SAFETY: initialises COM on the test thread; a repeat call is
        // harmless.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let graphics = graphics().expect("graphics");
        // A window drawn without composition has a render target of its own.
        // SAFETY: a hidden window made and destroyed on this thread, and a
        // target for it made from fully initialised locals.
        unsafe {
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Static"),
                w!("blur test"),
                WS_POPUP,
                -30000,
                -30000,
                64,
                64,
                None,
                None,
                None,
                None,
            )
            .expect("a test window");
            let properties = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: window,
                pixelSize: D2D_SIZE_U {
                    width: 64,
                    height: 64,
                },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let target = graphics
                .d2d
                .CreateHwndRenderTarget(&render_target_properties(), &properties)
                .expect("a window target");
            assert_eq!(blurred_size(&target.into()), (40, 24));
            let _ = DestroyWindow(window);
        }
        // A composition surface's resources come from a device context with
        // no target bound (`canvas.rs`).
        let device = graphics.create_device().expect("a Direct2D device");
        // SAFETY: a live device.
        let context = unsafe { device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }
            .expect("a device context");
        assert_eq!(blurred_size(&context.into()), (40, 24));
        // The Magic lamp's snapshot draws on a WIC bitmap (`snapshot.rs`).
        // SAFETY: a bitmap and its target made for this test only.
        let target = unsafe {
            let bitmap = graphics
                .wic
                .CreateBitmap(64, 64, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)
                .expect("a WIC bitmap");
            graphics
                .d2d
                .CreateWicBitmapRenderTarget(&bitmap, &render_target_properties())
                .expect("a WIC target")
        };
        assert_eq!(blurred_size(&target), (40, 24));
    }
}
