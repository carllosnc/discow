use std::path::PathBuf;

use discow_core::VolumeInfo;
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
};

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;

/// Enumerates mounted fixed and removable Windows volumes with capacity and label metadata.
pub fn list_volumes() -> Vec<VolumeInfo> {
    let required_len = unsafe { GetLogicalDriveStringsW(0, std::ptr::null_mut()) };
    if required_len == 0 {
        return Vec::new();
    }

    let mut buffer = vec![0u16; required_len as usize + 1];
    let written = unsafe { GetLogicalDriveStringsW(buffer.len() as u32, buffer.as_mut_ptr()) };
    if written == 0 {
        return Vec::new();
    }

    let system_drive = std::env::var_os("SystemDrive")
        .map(|v| v.to_string_lossy().to_ascii_uppercase());

    let mut volumes = Vec::new();
    for slice in buffer[..written as usize].split(|&c| c == 0) {
        if slice.is_empty() {
            continue;
        }

        let mut wide_root = slice.to_vec();
        wide_root.push(0);

        let drive_type = unsafe { GetDriveTypeW(wide_root.as_ptr()) };
        if drive_type != DRIVE_FIXED && drive_type != DRIVE_REMOVABLE {
            continue;
        }

        let mut free_available = 0u64;
        let mut total_bytes = 0u64;
        let mut total_free = 0u64;
        let space_ok = unsafe {
            GetDiskFreeSpaceExW(
                wide_root.as_ptr(),
                &mut free_available,
                &mut total_bytes,
                &mut total_free,
            )
        };
        if space_ok == 0 || total_bytes == 0 {
            continue;
        }

        let mut label_buf = [0u16; 261];
        let mut fs_buf = [0u16; 64];
        let info_ok = unsafe {
            GetVolumeInformationW(
                wide_root.as_ptr(),
                label_buf.as_mut_ptr(),
                label_buf.len() as u32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                fs_buf.as_mut_ptr(),
                fs_buf.len() as u32,
            )
        };

        let (label, fs_type) = if info_ok != 0 {
            (decode_wide_z(&label_buf), decode_wide_z(&fs_buf))
        } else {
            (String::new(), String::new())
        };

        let root_str = String::from_utf16_lossy(slice);
        let is_system_drive = system_drive.as_deref().is_some_and(|sys| {
            let trimmed = root_str.trim_end_matches('\\').to_ascii_uppercase();
            trimmed == sys
        });

        volumes.push(VolumeInfo {
            root: PathBuf::from(root_str),
            label,
            fs_type,
            total_bytes,
            free_bytes: total_free,
            is_system_drive,
        });
    }

    volumes.sort_by(|a, b| a.root.cmp(&b.root));
    volumes
}

fn decode_wide_z(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_volumes_returns_at_least_one_drive() {
        let volumes = list_volumes();
        assert!(!volumes.is_empty(), "expected at least one mounted volume");
        assert!(
            volumes.iter().all(|v| v.total_bytes > 0),
            "expected all enumerated volumes to have total_bytes > 0"
        );
    }
}
