//! OneDrive root discovery and cloud-availability status from file attributes.
//!
//! Only a lens whose folder sits under a OneDrive account's root shows the
//! Status column. Roots come from `HKCU\Software\Microsoft\OneDrive\Accounts\*`
//! (`UserFolder` and every value name under `Tenants\*`), read off the UI
//! thread when a lens binds or changes its folder.

use std::path::{Path, PathBuf};

use deskspace_core::CloudStatus;
use windows::Win32::Foundation::{
    ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, MAX_PATH, PROPERTYKEY,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_PINNED, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
    FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_UNPINNED,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegEnumValueW,
    RegGetValueW, RegOpenKeyExW,
};
use windows::Win32::UI::Shell::PropertiesSystem::{
    GPS_DEFAULT, IPropertyStore, SHGetPropertyStoreFromParsingName,
};
use windows::core::{GUID, PCWSTR, PWSTR, w};

use crate::win32::names::is_inside;
use crate::win32::system::wide;

/// Registry path holding the user's configured OneDrive accounts.
const ACCOUNTS_KEY: PCWSTR = w!(r"Software\Microsoft\OneDrive\Accounts");

/// `PKEY_StorageProviderState` (`{E77E90DF-6271-4F5B-834F-2DD1F245DDA4}`, pid 3):
/// Explorer's cached availability state (`1` = OnlineOnly, `2` = Available,
/// `3` = AlwaysAvailable), which distinguishes OneDrive folders whose directory
/// metadata was opened without setting `FILE_ATTRIBUTE_RECALL_ON_OPEN`.
const PKEY_STORAGE_PROVIDER_STATE: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xE77E90DF_6271_4F5B_834F_2DD1F245DDA4),
    pid: 3,
};

/// Maps raw Win32 file attributes to explicit cloud-placeholder states without
/// opening the file (`None` when neither online-only nor pinned).
pub(crate) fn cloud_status_from_raw_attributes(attributes: u32, is_folder: bool) -> CloudStatus {
    if attributes & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_OFFLINE.0) != 0
        || (is_folder && attributes & FILE_ATTRIBUTE_RECALL_ON_OPEN.0 != 0)
    {
        CloudStatus::OnlineOnly
    } else if attributes & FILE_ATTRIBUTE_PINNED.0 != 0 {
        CloudStatus::AlwaysAvailable
    } else if is_folder && attributes & FILE_ATTRIBUTE_UNPINNED.0 != 0 {
        CloudStatus::OnlineOnly
    } else {
        CloudStatus::None
    }
}

/// Whether a OneDrive folder's raw attributes are ambiguous enough to require
/// checking `System.StorageProviderState`: an opened OneDrive folder with no
/// explicit recall/pinned/unpinned flag still has a cloud reparse point whose
/// effective availability depends on its contents.
pub(crate) fn needs_folder_provider_state(
    attributes: u32,
    is_folder: bool,
    in_onedrive: bool,
) -> bool {
    in_onedrive
        && is_folder
        && (attributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0)
        && cloud_status_from_raw_attributes(attributes, true) == CloudStatus::None
}

/// Maps `System.StorageProviderState` (`u32`) to `CloudStatus`.
pub(crate) fn cloud_status_from_storage_provider_state(state: u32) -> Option<CloudStatus> {
    match state {
        1 => Some(CloudStatus::OnlineOnly),
        2 => Some(CloudStatus::Available),
        3 => Some(CloudStatus::AlwaysAvailable),
        _ => None,
    }
}

/// Queries `System.StorageProviderState` for a OneDrive folder without passing
/// `GPS_OPENSLOWITEM`, so placeholders are never hydrated.
pub(crate) fn query_folder_cloud_status(path: &Path) -> Option<CloudStatus> {
    let wide_path = wide(&path.to_string_lossy());
    // SAFETY: `wide_path` is NUL-terminated and `GPS_DEFAULT` asks the shell
    // property system for cached/in-place properties without hydrating files.
    let store: IPropertyStore =
        unsafe { SHGetPropertyStoreFromParsingName(PCWSTR(wide_path.as_ptr()), None, GPS_DEFAULT) }
            .ok()?;
    // SAFETY: `store` is a valid `IPropertyStore` and `PKEY_STORAGE_PROVIDER_STATE`
    // is a valid constant property key.
    let value = unsafe { store.GetValue(&PKEY_STORAGE_PROVIDER_STATE) }.ok()?;
    let state = u32::try_from(&value).ok()?;
    cloud_status_from_storage_provider_state(state)
}

/// Resolves a listed entry's OneDrive cloud status, querying
/// `System.StorageProviderState` for ambiguous OneDrive reparse-point folders
/// while `remaining_probes` is non-zero.
pub(crate) fn resolve_folder_cloud_status(
    path: &Path,
    attributes: u32,
    is_folder: bool,
    in_onedrive: bool,
    remaining_probes: &mut usize,
) -> CloudStatus {
    let base = cloud_status_from_attributes(attributes, is_folder, in_onedrive);
    if needs_folder_provider_state(attributes, is_folder, in_onedrive) && *remaining_probes > 0 {
        *remaining_probes -= 1;
        query_folder_cloud_status(path).unwrap_or(base)
    } else {
        base
    }
}

/// Maps Win32 file attributes to a OneDrive item's steady-state cloud status.
/// Folders outside OneDrive always yield `CloudStatus::None`; inside OneDrive,
/// any item that is neither online-only nor pinned is available on this device.
pub(crate) fn cloud_status_from_attributes(
    attributes: u32,
    is_folder: bool,
    in_onedrive: bool,
) -> CloudStatus {
    if !in_onedrive {
        return CloudStatus::None;
    }
    match cloud_status_from_raw_attributes(attributes, is_folder) {
        CloudStatus::None => CloudStatus::Available,
        status => status,
    }
}

/// Whether `path` equals or lies inside any configured OneDrive root.
pub(crate) fn is_path_in_onedrive(path: &Path, roots: &[PathBuf]) -> bool {
    roots
        .iter()
        .any(|root| !root.as_os_str().is_empty() && is_inside(path, root))
}

/// Whether `path` (or its resolved final path) lies under a OneDrive root in
/// the current user's registry. Called off the UI thread when a lens opens.
pub(crate) fn is_onedrive_folder(path: &Path, resolved: Option<&Path>) -> bool {
    let roots = onedrive_roots();
    is_path_in_onedrive(path, &roots)
        || resolved.is_some_and(|final_path| is_path_in_onedrive(final_path, &roots))
}

/// Owned `HKEY` handle closed on drop.
struct RegKey(HKEY);

impl RegKey {
    fn open(parent: HKEY, subkey: PCWSTR) -> Option<Self> {
        let mut handle = HKEY::default();
        // SAFETY: `parent` is an open key or predefined hive, `subkey` is
        // NUL-terminated, and `handle` receives the opened key.
        let status = unsafe { RegOpenKeyExW(parent, subkey, None, KEY_READ, &mut handle) };
        (status == ERROR_SUCCESS).then_some(Self(handle))
    }

    fn subkeys(&self) -> Vec<Vec<u16>> {
        let mut names = Vec::new();
        let mut buffer = vec![0u16; MAX_PATH as usize + 1];
        let mut index = 0u32;
        loop {
            let mut len = buffer.len() as u32;
            // SAFETY: `self.0` is an open key with `KEY_READ`, `buffer` is a
            // writable UTF-16 buffer of `len` elements.
            let status = unsafe {
                RegEnumKeyExW(
                    self.0,
                    index,
                    Some(PWSTR(buffer.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status == ERROR_MORE_DATA {
                buffer.resize(buffer.len() * 2, 0);
                continue;
            }
            if status != ERROR_SUCCESS {
                break;
            }
            let mut name = buffer[..len as usize].to_vec();
            name.push(0);
            names.push(name);
            index += 1;
        }
        names
    }

    fn string_value(&self, name: PCWSTR) -> Option<String> {
        let mut bytes = 0u32;
        // SAFETY: `self.0` is an open key, `name` is NUL-terminated; passing
        // `None` for `pvData` queries the required byte size.
        let status = unsafe {
            RegGetValueW(
                self.0,
                None,
                name,
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut bytes),
            )
        };
        if status != ERROR_SUCCESS || bytes < 2 {
            return None;
        }
        let mut buffer = vec![0u16; (bytes as usize).div_ceil(2)];
        let mut read_bytes = (buffer.len() * 2) as u32;
        // SAFETY: `buffer` has capacity for `read_bytes` bytes.
        let status = unsafe {
            RegGetValueW(
                self.0,
                None,
                name,
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut read_bytes),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let units = (read_bytes as usize / 2).min(buffer.len());
        let end = buffer[..units]
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(units);
        let value = String::from_utf16_lossy(&buffer[..end]);
        (!value.is_empty()).then_some(value)
    }

    fn value_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        let mut buffer = vec![0u16; MAX_PATH as usize + 1];
        let mut index = 0u32;
        loop {
            let mut len = buffer.len() as u32;
            // SAFETY: `self.0` is an open key with `KEY_READ`, `buffer` is a
            // writable UTF-16 buffer of `len` elements.
            let status = unsafe {
                RegEnumValueW(
                    self.0,
                    index,
                    Some(PWSTR(buffer.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status == ERROR_MORE_DATA {
                buffer.resize(buffer.len() * 2, 0);
                continue;
            }
            if status != ERROR_SUCCESS {
                break;
            }
            let name = String::from_utf16_lossy(&buffer[..len as usize]);
            if !name.is_empty() {
                names.push(name);
            }
            index += 1;
        }
        names
    }
}

impl Drop for RegKey {
    fn drop(&mut self) {
        // SAFETY: `self.0` was opened in `RegKey::open` and is closed once.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

/// Discovers configured OneDrive and synced SharePoint roots from
/// `HKCU\Software\Microsoft\OneDrive\Accounts\*`: each account's `UserFolder`
/// value plus every value name under its `Tenants\*` subkeys.
pub(crate) fn onedrive_roots() -> Vec<PathBuf> {
    let Some(accounts) = RegKey::open(HKEY_CURRENT_USER, ACCOUNTS_KEY) else {
        return Vec::new();
    };
    let mut roots = Vec::new();
    let tenants_subkey = wide("Tenants");
    for account_name in accounts.subkeys() {
        let Some(account) = RegKey::open(accounts.0, PCWSTR(account_name.as_ptr())) else {
            continue;
        };
        if let Some(folder) = account.string_value(w!("UserFolder")) {
            roots.push(PathBuf::from(folder));
        }
        if let Some(tenants) = RegKey::open(account.0, PCWSTR(tenants_subkey.as_ptr())) {
            for tenant_name in tenants.subkeys() {
                if let Some(tenant) = RegKey::open(tenants.0, PCWSTR(tenant_name.as_ptr())) {
                    for root in tenant.value_names() {
                        roots.push(PathBuf::from(root));
                    }
                }
            }
        }
    }
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_status_maps_file_attributes_inside_onedrive() {
        assert_eq!(
            cloud_status_from_attributes(0, false, true),
            CloudStatus::Available
        );
        assert_eq!(
            cloud_status_from_attributes(0, true, true),
            CloudStatus::Available
        );
        assert_eq!(
            cloud_status_from_attributes(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0, false, true),
            CloudStatus::OnlineOnly
        );
        assert_eq!(
            cloud_status_from_attributes(FILE_ATTRIBUTE_OFFLINE.0, false, true),
            CloudStatus::OnlineOnly
        );
        assert_eq!(
            cloud_status_from_attributes(FILE_ATTRIBUTE_RECALL_ON_OPEN.0, true, true),
            CloudStatus::OnlineOnly
        );
        assert_eq!(
            cloud_status_from_attributes(FILE_ATTRIBUTE_RECALL_ON_OPEN.0, false, true),
            CloudStatus::Available,
            "RECALL_ON_OPEN marks online-only only on folders"
        );
        assert_eq!(
            cloud_status_from_attributes(FILE_ATTRIBUTE_PINNED.0, false, true),
            CloudStatus::AlwaysAvailable
        );
        assert_eq!(
            cloud_status_from_attributes(
                FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_PINNED.0,
                false,
                true,
            ),
            CloudStatus::OnlineOnly,
            "recall takes precedence over pinned"
        );
    }

    #[test]
    fn non_onedrive_folders_never_show_cloud_status() {
        for attrs in [
            0,
            FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0,
            FILE_ATTRIBUTE_OFFLINE.0,
            FILE_ATTRIBUTE_PINNED.0,
        ] {
            assert_eq!(
                cloud_status_from_attributes(attrs, false, false),
                CloudStatus::None
            );
            assert_eq!(
                cloud_status_from_attributes(attrs, true, false),
                CloudStatus::None
            );
        }
    }

    #[test]
    fn raw_attributes_report_explicit_cloud_states_without_opening_files() {
        assert_eq!(
            cloud_status_from_raw_attributes(0, false),
            CloudStatus::None
        );
        assert_eq!(
            cloud_status_from_raw_attributes(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0, false),
            CloudStatus::OnlineOnly
        );
        assert_eq!(
            cloud_status_from_raw_attributes(FILE_ATTRIBUTE_PINNED.0, true),
            CloudStatus::AlwaysAvailable
        );
    }

    #[test]
    fn onedrive_root_matching_checks_whole_components_and_case() {
        let roots = vec![
            PathBuf::from(r"C:\Users\me\OneDrive"),
            PathBuf::from(r"C:\Users\me\Contoso\Team Site - Documents"),
            PathBuf::new(),
        ];
        assert!(is_path_in_onedrive(
            Path::new(r"C:\Users\me\OneDrive"),
            &roots
        ));
        assert!(is_path_in_onedrive(
            Path::new(r"c:\users\me\onedrive\Projects\Q4"),
            &roots
        ));
        assert!(is_path_in_onedrive(
            Path::new(r"\\?\C:\Users\me\OneDrive\Docs"),
            &roots
        ));
        assert!(is_path_in_onedrive(
            Path::new(r"C:\Users\me\Contoso\Team Site - Documents\Specs"),
            &roots
        ));
        assert!(
            !is_path_in_onedrive(Path::new(r"C:\Users\me\OneDrive - Backup"), &roots),
            "prefix-only match must not count"
        );
        assert!(!is_path_in_onedrive(
            Path::new(r"C:\Users\me\Downloads"),
            &roots
        ));
    }

    #[test]
    fn unpinned_folders_classify_as_online_only_while_hydrated_unpinned_files_stay_available() {
        assert_eq!(
            cloud_status_from_attributes(
                FILE_ATTRIBUTE_REPARSE_POINT.0 | FILE_ATTRIBUTE_UNPINNED.0,
                true,
                true,
            ),
            CloudStatus::OnlineOnly
        );
        assert_eq!(
            cloud_status_from_attributes(
                FILE_ATTRIBUTE_REPARSE_POINT.0 | FILE_ATTRIBUTE_UNPINNED.0,
                false,
                true,
            ),
            CloudStatus::Available,
            "hydrated unpinned files without recall/offline stay available"
        );
        assert_eq!(
            cloud_status_from_attributes(
                FILE_ATTRIBUTE_PINNED.0 | FILE_ATTRIBUTE_UNPINNED.0,
                true,
                true,
            ),
            CloudStatus::AlwaysAvailable,
            "pinned takes precedence over unpinned"
        );
        assert_eq!(
            cloud_status_from_attributes(
                FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_PINNED.0,
                true,
                true,
            ),
            CloudStatus::OnlineOnly,
            "recall takes precedence over pinned"
        );
    }

    #[test]
    fn folder_provider_state_probe_runs_only_for_ambiguous_onedrive_reparse_folders() {
        assert!(needs_folder_provider_state(
            FILE_ATTRIBUTE_REPARSE_POINT.0,
            true,
            true
        ));
        assert!(!needs_folder_provider_state(
            FILE_ATTRIBUTE_REPARSE_POINT.0,
            false,
            true
        ));
        assert!(!needs_folder_provider_state(
            FILE_ATTRIBUTE_REPARSE_POINT.0,
            true,
            false
        ));
        assert!(!needs_folder_provider_state(
            FILE_ATTRIBUTE_REPARSE_POINT.0 | FILE_ATTRIBUTE_UNPINNED.0,
            true,
            true
        ));
        assert!(!needs_folder_provider_state(
            FILE_ATTRIBUTE_REPARSE_POINT.0 | FILE_ATTRIBUTE_PINNED.0,
            true,
            true
        ));
        assert!(!needs_folder_provider_state(0, true, true));
    }

    #[test]
    fn storage_provider_state_maps_known_values() {
        assert_eq!(
            cloud_status_from_storage_provider_state(1),
            Some(CloudStatus::OnlineOnly)
        );
        assert_eq!(
            cloud_status_from_storage_provider_state(2),
            Some(CloudStatus::Available)
        );
        assert_eq!(
            cloud_status_from_storage_provider_state(3),
            Some(CloudStatus::AlwaysAvailable)
        );
        assert_eq!(cloud_status_from_storage_provider_state(0), None);
        assert_eq!(cloud_status_from_storage_provider_state(4), None);
        assert_eq!(cloud_status_from_storage_provider_state(99), None);
    }
}
