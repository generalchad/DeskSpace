//! Helpers for writing OLE clipboard formats (`Preferred DropEffect`,
//! `DropDescription`, `Shell Object Offsets`) into an `IDataObject`.

use std::mem::{ManuallyDrop, size_of};

use windows::Win32::Foundation::GlobalFree;
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{DROPEFFECT, ReleaseStgMedium};
use windows::Win32::UI::Shell::{DROPDESCRIPTION, DROPIMAGETYPE};
use windows::core::PCWSTR;

use crate::win32::system::wide;

/// Writes `effect` under the named drop-effect clipboard format into `data`,
/// transferring a 4-byte `DROPEFFECT` to the object. Returns whether the object
/// accepted it.
pub(crate) fn set_drop_effect(data: &IDataObject, name: &str, effect: DROPEFFECT) -> bool {
    write_format(data, name, &effect.0.to_le_bytes())
}

/// Clears the drag's action hint by storing an empty drop description with the
/// given stock image. A shell source (Explorer, the desktop) sets a default
/// "Move"/"Copy" label on the data object; overriding it here leaves only the
/// item image, as DeskSpace's own drags show.
/// https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/ns-shlobj_core-dropdescription
pub(crate) fn set_drop_description(data: &IDataObject, image: DROPIMAGETYPE) -> bool {
    let description = DROPDESCRIPTION {
        r#type: image,
        ..Default::default()
    };
    // SAFETY: reading the plain-old-data struct's bytes for the copy below.
    let bytes = unsafe {
        std::slice::from_raw_parts(
            (&description as *const DROPDESCRIPTION).cast::<u8>(),
            size_of::<DROPDESCRIPTION>(),
        )
    };
    write_format(data, "DropDescription", bytes)
}

/// Copies `bytes` into a movable global block and hands it to `data` under the
/// registered clipboard format `name`. Returns whether the object accepted it.
pub(crate) fn write_format(data: &IDataObject, name: &str, bytes: &[u8]) -> bool {
    let name = wide(name);
    // SAFETY: the name is NUL-terminated and outlives the call.
    let format = unsafe { RegisterClipboardFormatW(PCWSTR(name.as_ptr())) };
    if format == 0 {
        return false;
    }
    // SAFETY: allocating a movable block, copying the bytes in, then handing
    // ownership to the data object (or freeing it on failure).
    let Ok(block) = (unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) }) else {
        return false;
    };
    // SAFETY: `block` is a live movable block allocated just above.
    let pointer = unsafe { GlobalLock(block) };
    if pointer.is_null() {
        // SAFETY: the data object never received `block`; it is ours to free.
        let _ = unsafe { GlobalFree(Some(block)) };
        return false;
    }
    // SAFETY: `block` holds at least `bytes.len()` bytes.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), pointer.cast::<u8>(), bytes.len()) };
    // SAFETY: `block` is locked and was fully written above.
    let _ = unsafe { GlobalUnlock(block) };

    let format_etc = FORMATETC {
        cfFormat: format as u16,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let medium = STGMEDIUM {
        tymed: TYMED_HGLOBAL.0 as u32,
        u: STGMEDIUM_0 { hGlobal: block },
        pUnkForRelease: ManuallyDrop::new(None),
    };
    // SAFETY: `fRelease: true` transfers the block to `data` on success; on
    // failure the block is still ours and is released below.
    if unsafe { data.SetData(&format_etc, &medium, true) }.is_ok() {
        return true;
    }
    let mut medium = medium;
    // SAFETY: the medium was not taken by the failed SetData.
    unsafe { ReleaseStgMedium(&mut medium) };
    false
}
