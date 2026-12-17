//! Reading the desktop's items and their positions through the shell,
//! with a folder-walk fallback.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use plinth_core::geometry::Point;
use plinth_core::grouping::LocalDay;
use plinth_core::item::{ItemFacts, ItemKind};
use plinth_core::source::FolderEntry;
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, FILETIME, SYSTEMTIME,
};
use windows::Win32::Globalization::{
    DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_FORMAT_FLAGS,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_COMPRESSED, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_ENCRYPTED,
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_SYSTEM, FileTimeToLocalFileTime,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::FileTimeToSystemTime;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_Profile, IFolderView, IShellFolder, IShellItem,
    KF_FLAG_DEFAULT, SFBS_FLAGS_ROUND_TO_NEAREST_DISPLAYED_DIGIT, SHCNE_CREATE, SHCNE_DELETE,
    SHCNF_FLUSHNOWAIT, SHCNF_PATHW, SHChangeNotify, SHCreateItemFromParsingName,
    SHCreateItemWithParent, SHFILEINFOW, SHGFI_TYPENAME, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW,
    SHGetKnownFolderPath, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY, SVGIO_ALLVIEW,
    StrFormatByteSizeEx, StrFormatKBSizeW,
};
use windows::core::{GUID, Interface, PCWSTR};

use crate::error::PlatformError;
use crate::fact_jobs::FileState;
use crate::win32::display_settings::{ShellDisplay, desktop_display};
use crate::win32::system::wide;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    pub path: PathBuf,
    pub label: String,
    /// What the file system said about `path` when it was listed.
    pub facts: ItemFacts,
    /// The item's top-left in the desktop view's coordinates, when the shell
    /// view supplied it. The folder-walk fallback has no positions, so it is
    /// `None` there and the caller decides where to place the item.
    pub position: Option<Point>,
}

/// The desktop's items. Prefers Explorer's own view, which reflects exactly
/// what the desktop shows (including the public desktop and the hidden-file
/// setting) and carries each item's position. Falls back to walking the user's
/// Desktop folder, without positions, when the view cannot be reached (for
/// example before OLE is initialized at startup).
pub fn enumerate_desktop_items() -> Result<Vec<DesktopEntry>, PlatformError> {
    if let Some(entries) = enumerate_via_view() {
        return Ok(entries);
    }
    let directory = desktop_directory()?;
    let display = desktop_display();
    enumerate_via_folder(&directory, &display)
}

/// The items Explorer's desktop view is showing, with positions, or `None` when
/// the view is not available.
fn enumerate_via_view() -> Option<Vec<DesktopEntry>> {
    let view = crate::win32::shell_view::desktop_shell_view()?;
    let folder: IFolderView = view.cast().ok()?;
    // SAFETY: `folder` is a live desktop view; the call fills an out-parameter.
    let parent: IShellFolder = unsafe { folder.GetFolder() }.ok()?;
    // SAFETY: as above.
    let count = unsafe { folder.ItemCount(SVGIO_ALLVIEW) }.ok()?;
    let mut entries = Vec::with_capacity(count.max(0) as usize);

    for index in 0..count {
        // SAFETY: `folder` is a live view; each call fills an out-parameter.
        // The child PIDL it returns is freed below with the shell allocator.
        let pidl = match unsafe { folder.Item(index) } {
            Ok(pidl) if !pidl.is_null() => pidl,
            _ => continue,
        };
        // SAFETY: `pidl` is a child PIDL of the view's folder; the call only
        // fills a POINT, in the view's coordinates.
        let position = unsafe { folder.GetItemPosition(pidl) }
            .ok()
            .map(|point| Point::new(point.x, point.y));
        // SAFETY: `parent` is the desktop folder and `pidl` is one of its
        // children; the returned item holds its own reference.
        let item: Result<IShellItem, _> = unsafe { SHCreateItemWithParent(None, &parent, pidl) };
        // SAFETY: `pidl` came from `folder.Item`; free it with the allocator the
        // shell documents for it.
        unsafe { CoTaskMemFree(Some(pidl as *const core::ffi::c_void)) };

        let Ok(item) = item else {
            continue;
        };
        // A virtual desktop item (This PC, Recycle Bin) has no file behind it;
        // D1 takeover covers real filesystem entries only.
        let Some(path) = filesystem_path(&item) else {
            continue;
        };
        entries.push(DesktopEntry {
            label: display_name(&path).unwrap_or_else(|| fallback_label(&path)),
            facts: item_facts(&path),
            path,
            position,
        });
    }
    Some(entries)
}

/// The user's Desktop folder walked directly, name-sorted, without positions.
fn enumerate_via_folder(
    directory: &Path,
    display: &ShellDisplay,
) -> Result<Vec<DesktopEntry>, PlatformError> {
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if !listed_by_explorer(&path, display) {
            continue;
        }
        entries.push(DesktopEntry {
            label: display_name(&path).unwrap_or_else(|| fallback_label(&path)),
            facts: item_facts(&path),
            path,
            position: None,
        });
    }
    entries.sort_by_key(|entry| entry.label.to_lowercase());
    Ok(entries)
}

/// Reads the file at `path`. The compressed and encrypted attributes drive
/// Explorer's label colors:
/// <https://learn.microsoft.com/windows/win32/fileio/file-attribute-constants>
pub(crate) fn file_state(path: &Path) -> FileState {
    match std::fs::metadata(path) {
        Ok(metadata) => {
            let attributes = metadata.file_attributes();
            FileState::Present(ItemFacts {
                is_folder: metadata.is_dir(),
                size: metadata.is_file().then_some(metadata.len()),
                modified: metadata.modified().ok().and_then(epoch_seconds),
                created: metadata.created().ok().and_then(epoch_seconds),
                compressed: attributes & FILE_ATTRIBUTE_COMPRESSED.0 != 0,
                encrypted: attributes & FILE_ATTRIBUTE_ENCRYPTED.0 != 0,
                cloud_status: crate::win32::onedrive::cloud_status_from_raw_attributes(
                    attributes,
                    metadata.is_dir(),
                ),
            })
        }
        Err(error) => failed_read_state(error.raw_os_error(), || {
            path.ancestors().last().is_some_and(Path::exists)
        }),
    }
}

/// What a failed read says about the file. Only "file not found" and "path
/// not found" can mean it is gone, and an unplugged drive reports the same
/// "path not found" as a deleted folder, so the path's root (its drive or
/// share) is asked too. Every other failure leaves the file's fate unknown,
/// and is answered without a second read, which a dead share would make as
/// slow as the first.
/// <https://learn.microsoft.com/windows/win32/debug/system-error-codes--0-499->
fn failed_read_state(os_error: Option<i32>, root_answers: impl FnOnce() -> bool) -> FileState {
    let not_found = os_error.is_some_and(|code| {
        code as u32 == ERROR_FILE_NOT_FOUND.0 || code as u32 == ERROR_PATH_NOT_FOUND.0
    });
    if not_found && root_answers() {
        FileState::Gone
    } else {
        FileState::Unreachable
    }
}

/// Whether the file at `path` is gone for certain, so an item for it can be
/// dropped. A file on a drive or share that does not answer is not: it is
/// kept until its drive is back.
pub fn file_is_gone(path: &Path) -> bool {
    file_state(path) == FileState::Gone
}

/// What the file system says about `path`, or `None` when it cannot be read.
pub fn read_item_facts(path: &Path) -> Option<ItemFacts> {
    match file_state(path) {
        FileState::Present(facts) => Some(facts),
        FileState::Gone | FileState::Unreachable => None,
    }
}

/// What the file system says about `path`, read when an item is listed.
/// Nothing watches the file afterwards, so the values can go stale until
/// they are read again (`IconCache::read_item_facts`). An unreadable path
/// yields `ItemFacts::default()`.
pub fn item_facts(path: &Path) -> ItemFacts {
    read_item_facts(path).unwrap_or_default()
}

/// `time` in seconds since the Unix epoch, or `None` before it.
fn epoch_seconds(time: std::time::SystemTime) -> Option<u64> {
    time.duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|elapsed| elapsed.as_secs())
}

thread_local! {
    // Process state: `type_name`'s answer per extension on this thread, the
    // fast path for Details rows and grouping. Filled lazily by `type_name`
    // from the shared cache or the shell; never cleared.
    static TYPE_NAMES: RefCell<HashMap<String, Option<String>>> = RefCell::new(HashMap::new());
}

/// Process state: the answers `type_name` has loaded, shared between threads so
/// the watch worker can warm Explorer's type names off the UI thread. Only a
/// real answer is kept: a shell read that failed on the worker must not hide
/// the name from the UI thread for the rest of the session. Never cleared.
static SHARED_TYPE_NAMES: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn shared_type_names() -> &'static Mutex<HashMap<String, String>> {
    SHARED_TYPE_NAMES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn shared_type_name(key: &str) -> Option<String> {
    shared_type_names()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(key)
        .cloned()
}

fn remember_shared_type_name(key: String, name: String) {
    shared_type_names()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key, name);
}

/// Explorer's type name for `path`, for example "Text Document" or
/// "File folder", read from its extension and attributes and never from the
/// disk. Cached by extension on this thread and in the shared cache, so a
/// folder of a thousand `.txt` files asks the shell once.
pub fn type_name(path: &Path, is_folder: bool) -> Option<String> {
    let key = type_name_key(path, is_folder);
    if let Some(cached) = TYPE_NAMES.with(|names| names.borrow().get(&key).cloned()) {
        return cached;
    }
    if let Some(cached) = shared_type_name(&key) {
        TYPE_NAMES.with(|names| names.borrow_mut().insert(key, Some(cached.clone())));
        return Some(cached);
    }
    let name = load_type_name(path, is_folder);
    TYPE_NAMES.with(|names| names.borrow_mut().insert(key.clone(), name.clone()));
    if let Some(name) = &name {
        remember_shared_type_name(key, name.clone());
    }
    name
}

/// Loads Explorer's type name for every distinct extension in `entries`, and
/// for the folder name, once. The watch worker calls this after listing a
/// folder, so grouping by Type on the UI thread reads the shared cache instead
/// of asking the shell for each extension while it walks every item.
pub(crate) fn prewarm_type_names(entries: &[FolderEntry]) {
    let mut seen = HashSet::new();
    for entry in entries {
        let is_folder = entry.kind == ItemKind::Folder;
        if seen.insert(type_name_key(&entry.path, is_folder)) {
            let _ = type_name(&entry.path, is_folder);
        }
    }
}

/// The key `type_name` caches under: the lowercased extension, or a marker for
/// folders, which all share the shell's "File folder".
fn type_name_key(path: &Path, is_folder: bool) -> String {
    if is_folder {
        return "<folder>".to_string();
    }
    path.extension()
        .and_then(OsStr::to_str)
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

fn load_type_name(path: &Path, is_folder: bool) -> Option<String> {
    let wide = wide(&path.to_string_lossy().replace('/', "\\"));
    let attributes = if is_folder {
        FILE_ATTRIBUTE_DIRECTORY
    } else {
        FILE_ATTRIBUTE_NORMAL
    };
    let mut info = SHFILEINFOW::default();
    let flags = SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES;
    // SAFETY: `wide` is NUL-terminated and `info` is a valid out-structure.
    // USEFILEATTRIBUTES makes the call read `attributes` instead of the path.
    // https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shgetfileinfow
    let result = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            attributes,
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            flags,
        )
    };
    if result == 0 {
        return None;
    }
    Some(wide_text(&info.szTypeName)).filter(|name| !name.is_empty())
}

/// `text` up to its first NUL.
fn wide_text(text: &[u16]) -> String {
    let end = text
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

/// Today as the user's clock reads it, for the date groups. It reads the clock
/// and nothing else, so it is cheap enough for a repaint.
pub fn local_today() -> LocalDay {
    // SAFETY: GetLocalTime only fills the structure it returns.
    let now = unsafe { GetLocalTime() };
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let into_day =
        u64::from(now.wHour) * 3600 + u64::from(now.wMinute) * 60 + u64::from(now.wSecond);
    LocalDay {
        year: i32::from(now.wYear),
        month: u32::from(now.wMonth),
        day: u32::from(now.wDay),
        weekday: u32::from(now.wDayOfWeek),
        midnight: unix.saturating_sub(into_day),
    }
}

/// Explorer's Details date and time for `seconds` since the Unix epoch, in the
/// user's short date and time formats.
pub fn format_date(seconds: u64) -> String {
    // 100-nanosecond intervals between 1601-01-01 and 1970-01-01.
    const EPOCH_OFFSET: u64 = 11_644_473_600;
    let filetime = (seconds + EPOCH_OFFSET) * 10_000_000;
    let utc = FILETIME {
        dwLowDateTime: filetime as u32,
        dwHighDateTime: (filetime >> 32) as u32,
    };
    let mut local = FILETIME::default();
    let mut system = SYSTEMTIME::default();
    // SAFETY: both `FILETIME`s and `system` are valid; the calls fill outputs.
    unsafe {
        if FileTimeToLocalFileTime(&utc, &mut local).is_err()
            || FileTimeToSystemTime(&local, &mut system).is_err()
        {
            return String::new();
        }
    }
    // SAFETY: `system` is a live SYSTEMTIME and the calls only fill `buffer`.
    let date = system_text(|buffer| unsafe {
        GetDateFormatEx(
            PCWSTR::null(),
            DATE_SHORTDATE,
            Some(std::ptr::from_ref(&system)),
            PCWSTR::null(),
            Some(buffer),
            PCWSTR::null(),
        )
    });
    // SAFETY: as above, with the user's time format.
    let time = system_text(|buffer| unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            TIME_FORMAT_FLAGS(0),
            Some(std::ptr::from_ref(&system)),
            PCWSTR::null(),
            Some(buffer),
        )
    });
    match (date.is_empty(), time.is_empty()) {
        (false, false) => format!("{date} {time}"),
        (false, true) => date,
        (true, false) => time,
        (true, true) => String::new(),
    }
}

/// Runs a formatting call that writes into a wide buffer and returns the text
/// it wrote, or an empty string.
fn system_text(format: impl FnOnce(&mut [u16]) -> i32) -> String {
    let mut buffer = [0u16; 128];
    let length = format(&mut buffer);
    if length <= 0 {
        return String::new();
    }
    wide_text(&buffer[..(length as usize).min(buffer.len())])
}

/// Explorer's Details size for `bytes`: "1,234 KB", through the shell's own
/// formatter so the units and separators match.
pub fn format_kb(bytes: u64) -> String {
    let mut buffer = [0u16; 32];
    // SAFETY: `buffer` is a valid writable wide buffer; the returned pointer
    // points into it.
    unsafe { StrFormatKBSizeW(bytes.min(i64::MAX as u64) as i64, &mut buffer).to_string() }
        .unwrap_or_default()
}

/// Explorer's status-bar size for `bytes`: "1.20 MB", through the shell's own
/// formatter so the units and decimals match.
pub fn format_bytes(bytes: u64) -> String {
    let mut buffer = [0u16; 32];
    // SAFETY: `buffer` is a valid writable wide buffer.
    unsafe {
        StrFormatByteSizeEx(
            bytes,
            SFBS_FLAGS_ROUND_TO_NEAREST_DISPLAYED_DIGIT,
            &mut buffer,
        )
    }
    .ok()
    .map(|()| wide_text(&buffer))
    .unwrap_or_default()
}

/// Whether Explorer would list this file, given its hidden and protected
/// operating-system file settings.
fn listed_by_explorer(path: &Path, display: &ShellDisplay) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    let name = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
    keep_attributes(name, metadata.file_attributes(), display)
}

/// Whether a name with `attributes` is listed, given Explorer's hidden and
/// protected operating-system file settings. The folder's `desktop.ini` is
/// never shown.
fn keep_attributes(name: &str, attributes: u32, display: &ShellDisplay) -> bool {
    if name.eq_ignore_ascii_case("desktop.ini") {
        return false;
    }
    if attributes & FILE_ATTRIBUTE_HIDDEN.0 != 0 && !display.show_hidden {
        return false;
    }
    if attributes & FILE_ATTRIBUTE_SYSTEM.0 != 0 && !display.show_superhidden {
        return false;
    }
    true
}

/// The filesystem path of a shell item, or `None` for a virtual item with no
/// file behind it. `SIGDN_FILESYSPATH` fails for those.
fn filesystem_path(item: &IShellItem) -> Option<PathBuf> {
    // SAFETY: the returned string is copied before it is freed with the shell
    // allocator the API documents.
    unsafe {
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
        path
    }
}

/// The label Explorer shows for a path, honoring its "hide extensions" setting
/// (and stripping `.lnk`, using friendly folder names, and so on).
fn display_name(path: &Path) -> Option<String> {
    let wide = wide(&path.to_string_lossy().replace('/', "\\"));
    // SAFETY: `wide` is NUL-terminated and outlives the parse; the returned
    // string is copied then freed with the shell's allocator.
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
        let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
        text.filter(|text| !text.is_empty())
    }
}

fn fallback_label(path: &Path) -> String {
    path.file_stem()
        .or_else(|| path.file_name())
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_string()
}

/// The current user's Desktop folder.
pub fn desktop_directory() -> Result<PathBuf, PlatformError> {
    known_folder(&FOLDERID_Desktop, "desktop path")
}

/// The current user's profile folder (`C:\Users\me`).
pub fn profile_directory() -> Result<PathBuf, PlatformError> {
    known_folder(&FOLDERID_Profile, "profile path")
}

/// Uses the shell's current location, including redirected Downloads folders.
pub fn downloads_directory() -> Result<PathBuf, PlatformError> {
    known_folder(&FOLDERID_Downloads, "downloads path")
}

fn known_folder(id: &GUID, name: &'static str) -> Result<PathBuf, PlatformError> {
    // SAFETY: the returned string is copied before it is freed with the
    // allocator the shell documents for it (CoTaskMemFree).
    unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let result = raw.to_string().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0 as *const core::ffi::c_void));
        result.map_err(|_| PlatformError::InvalidFormat(name))
    }
}

/// Tells the shell that Plinth moved a file from `from` to `to`, so open
/// views (above all the desktop) update at once, as they do after
/// Explorer's own moves. Without it the desktop can keep showing an icon for
/// a file already moved into a space; dragging that stale icon then drops a
/// path that no longer exists.
/// https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shchangenotify
pub fn notify_moved(from: &Path, to: &Path) {
    let from = wide(&from.to_string_lossy());
    let to = wide(&to.to_string_lossy());
    // A delete in the old folder plus a create in the new one is understood
    // by every folder view, whether or not it watches both folders.
    // FLUSHNOWAIT: never block. During a drop Explorer waits inside
    // DoDragDrop for this process, so a synchronous flush could deadlock.
    // SAFETY: both strings are NUL-terminated and outlive the calls; the shell
    // copies the paths before returning.
    unsafe {
        SHChangeNotify(
            SHCNE_DELETE,
            SHCNF_PATHW | SHCNF_FLUSHNOWAIT,
            Some(from.as_ptr().cast()),
            None,
        );
        SHChangeNotify(
            SHCNE_CREATE,
            SHCNF_PATHW | SHCNF_FLUSHNOWAIT,
            Some(to.as_ptr().cast()),
            None,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_attributes_filters_hidden_protected_and_desktop_ini() {
        let hidden = FILE_ATTRIBUTE_HIDDEN.0;
        let system = FILE_ATTRIBUTE_SYSTEM.0;
        let shown = ShellDisplay {
            show_hidden: true,
            show_superhidden: true,
            ..ShellDisplay::default()
        };
        let hidden_off = ShellDisplay::default();

        assert!(keep_attributes("file.txt", 0, &hidden_off));
        assert!(!keep_attributes("desktop.ini", 0, &shown));
        assert!(!keep_attributes("Desktop.INI", 0, &shown));
        assert!(!keep_attributes("h.txt", hidden, &hidden_off));
        assert!(keep_attributes("h.txt", hidden, &shown));
        assert!(!keep_attributes("s.txt", system, &hidden_off));
        assert!(keep_attributes("s.txt", system, &shown));
    }

    #[test]
    fn a_status_size_uses_the_shell_formatter() {
        let mut buffer = [0u16; 260];
        // SAFETY: a valid writable wide buffer.
        let result = unsafe {
            StrFormatByteSizeEx(
                2048,
                SFBS_FLAGS_ROUND_TO_NEAREST_DISPLAYED_DIGIT,
                &mut buffer,
            )
        };
        assert!(result.is_ok(), "{result:?}");
        assert!(!wide_text(&buffer).is_empty(), "{result:?}");
        // The unit follows the machine's locale and Windows build ("KiB" on
        // newer ones), so compare with the raw call instead of a unit.
        assert_eq!(format_bytes(2048), wide_text(&buffer));
    }

    #[test]
    fn the_type_name_cache_key_folds_case_and_marks_folders() {
        assert_eq!(type_name_key(Path::new("a.TXT"), false), "txt");
        assert_eq!(type_name_key(Path::new("b.txt"), false), "txt");
        assert_eq!(type_name_key(Path::new("no-extension"), false), "");
        assert_eq!(type_name_key(Path::new("archive.zip"), true), "<folder>");
    }

    #[test]
    fn a_type_name_loaded_on_another_thread_is_read_here() {
        let key = type_name_key(Path::new("probe.plinth-shared-cache"), false);
        remember_shared_type_name(key, "Shared type".into());
        let name = std::thread::spawn(|| type_name(Path::new("other.plinth-shared-cache"), false))
            .join()
            .expect("the reading thread");
        assert_eq!(name.as_deref(), Some("Shared type"));
    }

    fn entry(path: &str, kind: ItemKind) -> FolderEntry {
        FolderEntry {
            path: PathBuf::from(path),
            label: String::new(),
            kind,
            size: None,
            modified: None,
            created: None,
            hidden: false,
            cloud_status: plinth_core::CloudStatus::None,
        }
    }

    #[test]
    fn prewarming_caches_each_distinct_extension() {
        prewarm_type_names(&[
            entry("a.txt", ItemKind::File),
            entry("b.txt", ItemKind::File),
            entry("sub", ItemKind::Folder),
        ]);
        assert!(shared_type_name("txt").is_some());
        assert!(shared_type_name("<folder>").is_some());
    }

    #[test]
    fn a_kilobyte_size_carries_its_unit() {
        let text = format_kb(1_234 * 1024);
        // The unit itself follows the locale and Windows build ("KB", "KiB"),
        // so require a number and something after it rather than a unit.
        assert!(text.chars().any(|c| c.is_ascii_digit()), "{text}");
        assert!(
            text.chars()
                .any(|c| !c.is_ascii_digit() && !c.is_whitespace()),
            "{text}"
        );
    }

    #[test]
    fn a_time_before_the_epoch_has_no_seconds() {
        use std::time::{Duration, UNIX_EPOCH};
        assert_eq!(epoch_seconds(UNIX_EPOCH), Some(0));
        assert_eq!(
            epoch_seconds(UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
            Some(1_700_000_000)
        );
        assert_eq!(epoch_seconds(UNIX_EPOCH - Duration::from_secs(1)), None);
    }

    #[test]
    fn item_facts_reads_files_and_folders_and_defaults_when_missing() {
        let folder = std::env::temp_dir().join(format!("plinth-facts-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("five.txt");
        std::fs::write(&file, "hello").unwrap();

        let file_facts = item_facts(&file);
        let folder_facts = item_facts(&folder);
        let missing_facts = item_facts(&folder.join("missing.txt"));
        let missing = read_item_facts(&folder.join("missing.txt"));
        let _ = std::fs::remove_dir_all(&folder);

        assert!(!file_facts.is_folder);
        assert_eq!(file_facts.size, Some(5));
        assert!(file_facts.modified.is_some());
        assert!(file_facts.created.is_some());
        assert!(folder_facts.is_folder);
        assert_eq!(folder_facts.size, None);
        assert_eq!(missing_facts, ItemFacts::default());
        assert_eq!(missing, None, "a missing path is not an empty one");
    }

    #[test]
    fn a_failed_read_means_gone_only_when_not_found_under_a_root_that_answers() {
        const NOT_FOUND: Option<i32> = Some(2);
        const PATH_NOT_FOUND: Option<i32> = Some(3);
        const ACCESS_DENIED: Option<i32> = Some(5);
        const NOT_READY: Option<i32> = Some(21);
        const BAD_NETPATH: Option<i32> = Some(53);
        let answers = || true;
        let silent = || false;
        assert_eq!(failed_read_state(NOT_FOUND, answers), FileState::Gone);
        assert_eq!(failed_read_state(PATH_NOT_FOUND, answers), FileState::Gone);
        // An unplugged drive says "path not found" too.
        assert_eq!(
            failed_read_state(PATH_NOT_FOUND, silent),
            FileState::Unreachable
        );
        for unknown in [ACCESS_DENIED, NOT_READY, BAD_NETPATH, None] {
            let asked_the_root = || panic!("a dead share must not be read twice");
            assert_eq!(
                failed_read_state(unknown, asked_the_root),
                FileState::Unreachable
            );
        }
    }

    #[test]
    fn a_deleted_file_is_gone_and_one_on_a_missing_drive_is_not() {
        let folder = std::env::temp_dir().join(format!("plinth-file-state-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("here.txt");
        std::fs::write(&file, "x").unwrap();

        let present = file_state(&file);
        let deleted = file_state(&folder.join("deleted.txt"));
        let in_a_deleted_folder = file_state(&folder.join("no folder").join("a.txt"));
        let _ = std::fs::remove_dir_all(&folder);

        assert!(matches!(present, FileState::Present(_)));
        assert_eq!(deleted, FileState::Gone);
        assert_eq!(in_a_deleted_folder, FileState::Gone);
        assert!(file_is_gone(&file), "its folder was just removed");

        // A drive letter nothing is mounted on, when this machine has one.
        let unplugged = ('D'..='Z')
            .map(|letter| PathBuf::from(format!(r"{letter}:\")))
            .find(|root| !root.exists());
        if let Some(root) = unplugged {
            let on_it = root.join("folder").join("a.txt");
            assert_eq!(file_state(&on_it), FileState::Unreachable);
            assert!(!file_is_gone(&on_it));
        }
        assert_eq!(
            file_state(Path::new(r"relative\a.txt")),
            FileState::Unreachable,
            "a path with no root is never called gone"
        );
    }
}
