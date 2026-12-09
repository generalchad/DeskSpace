//! Decodes shell bitmaps, icons, and WIC sources into owned Icon pixels.

use super::graphics::{Graphics, graphics};
use super::*;
use windows::Win32::UI::WindowsAndMessaging::HICON;

/// Copies a 32-bit `HBITMAP` into an owned premultiplied-BGRA `Icon`. The
/// image factory returns icons the shell renders at any size, which `HICON`
/// cannot carry. The caller keeps ownership of `hbitmap`. Needs COM (for WIC).
pub(crate) fn decode_bitmap(hbitmap: HBITMAP) -> Option<Icon> {
    let graphics = graphics().ok()?;
    // SAFETY: `hbitmap` is a live bitmap owned by the caller for this call.
    let source = unsafe {
        graphics
            .wic
            .CreateBitmapFromHBITMAP(hbitmap, HPALETTE::default(), WICBitmapUseAlpha)
            .ok()?
    };
    to_icon(&graphics, &source)
}

/// Copies a thumbnail `HBITMAP` into an owned premultiplied-BGRA thumbnail
/// `Icon`. Opaque 32-bit DIBs with all-zero alpha bytes (common from JPEG and
/// video thumbnail handlers) are promoted to full alpha, while sources carrying
/// real alpha are premultiplied cleanly.
pub(crate) fn decode_thumbnail_bitmap(hbitmap: HBITMAP) -> Option<Icon> {
    let graphics = graphics().ok()?;
    // SAFETY: `hbitmap` is a live bitmap owned by the caller for this call,
    // and the converted pixel buffer is sized from `GetSize`.
    unsafe {
        let source = graphics
            .wic
            .CreateBitmapFromHBITMAP(hbitmap, HPALETTE::default(), WICBitmapUseAlpha)
            .ok()?;
        let converter = graphics.wic.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &source,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )
            .ok()?;
        let (mut width, mut height) = (0u32, 0u32);
        converter.GetSize(&mut width, &mut height).ok()?;
        if width == 0 || height == 0 {
            return None;
        }
        let mut pixels = vec![0u8; width as usize * height as usize * 4].into_boxed_slice();
        converter
            .CopyPixels(std::ptr::null(), width * 4, &mut pixels)
            .ok()?;
        normalize_thumbnail_bgra(&mut pixels);
        Some(Icon::new_thumbnail(width, height, pixels))
    }
}

/// Normalizes straight-alpha BGRA thumbnail pixels into premultiplied BGRA.
/// If every alpha byte is zero, treats the image as opaque (all-255 alpha).
fn normalize_thumbnail_bgra(pixels: &mut [u8]) {
    let any_alpha = pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
    if !any_alpha {
        for px in pixels.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }
        return;
    }
    for px in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(px[3]);
        if alpha < 255 {
            for channel in &mut px[..3] {
                *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
            }
        }
    }
}

/// Copies an `HICON` into an owned premultiplied-BGRA `Icon`. WIC applies the
/// icon's AND mask, so a legacy icon with no alpha channel comes out with its
/// masked pixels transparent, as a 32 bpp icon's alpha does. The caller keeps
/// ownership of `hicon`. Needs COM (for WIC).
/// https://learn.microsoft.com/en-us/windows/win32/api/wincodec/nf-wincodec-iwicimagingfactory-createbitmapfromhicon
pub(crate) fn decode_icon(hicon: HICON) -> Option<Icon> {
    let graphics = graphics().ok()?;
    // SAFETY: `hicon` is a live icon owned by the caller for this call.
    let source = unsafe { graphics.wic.CreateBitmapFromHICON(hicon).ok()? };
    to_icon(&graphics, &source)
}

/// Converts any WIC source to top-down premultiplied BGRA pixels.
pub(super) fn to_icon(graphics: &Graphics, source: &IWICBitmap) -> Option<Icon> {
    // SAFETY: the pixel buffer is sized from the converter's reported
    // dimensions; `source` is a live WIC bitmap.
    unsafe {
        let converter = graphics.wic.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                source,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )
            .ok()?;
        let (mut width, mut height) = (0u32, 0u32);
        converter.GetSize(&mut width, &mut height).ok()?;
        if width == 0 || height == 0 {
            return None;
        }
        let mut pixels = vec![0u8; width as usize * height as usize * 4].into_boxed_slice();
        converter
            .CopyPixels(std::ptr::null(), width * 4, &mut pixels)
            .ok()?;
        Some(Icon::new(width, height, pixels))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, ICONINFO};

    /// A 2x1 icon from 32 bpp BGRA `color` and a 1 bpp AND `mask` row (set
    /// bits are transparent; the row is padded to a WORD).
    fn icon(color: [[u8; 4]; 2], mask: u8) -> HICON {
        // SAFETY: both bitmaps are built from buffers of the size they
        // describe; CreateIconIndirect copies them, so they are deleted here.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let color_bitmap = CreateBitmap(2, 1, 1, 32, Some(color.as_ptr().cast()));
            let mask_bitmap = CreateBitmap(2, 1, 1, 1, Some([mask, 0].as_ptr().cast()));
            let info = ICONINFO {
                fIcon: true.into(),
                hbmMask: mask_bitmap,
                hbmColor: color_bitmap,
                ..Default::default()
            };
            let icon = CreateIconIndirect(&info).expect("icon");
            let _ = DeleteObject(color_bitmap.into());
            let _ = DeleteObject(mask_bitmap.into());
            icon
        }
    }

    fn decoded(hicon: HICON) -> Vec<u8> {
        let pixels = decode_icon(hicon).expect("decode").pixels().to_vec();
        // SAFETY: the icon was created by `icon` and is not used again.
        let _ = unsafe { DestroyIcon(hicon) };
        pixels
    }

    #[test]
    fn a_legacy_icon_takes_its_transparency_from_the_mask() {
        // No alpha anywhere: the left pixel is masked out, the right opaque.
        let pixels = decoded(icon([[0, 0, 0, 0], [10, 20, 30, 0]], 0b1000_0000));
        assert_eq!(pixels, [0, 0, 0, 0, 10, 20, 30, 255]);
    }

    #[test]
    fn an_alpha_icon_comes_out_premultiplied() {
        let pixels = decoded(icon([[200, 100, 50, 255], [200, 100, 50, 51]], 0));
        assert_eq!(pixels, [200, 100, 50, 255, 40, 20, 10, 51]);
    }

    #[test]
    fn normalize_thumbnail_bgra_promotes_all_zero_alpha_and_premultiplies_real_alpha() {
        let mut zero_alpha = [10, 20, 30, 0, 40, 50, 60, 0];
        normalize_thumbnail_bgra(&mut zero_alpha);
        assert_eq!(zero_alpha, [10, 20, 30, 255, 40, 50, 60, 255]);

        let mut real_alpha = [200, 100, 50, 255, 200, 100, 50, 51];
        normalize_thumbnail_bgra(&mut real_alpha);
        assert_eq!(real_alpha, [200, 100, 50, 255, 40, 20, 10, 51]);
    }

    #[test]
    fn decode_thumbnail_bitmap_handles_zero_alpha_and_transparent_dibs() {
        // SAFETY: both bitmaps are created from stack buffers and deleted immediately.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let zero_alpha_pixels: [[u8; 4]; 2] = [[15, 25, 35, 0], [45, 55, 65, 0]];
            let opaque_bmp = CreateBitmap(2, 1, 1, 32, Some(zero_alpha_pixels.as_ptr().cast()));
            let opaque = decode_thumbnail_bitmap(opaque_bmp).expect("opaque thumbnail");
            let _ = DeleteObject(opaque_bmp.into());
            assert!(opaque.is_thumbnail());
            assert!(opaque.is_opaque());
            assert_eq!(opaque.pixels(), [15, 25, 35, 255, 45, 55, 65, 255]);

            let alpha_pixels: [[u8; 4]; 2] = [[200, 100, 50, 255], [200, 100, 50, 51]];
            let alpha_bmp = CreateBitmap(2, 1, 1, 32, Some(alpha_pixels.as_ptr().cast()));
            let transparent = decode_thumbnail_bitmap(alpha_bmp).expect("alpha thumbnail");
            let _ = DeleteObject(alpha_bmp.into());
            assert!(transparent.is_thumbnail());
            assert!(!transparent.is_opaque());
            assert_eq!(transparent.pixels(), [200, 100, 50, 255, 40, 20, 10, 51]);
        }
    }
}
