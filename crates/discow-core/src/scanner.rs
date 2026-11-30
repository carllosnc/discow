use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::tree::SizeTree;

/// Incremental progress snapshot emitted while a filesystem scan is running.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanProgress {
    pub files_scanned: u64,
    pub bytes_scanned: u64,
    pub skipped_access_denied: u64,
    pub current_path: PathBuf,
}

/// Streaming events emitted by a [`DiskScanner`] implementation.
#[derive(Debug, Clone)]
pub enum ScanEvent {
    Progress(ScanProgress),
    Finished(SizeTree),
    Cancelled,
    Error(String),
}

/// Platform-independent filesystem scanner abstraction supporting cancellation and streaming progress.
pub trait DiskScanner: Send + Sync {
    fn scan(
        &self,
        root: PathBuf,
        is_system_drive: bool,
        cancel: Arc<AtomicBool>,
        on_event: Box<dyn FnMut(ScanEvent) + Send>,
    );
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;

    struct MockScanner;

    impl DiskScanner for MockScanner {
        fn scan(
            &self,
            root: PathBuf,
            _is_system_drive: bool,
            cancel: Arc<AtomicBool>,
            mut on_event: Box<dyn FnMut(ScanEvent) + Send>,
        ) {
            if cancel.load(Ordering::Relaxed) {
                on_event(ScanEvent::Cancelled);
                return;
            }
            on_event(ScanEvent::Progress(ScanProgress {
                files_scanned: 1,
                bytes_scanned: 128,
                skipped_access_denied: 0,
                current_path: root.clone(),
            }));
            let tree = SizeTree::new(root.to_string_lossy().into_owned(), root);
            on_event(ScanEvent::Finished(tree));
        }
    }

    #[test]
    fn test_disk_scanner_trait_object_and_cancellation() {
        let scanner: Arc<dyn DiskScanner> = Arc::new(MockScanner);
        let cancel = Arc::new(AtomicBool::new(true));
        let (tx, rx) = std::sync::mpsc::channel();

        scanner.scan(
            PathBuf::from("C:\\"),
            true,
            cancel,
            Box::new(move |ev| {
                let _ = tx.send(ev);
            }),
        );

        let events: Vec<_> = rx.try_iter().collect();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], ScanEvent::Cancelled));
    }

    #[test]
    fn test_disk_scanner_emits_progress_and_finished() {
        let scanner: Arc<dyn DiskScanner> = Arc::new(MockScanner);
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();

        scanner.scan(
            PathBuf::from("D:\\Data"),
            false,
            cancel,
            Box::new(move |ev| {
                let _ = tx.send(ev);
            }),
        );

        let events: Vec<_> = rx.try_iter().collect();
        assert_eq!(events.len(), 2);
        assert!(matches!(events[0], ScanEvent::Progress(_)));
        assert!(matches!(events[1], ScanEvent::Finished(_)));
    }
}
