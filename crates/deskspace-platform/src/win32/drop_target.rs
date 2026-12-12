//! OLE drop target for space windows, the desktop layer's included: the app
//! opens a new space for a drop on the layer (ROADMAP D7).
//!
//! Registering an `IDropTarget` makes a space accept file drags directly and,
//! unlike the legacy `WM_DROPFILES` path, lets it choose the drop effect. That
//! choice is what drives the move/copy cursor and tells the drag source whether
//! to keep its original, so it replaces `WS_EX_ACCEPTFILES` entirely.
//!
//! Modifier meaning matches the rest of DeskSpace (see `docs/CONTEXT.md`). A
//! normal space holds shortcuts (ROADMAP D3): a plain drop moves a shortcut
//! file into it and makes a shortcut to anything else, and Shift keeps every
//! original where it is and makes a shortcut to it. A lens's folder takes the
//! files themselves: a drop moves them, and Shift is refused. Shift is
//! intentionally the opposite of Explorer's Shift=move, but it matches the
//! app's "Shift preserves the original" convention and the drag-out behavior.

use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use deskspace_core::geometry::Point;

use windows::Win32::Foundation::{HWND, POINT, POINTL};
use windows::Win32::Graphics::Gdi::MapWindowPoints;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, DATADIR_GET, DVASPECT_CONTENT, FORMATETC, IDataObject,
    TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::GetClipboardFormatNameW;
use windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_MOVE, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl,
    RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::{MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{
    CLSID_DragDropHelper, DROPIMAGE_INVALID, DROPIMAGE_NOIMAGE, DROPIMAGETYPE, DragQueryFileW,
    HDROP, IDropTargetHelper, IShellItemArray, SHCreateShellItemArrayFromDataObject,
};
use windows::Win32::UI::WindowsAndMessaging::GetParent;
use windows::core::{Ref, Result as WinResult};

use super::drop_plan::{
    DragKind, DropPlan, drag_effect, drop_description_image, drop_plan, file_list_kind,
    plan_effect, right_drop_choice, right_drop_entries,
};
use crate::error::PlatformError;
use crate::input::{DropAction, Event, ShellItem, SpaceEvent};
use crate::render::DropInto;
use crate::win32::menu;
use crate::win32::runtime;
use crate::win32::shortcuts::shell_item;
use crate::win32::space_animation;
use crate::win32::space_window;

/// Clipboard format naming the effect a drag source would like the target to
/// use. Setting it to `DROPEFFECT_MOVE` makes dragging an item out of a space
/// move the file (for example onto the desktop) instead of leaving a copy.
/// https://learn.microsoft.com/en-us/windows/win32/shell/clipboard#cfstr_preferreddropeffect
pub(crate) const PREFERRED_DROP_EFFECT: &str = "Preferred DropEffect";

/// Clipboard format a target sets on the source's data object after it moved
/// the files itself, so the source does not move them again (optimized move).
/// https://learn.microsoft.com/en-us/windows/win32/shell/clipboard#cfstr_performeddropeffect
const PERFORMED_DROP_EFFECT: &str = "Performed DropEffect";

#[windows_core::implement(IDropTarget)]
struct SpaceDropTarget {
    id: u64,
    window: HWND,
    hosted: bool,
    /// The kind of the current drag, remembered from `DragEnter`.
    accepts: Cell<DragKind>,
    /// Whether the current drag started with the right button down, remembered
    /// from `DragEnter`. A right drop shows a menu instead of using the
    /// modifiers, as Explorer does.
    right_drag: Cell<bool>,
    /// Data object from `DragEnter` for `DropDescription` updates in `DragOver`.
    data: RefCell<Option<IDataObject>>,
    /// Last `DropDescription` image written during the current drag.
    description: Cell<Option<DROPIMAGETYPE>>,
    /// Whether an accepted drag is currently over this non-hosted window.
    entered: Cell<bool>,
}

impl SpaceDropTarget {
    /// What a drag carries, or nothing while the space is on its way out
    /// (hiding, or deleted and fading), which takes no drops (ROADMAP D12).
    fn kind_of(&self, data: Option<&IDataObject>) -> DragKind {
        if space_animation::is_leaving(self.window) {
            return DragKind::None;
        }
        drag_kind(data)
    }
}

impl IDropTarget_Impl for SpaceDropTarget_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> WinResult<()> {
        // SAFETY: OLE passes a valid, writable effect; the data object, if any,
        // is borrowed only for the duration of the call.
        let allowed = unsafe { *effect };
        let kind = self.kind_of(data.as_ref());
        let right = keys.contains(MK_RBUTTON);
        self.right_drag.set(right);
        let into = space_window::drop_into(self.window);
        let chosen = drag_effect(kind, right, keys, allowed, into);
        tracing::debug!(
            space = self.id,
            keys = keys.0,
            ?kind,
            ?into,
            chosen = chosen.0,
            "enter"
        );
        if let Some(data) = data.as_ref() {
            log_formats(data);
        }
        self.accepts.set(kind);
        *self.data.borrow_mut() = data.as_ref().cloned();
        self.description.set(None);
        // SAFETY: as above.
        unsafe { *effect = chosen };
        // Clear the shell's action label when accepted, or show `INVALID` ("no") when refused.
        self.sync_description(chosen);
        let accepted = chosen != DROPEFFECT_NONE && !self.hosted;
        self.entered.set(accepted);
        if accepted {
            runtime::dispatch(Event::Space {
                id: self.id,
                event: SpaceEvent::DragEntered,
            });
        }
        with_image_helper(|helper| {
            // SAFETY: forwarding this call's own arguments.
            unsafe { helper.DragEnter(self.window, data.as_ref(), &screen(point), chosen) }
        });
        Ok(())
    }

    fn DragOver(
        &self,
        keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> WinResult<()> {
        // SAFETY: OLE passes a valid, writable effect.
        let allowed = unsafe { *effect };
        // A space that starts to hide under a drag stops taking it.
        let kind = if space_animation::is_leaving(self.window) {
            DragKind::None
        } else {
            self.accepts.get()
        };
        let chosen = drag_effect(
            kind,
            self.right_drag.get(),
            keys,
            allowed,
            space_window::drop_into(self.window),
        );
        // SAFETY: as above.
        unsafe { *effect = chosen };
        self.sync_description(chosen);
        // SAFETY: forwarding this call's own arguments.
        with_image_helper(|helper| unsafe { helper.DragOver(&screen(point), chosen) });
        Ok(())
    }

    fn DragLeave(&self) -> WinResult<()> {
        self.accepts.set(DragKind::None);
        self.right_drag.set(false);
        if self.entered.replace(false) {
            runtime::dispatch(Event::Space {
                id: self.id,
                event: SpaceEvent::DragLeft,
            });
        }
        let data = self.data.borrow_mut().take();
        if self.description.replace(None) == Some(DROPIMAGE_NOIMAGE)
            && let Some(data) = data
        {
            let _ = set_drop_description(&data, DROPIMAGE_INVALID);
        }
        // SAFETY: matches the forwarded DragEnter.
        with_image_helper(|helper| unsafe { helper.DragLeave() });
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> WinResult<()> {
        // SAFETY: OLE passes a valid, writable effect and a live data object.
        let allowed = unsafe { *effect };
        let data = data.as_ref();
        let kind = self.kind_of(data);
        let right = self.right_drag.replace(false);
        self.accepts.set(DragKind::None);
        if self.entered.replace(false) {
            runtime::dispatch(Event::Space {
                id: self.id,
                event: SpaceEvent::DragLeft,
            });
        }
        self.data.borrow_mut().take();
        self.description.set(None);
        let into = space_window::drop_into(self.window);
        // The image is removed before the app runs: handling the drop can take
        // a moment (file moves) and must not leave the image frozen on screen.
        let (plan, chosen) = if right && kind.carries_files() {
            // A right drag carrying files shows a menu, and the chosen entry
            // decides the plan and the effect. The menu returns before this
            // does, so the effect is known to the source when the drag
            // resumes. The menu can be open a while, so the image goes first.
            // SAFETY: forwarding this call's own arguments.
            with_image_helper(|helper| unsafe {
                helper.Drop(data, &screen(point), DROPEFFECT_NONE)
            });
            let plan = ask_right_drop(self.window, point, kind, allowed, into);
            (plan, plan_effect(plan, kind, into, allowed))
        } else {
            let (plan, chosen) = drop_plan(kind, keys, allowed, into);
            // SAFETY: forwarding this call's own arguments.
            with_image_helper(|helper| unsafe { helper.Drop(data, &screen(point), chosen) });
            (plan, chosen)
        };
        // SAFETY: as above.
        unsafe { *effect = chosen };
        let Some(data) = data else {
            return Ok(());
        };
        let (x, y) = desktop_point(self.window, self.hosted, point);
        match plan {
            DropPlan::None => {}
            DropPlan::Files(action) => self.drop_files(data, x, y, action, chosen),
            DropPlan::Shortcuts => self.drop_shortcuts(data, x, y),
        }
        Ok(())
    }
}

impl SpaceDropTarget {
    /// Keeps `DropDescription` in sync with `chosen`.
    fn sync_description(&self, chosen: DROPEFFECT) {
        if let Some(image) =
            drop_description_image(self.accepts.get(), chosen, self.description.get())
            && let Some(data) = self.data.borrow().clone()
        {
            let _ = set_drop_description(&data, image);
            self.description.set(Some(image));
        }
    }

    /// Raises `FilesDropped` for the drag's file list, telling the app which
    /// `action` the user chose (a modifier on a left drop, the menu on a right
    /// one). `effect` is what the drop reported to the source.
    fn drop_files(
        &self,
        data: &IDataObject,
        x: i32,
        y: i32,
        action: DropAction,
        effect: DROPEFFECT,
    ) {
        let Some(paths) = file_paths(data).filter(|paths| !paths.is_empty()) else {
            return;
        };
        tracing::debug!(space = self.id, ?action, ?paths, "files dropped on space");
        runtime::dispatch(Event::Space {
            id: self.id,
            event: SpaceEvent::FilesDropped {
                x,
                y,
                paths,
                action,
            },
        });
        // A move is performed by the app itself (the event above runs before
        // this returns for drags that started in another process). Marking it
        // as already performed stops the source from moving the files a second
        // time; for an in-process (space-to-space) drag it is a no-op, because
        // DeskSpace's own source never deletes on `Move`. A drop reported as a
        // copy or a link leaves the source's original alone, so nothing is
        // marked, even when a normal space moved a shortcut file of it.
        if effect == DROPEFFECT_MOVE {
            let _ = set_drop_effect(data, PERFORMED_DROP_EFFECT, DROPEFFECT_MOVE);
        }
    }

    /// Raises `ShellItemsDropped` for the drag's items, whether the source
    /// expressed them as a file list or a Shell ID List. Nothing is moved, so
    /// "Performed DropEffect" is left unset.
    fn drop_shortcuts(&self, data: &IDataObject, x: i32, y: i32) {
        let Some(items) = shell_items(data) else {
            return;
        };
        tracing::debug!(
            space = self.id,
            names = ?items.iter().map(|item| &item.name).collect::<Vec<_>>(),
            "shell items dropped on space"
        );
        runtime::dispatch(Event::Space {
            id: self.id,
            event: SpaceEvent::ShellItemsDropped { x, y, items },
        });
    }
}

thread_local! {
    // Process state: the shell's drag-image manager, shared by every space. A
    // drop target must forward its calls, or the source's image is not drawn.
    // Created on first use; `release_image_helper` drops it before OLE.
    // https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-idroptargethelper
    static IMAGE_HELPER: RefCell<Option<IDropTargetHelper>> = const { RefCell::new(None) };
}

/// Runs `f` with the drag-image helper; the helper's failures only affect the
/// image, never the drop, so they are ignored.
fn with_image_helper(f: impl FnOnce(&IDropTargetHelper) -> WinResult<()>) {
    // Cloned out so no borrow is held while the shell runs.
    let helper = IMAGE_HELPER.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            // SAFETY: creating an in-process object on the OLE-initialised UI
            // thread, where drop target calls arrive.
            *slot = unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) }
                .map_err(|error| tracing::debug!(%error, "no drag-image helper"))
                .ok();
        }
        slot.clone()
    });
    if let Some(helper) = helper {
        let _ = f(&helper);
    }
}

/// Releases the shared helper; call before `OleUninitialize`.
pub(crate) fn release_image_helper() {
    IMAGE_HELPER.with(|cell| cell.borrow_mut().take());
}

fn screen(point: &POINTL) -> POINT {
    POINT {
        x: point.x,
        y: point.y,
    }
}

/// Registers `window` as an OLE drop target. The window must already exist and
/// OLE must be initialized on this thread (the runtime does both). A failure is
/// not fatal: the space simply will not accept drops.
pub(crate) fn register(window: HWND, id: u64, hosted: bool) -> Result<(), PlatformError> {
    let target: IDropTarget = SpaceDropTarget {
        id,
        window,
        hosted,
        accepts: Cell::new(DragKind::None),
        right_drag: Cell::new(false),
        data: RefCell::new(None),
        description: Cell::new(None),
        entered: Cell::new(false),
    }
    .into();
    // SAFETY: `window` was created by this runtime and OLE is initialized on
    // this thread. RegisterDragDrop takes its own reference, so `target` may be
    // dropped when this returns.
    unsafe { RegisterDragDrop(window, &target)? };
    Ok(())
}

/// Removes the drop target registered by `register`. Must be called before the
/// window is destroyed.
pub(crate) fn revoke(window: HWND) {
    // SAFETY: matching the RegisterDragDrop for this window.
    unsafe {
        let _ = RevokeDragDrop(window);
    }
}

pub(crate) use super::drop_formats::{set_drop_description, set_drop_effect, write_format};

/// Shows the right-drag menu at the (screen) drop `point` and returns the
/// chosen plan, `DropPlan::None` when the user cancelled or dismissed it. The
/// menu is owned by the space window; no runtime state is read across the
/// call.
fn ask_right_drop(
    window: HWND,
    point: &POINTL,
    kind: DragKind,
    allowed: DROPEFFECT,
    into: DropInto,
) -> DropPlan {
    let entries = right_drop_entries(kind, allowed, into);
    menu::track(window, &entries, Point::new(point.x, point.y))
        .map_or(DropPlan::None, |id| right_drop_choice(id, into))
}

fn drop_files_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

/// What `data` offers a space. A list of real files wins over shell items: a
/// drag can carry both, and a lens's folder should receive the real file, not
/// a shortcut. The Start menu also puts a `CF_HDROP` on its drags, but it
/// names apps by their AppUserModelID (for example
/// `com.squirrel.element-desktop.Element`), not by path, so such a list counts
/// as shell items.
fn drag_kind(data: Option<&IDataObject>) -> DragKind {
    let Some(data) = data else {
        return DragKind::None;
    };
    if let Some(kind) = file_paths(data).and_then(|paths| file_list_kind(&paths)) {
        kind
    } else if has_shell_items(data) {
        DragKind::ShellItems
    } else {
        DragKind::None
    }
}

/// Whether `data` describes shell items (a Start-menu tile, a taskbar app,
/// including a packaged app with no file). The shell builds an item array from
/// whatever form the source used (`CFSTR_SHELLIDLIST`, a file descriptor
/// array, ...), which covers virtual drags that carry no `CF_HDROP`; a drag
/// the shell cannot name yields nothing.
fn has_shell_items(data: &IDataObject) -> bool {
    shell_item_array(data).is_some_and(|array| {
        // SAFETY: the array is live.
        unsafe { array.GetCount() }.is_ok_and(|count| count > 0)
    })
}

/// The shell's view of a drag's items, however the source expressed them, or
/// `None` when the object carries no shell items (for example plain text).
/// https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shcreateshellitemarrayfromdataobject
fn shell_item_array(data: &IDataObject) -> Option<IShellItemArray> {
    // SAFETY: `data` is a live data object; the helper builds a fresh array.
    unsafe { SHCreateShellItemArrayFromDataObject(data).ok() }
}

/// The shell items a data object carries (a drag or the clipboard), each with
/// Explorer's display name and an absolute ID list that `create_shortcut` can
/// rebuild.
pub(crate) fn shell_items(data: &IDataObject) -> Option<Vec<ShellItem>> {
    let array = shell_item_array(data)?;
    // SAFETY: the array is live.
    let count = unsafe { array.GetCount() }.ok()?;
    let mut items = Vec::with_capacity(count as usize);
    for index in 0..count {
        // SAFETY: `index` is below the array's count.
        let Ok(item) = (unsafe { array.GetItemAt(index) }) else {
            continue;
        };
        if let Some(item) = shell_item(&item) {
            items.push(item);
        }
    }
    (!items.is_empty()).then_some(items)
}

/// Logs the formats a data object offers, so a drag source's behavior can be
/// diagnosed (the Start menu and the taskbar are undocumented). Called once
/// per `DragEnter`, so it is never on a hot path.
fn log_formats(data: &IDataObject) {
    // SAFETY: `data` is a live data object; the enumerator is released on drop.
    let Ok(enumerator) = (unsafe { data.EnumFormatEtc(DATADIR_GET.0 as u32) }) else {
        return;
    };
    let mut format = [FORMATETC::default(); 1];
    loop {
        let mut fetched = 0u32;
        // SAFETY: a one-element buffer and a valid count out-pointer.
        let status = unsafe { enumerator.Next(&mut format, Some(&mut fetched)) };
        if status.is_err() || fetched == 0 {
            break;
        }
        tracing::debug!(
            cf = format[0].cfFormat,
            name = %clipboard_format_name(format[0].cfFormat),
            tymed = format[0].tymed,
            aspect = format[0].dwAspect,
            "drag offered a format"
        );
    }
}

/// A clipboard format's registered name, or its number for the standard
/// formats (for example `CF_HDROP` is 15).
fn clipboard_format_name(format: u16) -> String {
    if format as u32 >= 0xC000 {
        let mut buffer = [0u16; 256];
        // SAFETY: `buffer` is writable and its length is passed.
        let length = unsafe { GetClipboardFormatNameW(format as u32, &mut buffer) };
        if length > 0 {
            return String::from_utf16_lossy(&buffer[..length as usize]);
        }
    }
    format.to_string()
}

/// Reads the `CF_HDROP` file list out of `data`, releasing the medium. Returns
/// `None` when the data object has no usable global file list.
fn file_paths(data: &IDataObject) -> Option<Vec<PathBuf>> {
    // SAFETY: `GetData` returns a medium owned by us; it is released exactly
    // once at the end.
    let mut medium = unsafe { data.GetData(&drop_files_format()).ok()? };
    // SAFETY: the tymed and handle are checked before the list is read.
    let paths = unsafe {
        if medium.tymed != TYMED_HGLOBAL.0 as u32 || medium.u.hGlobal.0.is_null() {
            None
        } else {
            Some(read_drop(HDROP(medium.u.hGlobal.0)))
        }
    };
    // SAFETY: releasing the medium returned by GetData.
    unsafe { ReleaseStgMedium(&mut medium) };
    paths
}

/// # Safety
/// `drop` must be a live `HDROP`.
unsafe fn read_drop(drop: HDROP) -> Vec<PathBuf> {
    // SAFETY: buffers are sized from DragQueryFileW's reported length plus NUL.
    unsafe {
        let count = DragQueryFileW(drop, u32::MAX, None);
        let mut paths = Vec::with_capacity(count as usize);
        for index in 0..count {
            let length = DragQueryFileW(drop, index, None) as usize;
            let mut buffer = vec![0u16; length + 1];
            let copied = DragQueryFileW(drop, index, Some(&mut buffer)) as usize;
            paths.push(PathBuf::from(OsString::from_wide(&buffer[..copied])));
        }
        paths
    }
}

/// The drop point in `Space::rect` coordinates. OLE reports screen pixels;
/// hosted spaces live in the desktop host's coordinate space.
fn desktop_point(window: HWND, hosted: bool, point: &POINTL) -> (i32, i32) {
    let mut point = [POINT {
        x: point.x,
        y: point.y,
    }];
    if hosted {
        // SAFETY: plain coordinate mapping between this window and its parent.
        unsafe { MapWindowPoints(None, GetParent(window).ok(), &mut point) };
    }
    (point[0].x, point[0].y)
}
