use std::path::{Path, PathBuf};
use std::process::Command;

use discow_core::{DeleteGuardError, NodeId, SafetyClass, SizeTree};
use windows_sys::Win32::Foundation::S_OK;
use windows_sys::Win32::UI::Shell::{
    SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW, SHQUERYRBINFO,
    SHQueryRecycleBinW,
};

/// Current item count and total size stored in the Windows Recycle Bin across all drives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RecycleBinInfo {
    pub item_count: u64,
    pub total_bytes: u64,
}

/// Queries the Windows Recycle Bin across all mounted drives.
pub fn query_recycle_bin() -> RecycleBinInfo {
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        i64Size: 0,
        i64NumItems: 0,
    };
    let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    if hr == S_OK {
        RecycleBinInfo {
            item_count: info.i64NumItems.max(0) as u64,
            total_bytes: info.i64Size.max(0) as u64,
        }
    } else {
        RecycleBinInfo::default()
    }
}

/// Empties the Windows Recycle Bin across all drives without showing a native Windows prompt.
pub fn empty_recycle_bin() -> Result<(), String> {
    let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    let hr = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), flags) };
    // 0x8000FFFF (E_UNEXPECTED) is returned by Windows when the Recycle Bin is already empty.
    if hr == S_OK || hr == -2147418113_i32 {
        Ok(())
    } else {
        Err(format!(
            "SHEmptyRecycleBinW failed (HRESULT 0x{:08X})",
            hr as u32
        ))
    }
}

/// Outcome of attempting to move a scanned node to the Windows Recycle Bin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteOutcome {
    MovedToRecycleBin { reclaimed_bytes: u64 },
    RecycleBinRejected { path: PathBuf, reason: String },
    GuardBlocked(DeleteGuardError),
}

/// Moves `path` to the Windows Recycle Bin.
/// Never falls back to permanent deletion (`fs::remove_*`).
pub fn trash_path(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|err| err.to_string())
}

/// Moves a `SizeTree` node to the Windows Recycle Bin after enforcing safety guards.
/// Never falls back to permanent deletion (`fs::remove_*`).
pub fn move_to_recycle_bin(tree: &mut SizeTree, id: NodeId) -> DeleteOutcome {
    let node = tree.node(id);
    if node.deleted {
        return DeleteOutcome::GuardBlocked(DeleteGuardError::AlreadyDeleted);
    }
    match node.safety {
        SafetyClass::ProtectedSystem => {
            return DeleteOutcome::GuardBlocked(DeleteGuardError::ProtectedNode);
        }
        SafetyClass::ReadOnlyApp => {
            return DeleteOutcome::GuardBlocked(DeleteGuardError::ReadOnlyNode);
        }
        SafetyClass::UserManageable | SafetyClass::CleanableTarget => {}
    }

    let path = tree.full_path(id);
    match trash_path(&path) {
        Ok(()) => match tree.mark_deleted(id) {
            Ok(reclaimed_bytes) => DeleteOutcome::MovedToRecycleBin { reclaimed_bytes },
            Err(err) => DeleteOutcome::GuardBlocked(err),
        },
        Err(reason) => DeleteOutcome::RecycleBinRejected { path, reason },
    }
}

/// Opens `path` in Windows File Explorer, selecting the item if it is a file.
pub fn open_in_explorer(path: &Path) -> std::io::Result<()> {
    let mut cmd = Command::new("explorer.exe");
    if path.is_dir() {
        cmd.arg(path);
    } else {
        cmd.arg(format!("/select,{}", path.display()));
    }
    cmd.spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use discow_core::{NodeKind, SafetyClass};

    use super::*;

    #[test]
    fn test_move_to_recycle_bin_refuses_protected_without_fs_call() {
        let mut tree = SizeTree::new("C:\\".to_string(), PathBuf::from("C:\\"));
        let root = tree.root();
        let windows = tree.add_child(
            root,
            "Windows".to_string(),
            NodeKind::Directory,
            SafetyClass::ProtectedSystem,
            0,
        );
        let program_files = tree.add_child(
            root,
            "Program Files".to_string(),
            NodeKind::Directory,
            SafetyClass::ReadOnlyApp,
            0,
        );
        tree.finalize_aggregates();

        assert_eq!(
            move_to_recycle_bin(&mut tree, windows),
            DeleteOutcome::GuardBlocked(DeleteGuardError::ProtectedNode)
        );
        assert_eq!(
            move_to_recycle_bin(&mut tree, program_files),
            DeleteOutcome::GuardBlocked(DeleteGuardError::ReadOnlyNode)
        );
        assert!(!tree.node(windows).deleted);
        assert!(!tree.node(program_files).deleted);
    }

    #[test]
    fn test_recycle_bin_rejection_returns_structured_warning() {
        let nonexistent_root = PathBuf::from(r"C:\__discow_nonexistent_test_root__");
        let mut tree = SizeTree::new("root".to_string(), nonexistent_root);
        let root = tree.root();
        let missing = tree.add_child(
            root,
            "does_not_exist.bin".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            512,
        );
        tree.finalize_aggregates();

        let expected_path = tree.full_path(missing);
        let outcome = move_to_recycle_bin(&mut tree, missing);
        match outcome {
            DeleteOutcome::RecycleBinRejected { path, reason } => {
                assert_eq!(path, expected_path);
                assert!(!reason.is_empty());
            }
            other => panic!("expected RecycleBinRejected, got {other:?}"),
        }
        assert!(!tree.node(missing).deleted);
    }
}
