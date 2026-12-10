//! Reading icons from the shell: the image factory, the classic fallback,
//! overlays, and the resampling the cache shares.

use std::ffi::OsStr;
use std::path::Path;

use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{DeleteObject, HBITMAP};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL, FILE_FLAGS_AND_ATTRIBUTES,
};
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::{
    IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SHFILEINFOW,
    SHGFI_ADDOVERLAYS, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_LINKOVERLAY, SHGFI_OVERLAYINDEX,
    SHGFI_USEFILEATTRIBUTES, SHGSI_ICON, SHGSI_LARGEICON, SHGSI_SYSICONINDEX, SHGetFileInfoW,
    SHGetImageList, SHGetStockIconInfo, SHIL_EXTRALARGE, SHIL_JUMBO, SHIL_LARGE, SHIL_SMALL,
    SHSTOCKICONID, SHSTOCKICONINFO, SIID_DRIVENETDISABLED, SIID_FOLDER, SIID_WARNING,
    SIIGBF_ICONONLY, SIIGBF_INCACHEONLY, SIIGBF_RESIZETOFIT, SIIGBF_THUMBNAILONLY,
};
use windows::Win32::UI::WindowsAndMessaging::DestroyIcon;
use windows::core::{Interface, PCWSTR};

use crate::render::Icon;
use crate::render::d2d::{decode_bitmap, decode_icon, decode_thumbnail_bitmap};
use crate::win32::shell_items::shell_path;

/// Renders `path` as an icon `size` pixels square, with the shell's overlay
/// (shortcut arrow, sync badge) drawn over it as Explorer does. The base image
/// comes from the shell's image factory, which draws crisp icons at any size
/// (`HICON` only goes up to the small/large system sizes); paths the factory
/// cannot render fall back to the classic shell icon.
pub(super) fn load_icon(path: &Path, size: i32, overlay_size: u8) -> Option<Icon> {
    let size = size.clamp(1, 1024) as u32;
    let base = load_base_icon(path, size).or_else(|| load_classic_icon(path))?;
    let base = resample(&base, size);
    match overlay_index(path).and_then(|overlay| load_overlay_image(overlay, size, overlay_size)) {
        Some(overlay) => Some(composite_overlay(&base, &overlay)),
        None => Some(base),
    }
}

/// Extracts an Explorer-style thumbnail for `path` fitting within `size`
/// pixels while preserving aspect ratio, with any shell overlay anchored to
/// the fitted thumbnail's bottom-left corner. When `cache_only` is true, only
/// already-cached shell thumbnails are returned (`SIIGBF_INCACHEONLY`).
pub(super) fn load_thumbnail(
    path: &Path,
    size: i32,
    overlay_size: u8,
    cache_only: bool,
) -> Option<Icon> {
    let size = size.clamp(1, 1024) as u32;
    let wide = shell_path(path);
    // SAFETY: `wide` is NUL-terminated and outlives the parse; `factory` is a
    // live shell image factory and `bitmap` is deleted right after decoding.
    let raw = unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let mut flags = SIIGBF_THUMBNAILONLY | SIIGBF_RESIZETOFIT;
        if cache_only {
            flags |= SIIGBF_INCACHEONLY;
        }
        let bitmap: HBITMAP = factory
            .GetImage(
                SIZE {
                    cx: size as i32,
                    cy: size as i32,
                },
                flags,
            )
            .ok()?;
        let thumb = decode_thumbnail_bitmap(bitmap);
        let _ = DeleteObject(bitmap.into());
        thumb
    }?;
    let fitted = resample_fit(&raw, size);
    let Some(overlay) = overlay_index(path).and_then(|index| load_raw_overlay_image(index, size))
    else {
        return Some(fitted);
    };
    let target_side = (size * u32::from(overlay_size) / 100).max(1);
    Some(composite_overlay_bottom_left(
        &fitted,
        &overlay,
        target_side,
    ))
}

/// A lens title's folder icon when the folder can be listed: its own shell
/// icon, else the generic folder icon. Sized by `resample`, so the title bar
/// gets a crisp icon at any DPI.
pub(super) fn load_folder_icon(path: &Path, size: u32) -> Option<Icon> {
    let base = load_base_icon(path, size).or_else(load_generic_folder_icon)?;
    Some(resample(&base, size))
}

/// How large the warning badge is relative to the folder icon for a missing
/// lens folder, matching standard shell corner overlays.
const MISSING_BADGE_PERCENT: u8 = 50;

/// Windows' shell stock icon for `id`, fetched from the system image list
/// nearest `size` so it stays sharp at any DPI, falling back to `SHGSI_ICON`.
/// https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shgetstockiconinfo
fn load_stock_icon(id: SHSTOCKICONID, size: u32) -> Option<Icon> {
    let mut info = SHSTOCKICONINFO {
        cbSize: std::mem::size_of::<SHSTOCKICONINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is sized for `SHGetStockIconInfo`; when `SHGSI_SYSICONINDEX`
    // succeeds, `iSysImageIndex` names an entry in the shell image list, and
    // any returned `HICON` is destroyed right after decoding.
    let raw = unsafe {
        if SHGetStockIconInfo(id, SHGSI_SYSICONINDEX, &mut info).is_ok()
            && info.iSysImageIndex >= 0
            && let Some(list) = system_image_list(size)
            && let Ok(hicon) = list.GetIcon(info.iSysImageIndex, ILD_TRANSPARENT.0)
        {
            let icon = decode_icon(hicon);
            let _ = DestroyIcon(hicon);
            icon
        } else {
            info = SHSTOCKICONINFO {
                cbSize: std::mem::size_of::<SHSTOCKICONINFO>() as u32,
                ..Default::default()
            };
            SHGetStockIconInfo(id, SHGSI_ICON | SHGSI_LARGEICON, &mut info).ok()?;
            if info.hIcon.is_invalid() {
                return None;
            }
            let icon = decode_icon(info.hIcon);
            let _ = DestroyIcon(info.hIcon);
            icon
        }
    }?;
    Some(resample(&raw, size))
}

/// The folder stock icon (`SIID_FOLDER`) with a small warning badge
/// (`SIID_WARNING`) at its bottom right, for a missing lens folder.
pub(super) fn load_missing_folder_icon(size: u32) -> Option<Icon> {
    let folder = load_stock_icon(SIID_FOLDER, size)
        .or_else(|| load_generic_folder_icon().map(|icon| resample(&icon, size)))?;
    match load_stock_icon(SIID_WARNING, size) {
        Some(warning) => {
            let badge = scale_badge_to_bottom_right(&warning, size, MISSING_BADGE_PERCENT);
            Some(composite_overlay(&folder, &badge))
        }
        None => Some(folder),
    }
}

/// Windows' disconnected network drive stock icon (`SIID_DRIVENETDISABLED`),
/// for a lens on an unreachable UNC share or disconnected mapped drive.
pub(super) fn load_network_folder_icon(size: u32) -> Option<Icon> {
    load_stock_icon(SIID_DRIVENETDISABLED, size)
        .or_else(|| load_generic_folder_icon().map(|icon| resample(&icon, size)))
}

/// The shell's generic folder icon, read from the file attributes rather than
/// from the disk: `SHGFI_USEFILEATTRIBUTES` makes `SHGetFileInfoW` trust
/// `FILE_ATTRIBUTE_DIRECTORY`, so a folder that is gone is never touched.
/// https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shgetfileinfow
pub(super) fn load_generic_folder_icon() -> Option<Icon> {
    load_attribute_icon("folder", FILE_ATTRIBUTE_DIRECTORY)
}

/// The shell's generic icon for a file with no extension, without the disk,
/// as `load_generic_folder_icon` is.
pub(super) fn load_generic_file_icon() -> Option<Icon> {
    load_attribute_icon("file", FILE_ATTRIBUTE_NORMAL)
}

fn load_attribute_icon(name: &str, attributes: FILE_FLAGS_AND_ATTRIBUTES) -> Option<Icon> {
    let wide = shell_path(Path::new(name));
    let mut info = SHFILEINFOW::default();
    let flags = SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES;
    // SAFETY: `wide` is NUL-terminated and `info` is a valid out-structure. The
    // returned HICON is ours and destroyed after its pixels are copied out.
    unsafe {
        let result = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            attributes,
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            flags,
        );
        if result == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let icon = decode_icon(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        icon
    }
}

/// Whether `path` is a shortcut, which Windows marks with the link arrow.
fn is_shortcut(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("lnk") || extension.eq_ignore_ascii_case("url")
        })
}

/// The classic 32 px `SHGetFileInfoW` icon, without overlays, for paths the
/// image factory rejects (some virtual and shortcut targets).
fn load_classic_icon(path: &Path) -> Option<Icon> {
    let wide = shell_path(path);
    let mut info = SHFILEINFOW::default();
    let flags = SHGFI_ICON | SHGFI_LARGEICON;
    // SAFETY: `wide` is NUL-terminated and `info` is a valid out-structure. The
    // returned HICON is ours and destroyed after its pixels are copied out.
    unsafe {
        let result = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            flags,
        );
        if result == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let icon = decode_icon(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        icon
    }
}

fn load_base_icon(path: &Path, size: u32) -> Option<Icon> {
    let wide = shell_path(path);
    // SAFETY: `wide` is NUL-terminated and outlives the parse.
    let item: IShellItem =
        unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) }.ok()?;
    shell_item_icon(&item, size)
}

/// Renders a shell item's icon `size` pixels square with the shell's image
/// factory, without overlays. Works for virtual items with no path, such as
/// apps in the Applications folder.
pub(crate) fn shell_item_icon(item: &IShellItem, size: u32) -> Option<Icon> {
    // SAFETY: `item` is live; the image factory and its bitmap are released
    // below, after the pixels are copied.
    unsafe {
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let bitmap: HBITMAP = factory
            .GetImage(
                SIZE {
                    cx: size as i32,
                    cy: size as i32,
                },
                SIIGBF_ICONONLY,
            )
            .ok()?;
        let icon = decode_bitmap(bitmap);
        let _ = DeleteObject(bitmap.into());
        icon
    }
}

/// The 1-based overlay index Explorer would draw on `path`, or `None` when it
/// draws none. `ADDOVERLAYS` asks the registered overlay handlers (sync badges
/// and the like); `LINKOVERLAY` adds the link arrow, and is passed only for
/// shortcuts because it arrows any file it is given.
/// https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shgetfileinfow
fn overlay_index(path: &Path) -> Option<i32> {
    let wide = shell_path(path);
    let mut flags = SHGFI_ICON | SHGFI_OVERLAYINDEX | SHGFI_ADDOVERLAYS;
    if is_shortcut(path) {
        flags |= SHGFI_LINKOVERLAY;
    }
    let mut info = SHFILEINFOW::default();
    // SAFETY: `wide` is NUL-terminated and `info` is a valid out-structure of
    // the size passed. OVERLAYINDEX requires ICON, so an HICON comes back too;
    // it is ours and destroyed at once.
    unsafe {
        let result = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            flags,
        );
        if !info.hIcon.is_invalid() {
            let _ = DestroyIcon(info.hIcon);
        }
        if result == 0 {
            return None;
        }
    }
    // OVERLAYINDEX returns the overlay index in the upper eight bits of iIcon.
    let overlay = (info.iIcon as u32 >> 24) as i32;
    (overlay != 0).then_some(overlay)
}

/// The overlay image `overlay` from the system image list nearest `size`, sized
/// to `overlay_size` percent of `size` and anchored where Explorer draws it: the
/// glyph sits in the bottom-left corner of the full icon, so the scaled image is
/// placed flush to that corner of a `size`-square transparent canvas. The
/// returned image is full `size` square, ready to composite over the base.
/// https://learn.microsoft.com/en-us/windows/win32/api/commoncontrols/nf-commoncontrols-iimagelist-getoverlayimage
fn load_raw_overlay_image(overlay: i32, size: u32) -> Option<Icon> {
    let list = system_image_list(size)?;
    // SAFETY: `list` is a live image list; the HICON `GetIcon` creates is ours
    // and destroyed after its pixels are copied out.
    unsafe {
        let index = list.GetOverlayImage(overlay).ok()?;
        let hicon = list.GetIcon(index, ILD_TRANSPARENT.0).ok()?;
        let icon = decode_icon(hicon);
        let _ = DestroyIcon(hicon);
        icon
    }
}

fn load_overlay_image(overlay: i32, size: u32, overlay_size: u8) -> Option<Icon> {
    let icon = load_raw_overlay_image(overlay, size)?;
    Some(scale_overlay_to_corner(&icon, size, overlay_size))
}

/// `icon` (a full-icon-sized overlay image) scaled to `overlay_size` percent of
/// `size` and placed in the bottom-left corner of a `size`-square transparent
/// canvas, where Explorer draws overlays.
fn scale_overlay_to_corner(icon: &Icon, size: u32, overlay_size: u8) -> Icon {
    let side = (size * u32::from(overlay_size) / 100).max(1);
    place_overlay_bottom_left(icon, size, size, side)
}

fn place_overlay_bottom_left(overlay: &Icon, canvas_w: u32, canvas_h: u32, side: u32) -> Icon {
    let scaled = resample(overlay, side.max(1));
    let (width, height) = (scaled.width(), scaled.height());
    let mut canvas = vec![0u8; (canvas_w * canvas_h * 4) as usize];
    let top = canvas_h.saturating_sub(height);
    for y in 0..height.min(canvas_h) {
        for x in 0..width.min(canvas_w) {
            let from = ((y * width + x) * 4) as usize;
            let to = (((top + y) * canvas_w + x) * 4) as usize;
            canvas[to..to + 4].copy_from_slice(&scaled.pixels()[from..from + 4]);
        }
    }
    Icon::new(canvas_w, canvas_h, canvas.into_boxed_slice())
}

/// Composites `overlay` into the bottom-left corner of `base` (which may be
/// non-square), clamping the overlay badge so it stays inside `base`.
fn composite_overlay_bottom_left(base: &Icon, overlay: &Icon, target_side: u32) -> Icon {
    let side = target_side.min(base.width()).min(base.height()).max(1);
    let placed = place_overlay_bottom_left(overlay, base.width(), base.height(), side);
    composite_overlay(base, &placed)
}

/// `icon` scaled to `badge_percent` of `size` and placed in the bottom-right
/// corner of a `size`-square transparent canvas, for reason badges.
fn scale_badge_to_bottom_right(icon: &Icon, size: u32, badge_percent: u8) -> Icon {
    let scaled = resample(icon, (size * badge_percent as u32 / 100).max(1));
    let (width, height) = (scaled.width(), scaled.height());
    let mut canvas = vec![0u8; (size * size * 4) as usize];
    let left = size.saturating_sub(width);
    let top = size.saturating_sub(height);
    for y in 0..height.min(size) {
        for x in 0..width.min(size) {
            let from = ((y * width + x) * 4) as usize;
            let to = (((top + y) * size + left + x) * 4) as usize;
            canvas[to..to + 4].copy_from_slice(&scaled.pixels()[from..from + 4]);
        }
    }
    Icon::new(size, size, canvas.into_boxed_slice())
}

/// The smallest system image list whose icons are at least `size` pixels, or
/// the largest one when none is, so the overlay is only ever scaled down.
/// https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shgetimagelist
fn system_image_list(size: u32) -> Option<IImageList> {
    let mut largest: Option<(i32, IImageList)> = None;
    for kind in [SHIL_SMALL, SHIL_LARGE, SHIL_EXTRALARGE, SHIL_JUMBO] {
        // SAFETY: plain out-parameter calls on a live, shell-owned image list.
        let Some((width, list)) = (unsafe {
            SHGetImageList::<IImageList>(kind as i32)
                .ok()
                .and_then(|list| {
                    let (mut width, mut height) = (0, 0);
                    list.GetIconSize(&mut width, &mut height).ok()?;
                    Some((width, list))
                })
        }) else {
            continue;
        };
        if width >= size as i32 {
            return Some(list);
        }
        if largest.as_ref().is_none_or(|(best, _)| width > *best) {
            largest = Some((width, list));
        }
    }
    largest.map(|(_, list)| list)
}

/// `icon` scaled to `size` square by area averaging, which keeps a downscaled
/// glyph's thin outline instead of dropping rows as nearest-neighbor does.
/// Returns `icon` itself when it is already that size.
pub(crate) fn resample(icon: &Icon, size: u32) -> Icon {
    resample_to(icon, size, size)
}

/// Scales `icon` proportionally to fit within `max_size` on its longest side
/// without upscaling smaller images.
pub(super) fn resample_fit(icon: &Icon, max_size: u32) -> Icon {
    let (width, height) = (icon.width(), icon.height());
    if width == 0 || height == 0 || max_size == 0 || (width <= max_size && height <= max_size) {
        return icon.clone();
    }
    let scale = max_size as f32 / width.max(height) as f32;
    let target_w = ((width as f32 * scale).round() as u32).clamp(1, max_size);
    let target_h = ((height as f32 * scale).round() as u32).clamp(1, max_size);
    resample_to(icon, target_w, target_h)
}

fn resample_to(icon: &Icon, target_w: u32, target_h: u32) -> Icon {
    let (width, height) = (icon.width(), icon.height());
    if (width, height) == (target_w, target_h)
        || width == 0
        || height == 0
        || target_w == 0
        || target_h == 0
    {
        return icon.clone();
    }
    let source = icon.pixels();
    let (scale_x, scale_y) = (
        width as f32 / target_w as f32,
        height as f32 / target_h as f32,
    );
    let mut out = vec![0u8; (target_w * target_h * 4) as usize];
    for y in 0..target_h {
        let (top, bottom) = (y as f32 * scale_y, (y + 1) as f32 * scale_y);
        for x in 0..target_w {
            let (left, right) = (x as f32 * scale_x, (x + 1) as f32 * scale_x);
            let mut sum = [0f32; 4];
            let mut area = 0f32;
            for sy in top.floor() as u32..(bottom.ceil() as u32).min(height) {
                let cover_y = (bottom.min(sy as f32 + 1.0) - top.max(sy as f32)).max(0.0);
                for sx in left.floor() as u32..(right.ceil() as u32).min(width) {
                    let cover_x = (right.min(sx as f32 + 1.0) - left.max(sx as f32)).max(0.0);
                    let weight = cover_x * cover_y;
                    let from = ((sy * width + sx) * 4) as usize;
                    for (channel, total) in sum.iter_mut().enumerate() {
                        *total += source[from + channel] as f32 * weight;
                    }
                    area += weight;
                }
            }
            if area > 0.0 {
                let to = ((y * target_w + x) * 4) as usize;
                for (channel, total) in sum.iter().enumerate() {
                    out[to + channel] = (total / area).round().min(255.0) as u8;
                }
            }
        }
    }
    if icon.is_thumbnail() {
        Icon::new_thumbnail(target_w, target_h, out.into_boxed_slice())
    } else {
        Icon::new(target_w, target_h, out.into_boxed_slice())
    }
}

/// Draws `overlay` over `base`, source-over. Both are premultiplied BGRA and
/// the same size.
fn composite_overlay(base: &Icon, overlay: &Icon) -> Icon {
    let mut out = base.pixels().to_vec();
    for (destination, source) in out
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(overlay.pixels().as_chunks::<4>().0.iter())
    {
        let alpha = source[3] as u16;
        if alpha == 0 {
            continue;
        }
        for channel in 0..4 {
            let under = destination[channel] as u16;
            destination[channel] =
                (source[channel] as u16 + (under * (255 - alpha) + 127) / 255).min(255) as u8;
        }
    }
    if base.is_thumbnail() {
        Icon::new_thumbnail(base.width(), base.height(), out.into_boxed_slice())
    } else {
        Icon::new(base.width(), base.height(), out.into_boxed_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(r: u8, g: u8, b: u8, a: u8) -> Icon {
        Icon::new(1, 1, vec![r, g, b, a].into_boxed_slice())
    }

    #[test]
    fn an_opaque_overlay_replaces_the_base() {
        let base = pixel(255, 0, 0, 255);
        let overlay = pixel(0, 0, 255, 255);
        let combined = composite_overlay(&base, &overlay);
        assert_eq!(combined.pixels(), [0, 0, 255, 255]);
    }

    #[test]
    fn a_transparent_overlay_leaves_the_base() {
        let base = pixel(255, 0, 0, 255);
        let overlay = pixel(0, 0, 255, 0);
        let combined = composite_overlay(&base, &overlay);
        assert_eq!(combined.pixels(), [255, 0, 0, 255]);
    }

    #[test]
    fn a_half_transparent_overlay_blends() {
        let base = pixel(200, 0, 0, 255);
        let overlay = pixel(0, 0, 0, 128);
        let combined = composite_overlay(&base, &overlay);
        // out = 0 + 200 * (255 - 128)/255 = 99.6 -> 100 (premultiplied red).
        assert_eq!(combined.pixels()[0], 100);
        assert_eq!(combined.pixels()[3], 255);
    }

    #[test]
    fn resampling_to_the_same_size_keeps_the_pixels() {
        let pixels: Vec<u8> = (0..16).collect();
        let original = Icon::new(2, 2, pixels.clone().into_boxed_slice());
        assert_eq!(resample(&original, 2).pixels(), pixels.as_slice());
    }

    #[test]
    fn downscaling_averages_the_covered_pixels() {
        let quad = Icon::new(
            2,
            2,
            [
                [0, 0, 0, 0],
                [200, 0, 0, 255],
                [0, 0, 0, 0],
                [200, 0, 0, 255],
            ]
            .concat()
            .into_boxed_slice(),
        );
        let scaled = resample(&quad, 1);
        assert_eq!(scaled.pixels(), [100, 0, 0, 128]);
    }

    #[test]
    fn a_corner_glyph_stays_in_its_corner_when_downscaled() {
        let mut pixels = vec![0u8; 8 * 8 * 4];
        for y in 4..8 {
            for x in 0..4 {
                pixels[(y * 8 + x) * 4 + 3] = 255;
            }
        }
        let scaled = resample(&Icon::new(8, 8, pixels.into_boxed_slice()), 4);
        let alpha = |x: usize, y: usize| scaled.pixels()[(y * 4 + x) * 4 + 3];
        assert_eq!((alpha(0, 3), alpha(1, 2)), (255, 255));
        assert_eq!((alpha(2, 2), alpha(1, 1), alpha(3, 0)), (0, 0, 0));
    }

    #[test]
    fn the_overlay_is_scaled_into_the_bottom_left_corner() {
        let mut pixels = vec![0u8; 8 * 8 * 4];
        for y in 4..8 {
            for x in 0..4 {
                pixels[(y * 8 + x) * 4 + 3] = 255;
            }
        }
        let overlay = Icon::new(8, 8, pixels.into_boxed_slice());
        let placed = scale_overlay_to_corner(&overlay, 8, 50);
        assert_eq!((placed.width(), placed.height()), (8, 8));
        let alpha = |x: usize, y: usize| placed.pixels()[(y * 8 + x) * 4 + 3];
        // The 4x4 glyph halves to 2x2, still flush to the bottom-left.
        let solid = (0..8)
            .flat_map(|y| (0..8).map(move |x| (x, y)))
            .filter(|&(x, y)| alpha(x, y) > 0)
            .count();
        assert_eq!(solid, 4);
        assert!(alpha(0, 7) > 0 && alpha(1, 6) > 0);
        assert_eq!((alpha(0, 0), alpha(7, 0), alpha(7, 7)), (0, 0, 0));
    }

    #[test]
    fn the_badge_is_scaled_into_the_bottom_right_corner() {
        let mut pixels = vec![0u8; 8 * 8 * 4];
        for y in 0..8 {
            for x in 0..8 {
                pixels[(y * 8 + x) * 4 + 3] = 255;
            }
        }
        let badge = Icon::new(8, 8, pixels.into_boxed_slice());
        let placed = scale_badge_to_bottom_right(&badge, 8, 50);
        assert_eq!((placed.width(), placed.height()), (8, 8));
        let alpha = |x: usize, y: usize| placed.pixels()[(y * 8 + x) * 4 + 3];
        let solid = (0..8)
            .flat_map(|y| (0..8).map(move |x| (x, y)))
            .filter(|&(x, y)| alpha(x, y) > 0)
            .count();
        assert_eq!(solid, 16);
        assert!(alpha(4, 4) > 0 && alpha(7, 7) > 0);
        assert_eq!((alpha(0, 0), alpha(3, 7), alpha(7, 3)), (0, 0, 0));
    }

    #[test]
    fn stock_unavailable_folder_icons_load_at_requested_size() {
        // SAFETY: WIC decoding used by `decode_icon` requires COM on this thread.
        let _ = unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            )
        };
        let missing = load_missing_folder_icon(32).expect("missing-folder stock icon");
        let network = load_network_folder_icon(32).expect("network-disabled stock icon");
        assert_eq!((missing.width(), missing.height()), (32, 32));
        assert_eq!((network.width(), network.height()), (32, 32));
        assert!(
            missing
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[3] > 0)
        );
        assert!(
            network
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[3] > 0)
        );
        assert_ne!(missing.pixels(), network.pixels());
    }

    #[test]
    fn resample_fit_preserves_aspect_ratio_and_thumbnail_flag() {
        let thumb = |w: u32, h: u32| {
            Icon::new_thumbnail(w, h, vec![255u8; (w * h * 4) as usize].into_boxed_slice())
        };
        let landscape = resample_fit(&thumb(200, 100), 100);
        assert_eq!((landscape.width(), landscape.height()), (100, 50));
        assert!(landscape.is_thumbnail());

        let portrait = resample_fit(&thumb(100, 200), 100);
        assert_eq!((portrait.width(), portrait.height()), (50, 100));
        assert!(portrait.is_thumbnail());

        let square = resample_fit(&thumb(200, 200), 100);
        assert_eq!((square.width(), square.height()), (100, 100));

        let small = resample_fit(&thumb(32, 24), 100);
        assert_eq!((small.width(), small.height()), (32, 24));
    }

    #[test]
    fn composite_overlay_bottom_left_clamps_to_thumbnail_bounds() {
        let base = Icon::new_thumbnail(12, 6, [10, 20, 30, 255].repeat(12 * 6).into());
        let overlay = Icon::new(8, 8, [0, 0, 200, 255].repeat(8 * 8).into());
        let combined = composite_overlay_bottom_left(&base, &overlay, 10);
        assert_eq!((combined.width(), combined.height()), (12, 6));
        assert!(combined.is_thumbnail());
        let px = |x: u32, y: u32| {
            let i = ((y * 12 + x) * 4) as usize;
            &combined.pixels()[i..i + 4]
        };
        assert_eq!(
            px(0, 5),
            [0, 0, 200, 255],
            "bottom-left covered by 6x6 badge"
        );
        assert_eq!(px(5, 0), [0, 0, 200, 255]);
        assert_eq!(
            px(6, 0),
            [10, 20, 30, 255],
            "right of clamped badge stays base"
        );
        assert_eq!(px(11, 5), [10, 20, 30, 255]);
    }

    #[test]
    fn load_thumbnail_returns_none_for_missing_file() {
        // SAFETY: `SHCreateItemFromParsingName` uses COM on this thread.
        let _ = unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            )
        };
        assert!(
            load_thumbnail(
                Path::new(r"C:\nowhere\deskspace_missing_thumb.png"),
                96,
                80,
                false
            )
            .is_none()
        );
    }
}
