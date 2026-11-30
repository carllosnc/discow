use std::collections::VecDeque;
use std::fs;
use std::io::ErrorKind;
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use discow_core::{
    DiskScanner, NodeId, NodeKind, SafetyClass, SafetyClassifier, ScanEvent, ScanProgress,
    SizeTree,
};
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// Parallel Windows filesystem scanner that skips NTFS junctions/reparse points.
#[derive(Debug, Clone, Copy, Default)]
pub struct WinParallelScanner;

struct WorkState {
    queue: VecDeque<(NodeId, PathBuf)>,
    active_workers: usize,
}

struct DiscoveredChild {
    name: String,
    kind: NodeKind,
    safety: SafetyClass,
    size: u64,
    dir_path: Option<PathBuf>,
}

impl DiskScanner for WinParallelScanner {
    fn scan(
        &self,
        root: PathBuf,
        is_system_drive: bool,
        cancel: Arc<AtomicBool>,
        on_event: Box<dyn FnMut(ScanEvent) + Send>,
    ) {
        let classifier = SafetyClassifier;
        scan_with_classifier(root, is_system_drive, cancel, on_event, move |path, sys| {
            classifier.classify_path(path, sys)
        });
    }
}

fn scan_with_classifier<F>(
    root: PathBuf,
    is_system_drive: bool,
    cancel: Arc<AtomicBool>,
    mut on_event: Box<dyn FnMut(ScanEvent) + Send>,
    classify: F,
) where
    F: Fn(&std::path::Path, bool) -> SafetyClass + Send + Sync,
{
        if cancel.load(Ordering::Relaxed) {
            on_event(ScanEvent::Cancelled);
            return;
        }

        if let Err(err) = fs::symlink_metadata(&root) {
            on_event(ScanEvent::Error(err.to_string()));
            return;
        }

        let root_name = root.to_string_lossy().into_owned();
        let tree = Mutex::new(SizeTree::new(root_name, root.clone()));

        let mut initial_queue = VecDeque::new();
        initial_queue.push_back((NodeId(0), root));
        let work_lock = Mutex::new(WorkState {
            queue: initial_queue,
            active_workers: 0,
        });
        let work_cv = Condvar::new();

        let files_scanned = AtomicU64::new(0);
        let bytes_scanned = AtomicU64::new(0);
        let skipped_access_denied = AtomicU64::new(0);

        let emitter = Mutex::new((on_event, Instant::now() - PROGRESS_INTERVAL));

        let worker_count = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .clamp(2, 8);

        std::thread::scope(|scope| {
            for _ in 0..worker_count {
                scope.spawn(|| {
                    loop {
                        let task = {
                            let mut state = work_lock.lock().expect("work_lock poisoned");
                            loop {
                                if cancel.load(Ordering::Relaxed) {
                                    work_cv.notify_all();
                                    return;
                                }
                                if let Some(item) = state.queue.pop_front() {
                                    state.active_workers += 1;
                                    break Some(item);
                                }
                                if state.active_workers == 0 {
                                    work_cv.notify_all();
                                    break None;
                                }
                                state = work_cv.wait(state).expect("work_lock poisoned");
                            }
                        };

                        let Some((parent_id, dir_path)) = task else {
                            return;
                        };

                        let mut discovered = Vec::new();
                        let mut local_files = 0u64;
                        let mut local_bytes = 0u64;
                        let mut local_denied = 0u64;

                        match fs::read_dir(&dir_path) {
                            Ok(entries) => {
                                for entry_res in entries {
                                    if cancel.load(Ordering::Relaxed) {
                                        break;
                                    }
                                    let entry = match entry_res {
                                        Ok(e) => e,
                                        Err(e) => {
                                            if e.kind() == ErrorKind::PermissionDenied {
                                                local_denied += 1;
                                            }
                                            continue;
                                        }
                                    };

                                    let metadata = match entry.metadata() {
                                        Ok(m) => m,
                                        Err(e) => {
                                            if e.kind() == ErrorKind::PermissionDenied {
                                                local_denied += 1;
                                            }
                                            continue;
                                        }
                                    };

                                    let child_path = entry.path();
                                    let name = entry.file_name().to_string_lossy().into_owned();
                                    let safety = classify(&child_path, is_system_drive);
                                    let attrs = metadata.file_attributes();

                                    if attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                                        discovered.push(DiscoveredChild {
                                            name,
                                            kind: NodeKind::ReparsePoint,
                                            safety,
                                            size: 0,
                                            dir_path: None,
                                        });
                                    } else if metadata.is_dir() {
                                        let dir_path = if safety == SafetyClass::ProtectedSystem {
                                            None
                                        } else {
                                            Some(child_path)
                                        };
                                        discovered.push(DiscoveredChild {
                                            name,
                                            kind: NodeKind::Directory,
                                            safety,
                                            size: 0,
                                            dir_path,
                                        });
                                    } else {
                                        let size = metadata.len();
                                        local_files += 1;
                                        local_bytes = local_bytes.saturating_add(size);
                                        discovered.push(DiscoveredChild {
                                            name,
                                            kind: NodeKind::File,
                                            safety,
                                            size,
                                            dir_path: None,
                                        });
                                    }
                                }
                            }
                            Err(e) => {
                                if e.kind() == ErrorKind::PermissionDenied {
                                    local_denied += 1;
                                }
                            }
                        }

                        if local_files > 0 {
                            files_scanned.fetch_add(local_files, Ordering::Relaxed);
                        }
                        if local_bytes > 0 {
                            bytes_scanned.fetch_add(local_bytes, Ordering::Relaxed);
                        }
                        if local_denied > 0 {
                            skipped_access_denied.fetch_add(local_denied, Ordering::Relaxed);
                        }

                        let mut new_dirs = Vec::new();
                        if !discovered.is_empty() && !cancel.load(Ordering::Relaxed) {
                            let mut tree_guard = tree.lock().expect("tree lock poisoned");
                            for item in discovered {
                                let child_id = tree_guard.add_child(
                                    parent_id,
                                    item.name,
                                    item.kind,
                                    item.safety,
                                    item.size,
                                );
                                if let Some(sub_path) = item.dir_path {
                                    new_dirs.push((child_id, sub_path));
                                }
                            }
                        }

                        {
                            let mut state = work_lock.lock().expect("work_lock poisoned");
                            state.active_workers -= 1;
                            if !cancel.load(Ordering::Relaxed) {
                                state.queue.extend(new_dirs);
                            }
                            work_cv.notify_all();
                        }

                        if !cancel.load(Ordering::Relaxed) {
                            let mut emit_guard = emitter.lock().expect("emitter lock poisoned");
                            if emit_guard.1.elapsed() >= PROGRESS_INTERVAL {
                                emit_guard.1 = Instant::now();
                                let progress = ScanProgress {
                                    files_scanned: files_scanned.load(Ordering::Relaxed),
                                    bytes_scanned: bytes_scanned.load(Ordering::Relaxed),
                                    skipped_access_denied: skipped_access_denied
                                        .load(Ordering::Relaxed),
                                    current_path: dir_path,
                                };
                                (emit_guard.0)(ScanEvent::Progress(progress));
                            }
                        }
                    }
                });
            }
        });

        let (mut on_event, _) = emitter.into_inner().expect("emitter lock poisoned");
        if cancel.load(Ordering::Relaxed) {
            on_event(ScanEvent::Cancelled);
            return;
        }

        let mut tree = tree.into_inner().expect("tree lock poisoned");
        tree.finalize_aggregates();
        on_event(ScanEvent::Finished(tree));
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::process::Command;
    use std::sync::mpsc;
    use std::time::{SystemTime, UNIX_EPOCH};

    use discow_core::NodeKind;

    use super::*;

    struct TempDirGuard {
        path: PathBuf,
        junction: Option<PathBuf>,
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            if let Some(j) = &self.junction {
                let _ = Command::new("cmd").args(["/C", "rmdir"]).arg(j).status();
            }
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn unique_temp_dir(name: &str) -> TempDirGuard {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock before UNIX_EPOCH")
            .as_nanos();
        let dir = std::env::temp_dir()
            .join(format!("discow_win_{name}_{}_{nanos}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp dir");
        TempDirGuard {
            path: dir,
            junction: None,
        }
    }

    #[test]
    fn test_scanner_builds_tree_and_skips_junctions() {
        let mut guard = unique_temp_dir("junction");
        let root = guard.path.clone();
        let sub = root.join("sub");
        fs::create_dir_all(&sub).expect("create sub dir");
        fs::write(sub.join("data.bin"), vec![0u8; 100]).expect("write 100-byte file");

        let junction = sub.join("loop_back");
        let status = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&junction)
            .arg(&root)
            .status()
            .expect("run mklink /J");
        assert!(status.success(), "mklink /J failed");
        guard.junction = Some(junction);

        let scanner = WinParallelScanner;
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();

        scanner.scan(
            root,
            false,
            cancel,
            Box::new(move |ev| {
                let _ = tx.send(ev);
            }),
        );

        let events: Vec<_> = rx.try_iter().collect();
        let tree = events
            .into_iter()
            .find_map(|ev| match ev {
                ScanEvent::Finished(t) => Some(t),
                _ => None,
            })
            .expect("expected ScanEvent::Finished");

        let root_node = tree.node(tree.root());
        assert_eq!(root_node.size, 100);
        assert_eq!(root_node.file_count, 1);

        let mut saw_reparse = false;
        let sub_id = root_node.children[0];
        for &child_id in &tree.node(sub_id).children {
            let child = tree.node(child_id);
            if child.name == "loop_back" {
                saw_reparse = true;
                assert_eq!(child.kind, NodeKind::ReparsePoint);
                assert_eq!(child.size, 0);
                assert!(child.children.is_empty());
            }
        }
        assert!(saw_reparse, "expected junction to be recorded as ReparsePoint");
    }

    #[test]
    fn test_scanner_respects_cancellation() {
        let guard = unique_temp_dir("cancel");
        let root = guard.path.clone();
        fs::write(root.join("a.txt"), b"hello").expect("write file");

        let scanner = WinParallelScanner;
        let cancel = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::channel();

        scanner.scan(
            root,
            false,
            cancel,
            Box::new(move |ev| {
                let _ = tx.send(ev);
            }),
        );

        let events: Vec<_> = rx.try_iter().collect();
        assert!(
            events.iter().any(|ev| matches!(ev, ScanEvent::Cancelled)),
            "expected ScanEvent::Cancelled"
        );
        assert!(
            !events.iter().any(|ev| matches!(ev, ScanEvent::Finished(_))),
            "did not expect ScanEvent::Finished when cancelled"
        );
    }

    #[test]
    fn test_scanner_skips_descending_into_protected_system_dirs() {
        let guard = unique_temp_dir("protected");
        let root = guard.path.clone();
        let protected = root.join("ProtectedDir");
        let normal = root.join("NormalDir");
        fs::create_dir_all(&protected).expect("create protected dir");
        fs::create_dir_all(&normal).expect("create normal dir");
        fs::write(protected.join("secret.sys"), vec![0u8; 500]).expect("write protected file");
        fs::write(normal.join("user.bin"), vec![0u8; 120]).expect("write normal file");

        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();

        scan_with_classifier(
            root,
            true,
            cancel,
            Box::new(move |ev| {
                let _ = tx.send(ev);
            }),
            |path, _is_sys| {
                if path.file_name().and_then(|n| n.to_str()) == Some("ProtectedDir") {
                    SafetyClass::ProtectedSystem
                } else {
                    SafetyClass::UserManageable
                }
            },
        );

        let tree = rx
            .try_iter()
            .find_map(|ev| match ev {
                ScanEvent::Finished(t) => Some(t),
                _ => None,
            })
            .expect("expected ScanEvent::Finished");

        let root_node = tree.node(tree.root());
        assert_eq!(root_node.size, 120);
        assert_eq!(root_node.file_count, 1);

        let protected_node = root_node
            .children
            .iter()
            .map(|&id| tree.node(id))
            .find(|n| n.name == "ProtectedDir")
            .expect("expected ProtectedDir node to be recorded");
        assert_eq!(protected_node.safety, SafetyClass::ProtectedSystem);
        assert_eq!(protected_node.size, 0);
        assert!(
            protected_node.children.is_empty(),
            "ProtectedSystem directory should not be traversed"
        );
    }
}
