//! Turns `MenuEntry` lists into `TrackPopupMenuEx` popup menus; `Ui::popup_menu`
//! returns the chosen id.

use plinth_core::geometry::Point;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HBITMAP, ReleaseDC,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetMenuItemCount, GetMenuItemInfoW, HMENU,
    MENU_ITEM_FLAGS, MENUITEMINFOW, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    MIIM_BITMAP, PostMessageW, SetForegroundWindow, SetMenuItemInfoW, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenuEx, WM_NULL,
};
use windows::core::PCWSTR;

use crate::render::Icon;
use crate::ui::MenuEntry;
use crate::win32::drag_image;
use crate::win32::system::wide;

/// Owned copies only. Shell bitmaps belong to the context menu handler.
pub(super) struct MenuBitmap(HBITMAP);

impl Drop for MenuBitmap {
    fn drop(&mut self) {
        // SAFETY: each copy comes from dib and is released exactly once.
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}

/// Explorer's out-of-process desktop view can flatten an entire icon onto
/// opaque black. Restore its outside mask on copies local to this popup.
///
/// # Safety
/// The popup must be live and the returned copies must outlive it.
pub(super) unsafe fn desktop_icons(menu: HMENU, first: u32) -> Vec<MenuBitmap> {
    let mut copies = Vec::new();
    // SAFETY: these are top-level positions in a live, untracked popup.
    unsafe {
        for pos in first as i32..GetMenuItemCount(Some(menu)) {
            let mut item = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_BITMAP,
                ..Default::default()
            };
            if GetMenuItemInfoW(menu, pos as u32, true, &mut item).is_err()
                || item.hbmpItem.is_invalid()
            {
                continue;
            }
            let Some(copy) = masked_icon(item.hbmpItem) else {
                continue;
            };
            item.hbmpItem = copy.0;
            if SetMenuItemInfoW(menu, pos as u32, true, &item).is_ok() {
                copies.push(copy);
            }
        }
    }
    copies
}

fn masked_icon(source: HBITMAP) -> Option<MenuBitmap> {
    let mut bmp = BITMAP::default();
    // SAFETY: query the bitmap into a sized BITMAP before allocating the
    // exact number of top-down BGRA pixels requested from GetDIBits.
    unsafe {
        if GetObjectW(
            source.into(),
            size_of::<BITMAP>() as i32,
            Some(std::ptr::from_mut(&mut bmp).cast()),
        ) == 0
            || bmp.bmBitsPixel != 32
            || !(1..=256).contains(&bmp.bmWidth)
            || !(1..=256).contains(&bmp.bmHeight)
        {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: bmp.bmWidth,
                biHeight: -bmp.bmHeight,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (bmp.bmWidth * bmp.bmHeight * 4) as usize];
        let dc = GetDC(None);
        if dc.is_invalid() {
            return None;
        }
        let rows = GetDIBits(
            dc,
            source,
            0,
            bmp.bmHeight as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        if rows != bmp.bmHeight || !clear_matte(pixels.as_chunks_mut::<4>().0, bmp.bmWidth as usize)
        {
            return None;
        }
        let icon = Icon::new(
            bmp.bmWidth as u32,
            bmp.bmHeight as u32,
            pixels.into_boxed_slice(),
        );
        drag_image::dib(&icon, true).map(MenuBitmap)
    }
}

/// Only clear black connected to the outer edge. Preserve enclosed black
/// details, solid black artwork and icons with an existing alpha channel.
fn clear_matte(pixels: &mut [[u8; 4]], width: usize) -> bool {
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    if pixels.iter().any(|p| p[3] != 255) || pixels.iter().all(|p| *p == BLACK) {
        return false;
    }
    let n = pixels.len();
    let corners = [0, width - 1, n - width, n - 1];
    if corners.iter().filter(|&&i| pixels[i] == BLACK).count() < 2 {
        return false;
    }
    let mut pending: Vec<_> = (0..n)
        .filter(|i| *i < width || *i >= n - width || i % width == 0 || i % width == width - 1)
        .collect();
    while let Some(i) = pending.pop() {
        if pixels[i] != BLACK {
            continue;
        }
        pixels[i] = [0; 4];
        if i >= width {
            pending.push(i - width);
        }
        if i + width < n {
            pending.push(i + width);
        }
        if !i.is_multiple_of(width) {
            pending.push(i - 1);
        }
        if i % width != width - 1 {
            pending.push(i + 1);
        }
    }
    true
}

/// Shows `entries` as a popup menu and returns the chosen id. Ids must be
/// non-zero: TrackPopupMenuEx returns 0 for "dismissed".
pub(crate) fn track(owner: HWND, entries: &[MenuEntry], at: Point) -> Option<u32> {
    // SAFETY: the menu is created, used, and destroyed within this call;
    // labels outlive the AppendMenuW calls that copy them.
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        append_entries(menu, entries);

        // A popup owned by a background window does not close when the user
        // clicks elsewhere unless the owner is foreground first, and the
        // trailing WM_NULL makes the next click work.
        // https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-trackpopupmenu#remarks
        let _ = SetForegroundWindow(owner);
        // The menu owns every key while it is open (Esc closes it, arrows move,
        // Enter activates); the keyboard hook passes keys through meanwhile.
        crate::win32::keyboard::set_menu_open(true);
        let chosen = TrackPopupMenuEx(
            menu,
            (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY).0,
            at.x,
            at.y,
            owner,
            None,
        );
        crate::win32::keyboard::set_menu_open(false);
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        // Destroying the parent also destroys its submenus.
        let _ = DestroyMenu(menu);
        (chosen.0 != 0).then_some(chosen.0 as u32)
    }
}

/// Appends each entry to `menu`, building submenus recursively. Shared with
/// the item menu in `shell_items`.
pub(crate) unsafe fn append_entries(menu: HMENU, entries: &[MenuEntry]) {
    for entry in entries {
        match entry {
            MenuEntry::Separator => {
                // SAFETY: `menu` is a live menu.
                unsafe {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
            }
            MenuEntry::Item {
                id,
                label,
                checked,
                enabled,
            } => {
                let mut flags: MENU_ITEM_FLAGS = MF_STRING;
                if *checked {
                    flags |= MF_CHECKED;
                }
                if !*enabled {
                    flags |= MF_GRAYED;
                }
                let text = wide(label);
                // SAFETY: `menu` is live and `text` outlives the call.
                unsafe {
                    let _ = AppendMenuW(menu, flags, *id as usize, PCWSTR(text.as_ptr()));
                }
            }
            MenuEntry::Submenu {
                label,
                entries,
                enabled,
            } => {
                // SAFETY: creating and filling a popup menu; if creation
                // fails the entry is skipped.
                unsafe {
                    let Ok(submenu) = CreatePopupMenu() else {
                        continue;
                    };
                    append_entries(submenu, entries);
                    let mut flags = MF_POPUP | MF_STRING;
                    if !*enabled {
                        flags |= MF_GRAYED;
                    }
                    let text = wide(label);
                    let _ = AppendMenuW(menu, flags, submenu.0 as usize, PCWSTR(text.as_ptr()));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_icons_keep_existing_alpha_and_enclosed_black() {
        let black = [0, 0, 0, 255];
        let mut pixels = [black; 25];
        for i in [7, 11, 13, 17] {
            pixels[i] = [40, 90, 200, 255];
        }
        assert!(clear_matte(&mut pixels, 5));
        assert_eq!(pixels[0], [0; 4]);
        assert_eq!(pixels[12], black);
        assert_eq!(pixels[13], [40, 90, 200, 255]);
        assert!(!clear_matte(&mut pixels, 5));
        assert!(!clear_matte(&mut [black; 9], 3));
    }
}
