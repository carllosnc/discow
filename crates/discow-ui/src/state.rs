use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use discow_core::{
    CapacitySegments, CleanableCategory, CleanupTarget, DiskScanner, NodeId, SafetyClass,
    ScanEvent, ScanProgress, SizeTree, VolumeInfo, collect_cleanup_targets,
};
use discow_win::{
    RecycleBinInfo, WinParallelScanner, empty_recycle_bin, list_volumes, open_in_explorer,
    query_recycle_bin, trash_path,
};
use gpui::{AsyncApp, Bounds, Context, FocusHandle, Pixels, UniformListScrollHandle, WeakEntity};

use crate::theme::format_bytes;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveTab {
    #[default]
    Overview,
    QuickCleanup,
    Explorer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartMode {
    #[default]
    Donut,
    StackedBar,
}

#[derive(Debug, Clone, Default)]
pub enum ScanState {
    #[default]
    Idle,
    Scanning(ScanProgress),
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteModalState {
    Confirm {
        targets: Vec<NodeId>,
    },
    Deleting {
        completed: usize,
        total_count: usize,
        reclaimed_bytes: u64,
        processed_bytes: u64,
        total_bytes: u64,
        current_item: String,
    },
    Completed {
        deleted_count: usize,
        reclaimed_bytes: u64,
        rejections: Vec<(PathBuf, String)>,
    },
    ConfirmEmptyRecycleBin {
        item_count: u64,
        total_bytes: u64,
    },
    EmptyingRecycleBin {
        completed_items: u64,
        total_items: u64,
        freed_bytes: u64,
        total_bytes: u64,
    },
    EmptiedRecycleBin {
        freed_bytes: u64,
        item_count: u64,
        error: Option<String>,
    },
}

enum DeleteWorkerEvent {
    Progress {
        completed: usize,
        reclaimed_bytes: u64,
        processed_bytes: u64,
        current_item: String,
    },
    Finished {
        succeeded: Vec<NodeId>,
        rejections: Vec<(PathBuf, String)>,
        refreshed_volumes: Vec<VolumeInfo>,
    },
}

enum EmptyBinWorkerEvent {
    Progress {
        completed_items: u64,
        freed_bytes: u64,
    },
    Finished {
        result: Result<(), String>,
        refreshed_volumes: Vec<VolumeInfo>,
        refreshed_bin: RecycleBinInfo,
    },
}

/// Final outcome of a delete batch: (succeeded ids, rejected paths with reasons, refreshed volumes).
type DeleteOutcome = (Vec<NodeId>, Vec<(PathBuf, String)>, Vec<VolumeInfo>);

pub struct ActiveScan {
    pub generation: u64,
    pub cancel_flag: Arc<AtomicBool>,
    pub progress: ScanProgress,
    pub is_full_drive: bool,
}

pub struct CachedVolumeScan {
    pub tree: SizeTree,
    pub scan_is_full_drive: bool,
    pub current_node: NodeId,
    pub cleanup_targets: Vec<CleanupTarget>,
    pub selected_cleanup_targets: HashSet<NodeId>,
    pub cleanup_category_filter: Option<CleanableCategory>,
    pub explorer_expanded: HashSet<NodeId>,
    pub last_progress: Option<ScanProgress>,
}

pub struct DiscowApp {
    pub volumes: Vec<VolumeInfo>,
    pub selected_volume: usize,
    pub recycle_bin: RecycleBinInfo,
    pub scan_cache: HashMap<String, CachedVolumeScan>,
    pub active_scans: HashMap<String, ActiveScan>,
    pub scan_errors: HashMap<String, String>,
    pub tree: Option<SizeTree>,
    pub scan_is_full_drive: bool,
    pub current_node: NodeId,
    pub active_tab: ActiveTab,
    pub chart_mode: ChartMode,
    pub is_deleting: bool,
    pub cleanup_targets: Vec<CleanupTarget>,
    pub selected_cleanup_targets: HashSet<NodeId>,
    pub cleanup_category_filter: Option<CleanableCategory>,
    pub explorer_expanded: HashSet<NodeId>,
    pub explorer_scroll_handle: UniformListScrollHandle,
    pub cleanup_scroll_handle: UniformListScrollHandle,
    pub status_message: Option<String>,
    pub last_progress: Option<ScanProgress>,
    pub hovered_donut_slice: Option<usize>,
    pub hovered_donut_subslice: Option<(usize, usize)>,
    pub delete_modal: Option<DeleteModalState>,
    pub donut_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub focus_handle: FocusHandle,
    pub refresh_anim_id: u64,
    pub results_anim_id: u64,
    pub modal_anim_id: u64,
    next_scan_generation: u64,
    tree_generation: u64,
}

impl DiscowApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let volumes = list_volumes();
        let selected_volume = volumes.iter().position(|v| v.is_system_drive).unwrap_or(0);
        let recycle_bin = query_recycle_bin();

        Self {
            volumes,
            selected_volume,
            recycle_bin,
            scan_cache: HashMap::new(),
            active_scans: HashMap::new(),
            scan_errors: HashMap::new(),
            tree: None,
            scan_is_full_drive: false,
            current_node: NodeId(0),
            active_tab: ActiveTab::Overview,
            chart_mode: ChartMode::Donut,
            is_deleting: false,
            cleanup_targets: Vec::new(),
            selected_cleanup_targets: HashSet::new(),
            cleanup_category_filter: None,
            explorer_expanded: HashSet::new(),
            explorer_scroll_handle: UniformListScrollHandle::new(),
            cleanup_scroll_handle: UniformListScrollHandle::new(),
            status_message: None,
            last_progress: None,
            hovered_donut_slice: None,
            hovered_donut_subslice: None,
            delete_modal: None,
            donut_bounds: Rc::new(Cell::new(None)),
            focus_handle: cx.focus_handle(),
            refresh_anim_id: 0,
            results_anim_id: 0,
            modal_anim_id: 0,
            next_scan_generation: 0,
            tree_generation: 0,
        }
    }

    pub fn selected_volume_key(&self) -> Option<String> {
        self.volume_key(self.selected_volume)
    }

    pub fn is_volume_scanning(&self, index: usize) -> bool {
        self.volume_key(index)
            .is_some_and(|key| self.active_scans.contains_key(&key))
    }

    pub fn is_scanning(&self) -> bool {
        self.is_volume_scanning(self.selected_volume)
    }

    pub fn has_active_scans(&self) -> bool {
        !self.active_scans.is_empty()
    }

    pub fn current_scan_state(&self) -> ScanState {
        if let Some(key) = self.selected_volume_key() {
            if let Some(scan) = self.active_scans.get(&key) {
                return ScanState::Scanning(scan.progress.clone());
            }
            if let Some(err) = self.scan_errors.get(&key) {
                return ScanState::Error(err.clone());
            }
        }
        ScanState::Idle
    }

    pub fn selected_volume_info(&self) -> Option<&VolumeInfo> {
        self.volumes.get(self.selected_volume)
    }

    fn volume_key(&self, index: usize) -> Option<String> {
        self.volumes.get(index).map(|v| {
            v.root
                .to_string_lossy()
                .replace('/', "\\")
                .to_ascii_lowercase()
        })
    }

    fn save_active_scan_to_cache(&mut self) {
        let Some(key) = self.volume_key(self.selected_volume) else {
            return;
        };
        if let Some(tree) = self.tree.take() {
            self.scan_cache.insert(
                key,
                CachedVolumeScan {
                    tree,
                    scan_is_full_drive: self.scan_is_full_drive,
                    current_node: self.current_node,
                    cleanup_targets: std::mem::take(&mut self.cleanup_targets),
                    selected_cleanup_targets: std::mem::take(&mut self.selected_cleanup_targets),
                    cleanup_category_filter: self.cleanup_category_filter.take(),
                    explorer_expanded: std::mem::take(&mut self.explorer_expanded),
                    last_progress: self.last_progress.take(),
                },
            );
        }
    }

    fn restore_scan_from_cache(&mut self) -> bool {
        let Some(key) = self.volume_key(self.selected_volume) else {
            return false;
        };
        if let Some(cached) = self.scan_cache.remove(&key) {
            self.tree = Some(cached.tree);
            self.scan_is_full_drive = cached.scan_is_full_drive;
            self.current_node = cached.current_node;
            self.cleanup_targets = cached.cleanup_targets;
            self.selected_cleanup_targets = cached.selected_cleanup_targets;
            self.cleanup_category_filter = cached.cleanup_category_filter;
            self.explorer_expanded = cached.explorer_expanded;
            self.last_progress = cached.last_progress;
            true
        } else {
            self.tree = None;
            self.scan_is_full_drive = false;
            self.current_node = NodeId(0);
            self.cleanup_targets.clear();
            self.selected_cleanup_targets.clear();
            self.cleanup_category_filter = None;
            self.explorer_expanded.clear();
            self.last_progress = None;
            false
        }
    }

    pub fn volume_for_path(&self, path: &Path) -> Option<&VolumeInfo> {
        let path_norm = path
            .to_string_lossy()
            .replace('/', "\\")
            .to_ascii_lowercase();
        self.volumes
            .iter()
            .filter(|v| {
                let root_norm = v
                    .root
                    .to_string_lossy()
                    .replace('/', "\\")
                    .to_ascii_lowercase();
                path_norm.starts_with(&root_norm)
            })
            .max_by_key(|v| v.root.as_os_str().len())
    }

    pub fn refresh_volumes(&mut self, cx: &mut Context<Self>) {
        self.refresh_anim_id = self.refresh_anim_id.wrapping_add(1);
        self.refresh_volumes_preserving_selection(list_volumes());
        self.recycle_bin = query_recycle_bin();
        cx.notify();
    }

    pub fn refresh_volumes_preserving_selection(&mut self, new_volumes: Vec<VolumeInfo>) {
        let prev_root = self
            .selected_volume_info()
            .map(|v| v.root.to_string_lossy().into_owned());
        self.volumes = new_volumes;
        self.selected_volume = prev_root
            .and_then(|root| {
                self.volumes
                    .iter()
                    .position(|v| v.root.to_string_lossy().eq_ignore_ascii_case(&root))
            })
            .or_else(|| self.volumes.iter().position(|v| v.is_system_drive))
            .unwrap_or(0);
    }

    pub fn reclaimable_bytes(&self) -> u64 {
        self.cleanup_targets.iter().map(|t| t.size).sum()
    }

    pub fn volume_segments(&self, index: usize) -> Option<CapacitySegments> {
        let vol = self.volumes.get(index)?;
        if index == self.selected_volume {
            if self.scan_is_full_drive
                && let Some(tree) = &self.tree
            {
                let manageable = tree.manageable_bytes();
                return Some(vol.segments(Some(manageable)));
            }
        } else if let Some(key) = self.volume_key(index)
            && let Some(cached) = self.scan_cache.get(&key)
            && cached.scan_is_full_drive
        {
            let manageable = cached.tree.manageable_bytes();
            return Some(vol.segments(Some(manageable)));
        }
        Some(vol.segments(None))
    }

    pub fn breadcrumbs(&self) -> Vec<(NodeId, String)> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };

        let mut trail = Vec::new();
        let mut cursor = Some(self.current_node);
        while let Some(id) = cursor {
            let node = tree.node(id);
            trail.push((id, node.name.clone()));
            cursor = node.parent;
        }
        trail.reverse();
        trail
    }

    pub fn select_volume(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.is_deleting || index >= self.volumes.len() || index == self.selected_volume {
            return;
        }
        self.tree_generation = self.tree_generation.wrapping_add(1);
        self.save_active_scan_to_cache();
        self.selected_volume = index;
        let restored = self.restore_scan_from_cache();
        if restored {
            self.results_anim_id = self.results_anim_id.wrapping_add(1);
        }
        self.status_message = None;
        self.hovered_donut_slice = None;
        self.hovered_donut_subslice = None;
        self.delete_modal = None;
        cx.notify();
    }

    pub fn set_tab(&mut self, tab: ActiveTab, cx: &mut Context<Self>) {
        if self.active_tab != tab {
            self.active_tab = tab;
            cx.notify();
        }
    }

    pub fn set_chart_mode(&mut self, mode: ChartMode, cx: &mut Context<Self>) {
        if self.chart_mode != mode {
            self.chart_mode = mode;
            self.hovered_donut_slice = None;
            self.hovered_donut_subslice = None;
            cx.notify();
        }
    }

    pub fn set_hovered_donut(
        &mut self,
        slice: Option<usize>,
        subslice: Option<(usize, usize)>,
        cx: &mut Context<Self>,
    ) {
        if self.hovered_donut_slice != slice || self.hovered_donut_subslice != subslice {
            self.hovered_donut_slice = slice;
            self.hovered_donut_subslice = subslice;
            cx.notify();
        }
    }

    pub fn navigate_to(&mut self, id: NodeId, cx: &mut Context<Self>) {
        if self.tree.is_some() && self.current_node != id {
            self.current_node = id;
            self.results_anim_id = self.results_anim_id.wrapping_add(1);
            self.hovered_donut_slice = None;
            self.hovered_donut_subslice = None;
            cx.notify();
        }
    }

    pub fn navigate_up(&mut self, cx: &mut Context<Self>) {
        if let Some(tree) = &self.tree
            && let Some(parent) = tree.node(self.current_node).parent
        {
            self.current_node = parent;
            self.results_anim_id = self.results_anim_id.wrapping_add(1);
            self.hovered_donut_slice = None;
            self.hovered_donut_subslice = None;
            cx.notify();
        }
    }

    pub fn open_node_in_explorer(&mut self, id: NodeId, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let path = tree.full_path(id);
        self.open_path_in_explorer(&path, cx);
    }

    pub fn open_path_in_explorer(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Err(err) = open_in_explorer(path) {
            self.status_message = Some(format!("Failed to open Explorer: {err}"));
            cx.notify();
        }
    }

    pub fn request_delete(&mut self, id: NodeId, cx: &mut Context<Self>) {
        self.request_batch_delete(vec![id], cx);
    }

    pub fn request_batch_delete(&mut self, ids: Vec<NodeId>, cx: &mut Context<Self>) {
        if self.is_deleting {
            return;
        }
        if self.has_active_scans() {
            self.status_message =
                Some("Cannot delete items while a scan is in progress.".to_string());
            cx.notify();
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        let valid_ids: Vec<NodeId> = ids
            .into_iter()
            .filter(|&id| {
                let node = tree.node(id);
                !node.deleted
                    && !matches!(
                        node.safety,
                        SafetyClass::ProtectedSystem | SafetyClass::ReadOnlyApp
                    )
            })
            .collect();

        if valid_ids.is_empty() {
            return;
        }

        self.modal_anim_id = self.modal_anim_id.wrapping_add(1);
        self.delete_modal = Some(DeleteModalState::Confirm { targets: valid_ids });
        cx.notify();
    }

    pub fn dismiss_delete_modal(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.delete_modal,
            Some(DeleteModalState::Deleting { .. } | DeleteModalState::EmptyingRecycleBin { .. })
        ) {
            return;
        }
        if self.delete_modal.take().is_some() {
            cx.notify();
        }
    }

    pub fn request_empty_recycle_bin(&mut self, cx: &mut Context<Self>) {
        if self.is_deleting {
            return;
        }
        if self.has_active_scans() {
            self.status_message =
                Some("Cannot empty Recycle Bin while a scan is in progress.".to_string());
            cx.notify();
            return;
        }
        self.recycle_bin = query_recycle_bin();
        if self.recycle_bin.item_count == 0 && self.recycle_bin.total_bytes == 0 {
            cx.notify();
            return;
        }
        self.modal_anim_id = self.modal_anim_id.wrapping_add(1);
        self.delete_modal = Some(DeleteModalState::ConfirmEmptyRecycleBin {
            item_count: self.recycle_bin.item_count,
            total_bytes: self.recycle_bin.total_bytes,
        });
        cx.notify();
    }

    pub fn confirm_empty_recycle_bin(&mut self, cx: &mut Context<Self>) {
        if self.is_deleting {
            return;
        }
        if self.has_active_scans() {
            self.delete_modal = None;
            self.status_message =
                Some("Cannot empty Recycle Bin while a scan is in progress.".to_string());
            cx.notify();
            return;
        }
        let Some(DeleteModalState::ConfirmEmptyRecycleBin {
            item_count,
            total_bytes,
        }) = self.delete_modal.take()
        else {
            return;
        };

        self.is_deleting = true;
        self.delete_modal = Some(DeleteModalState::EmptyingRecycleBin {
            completed_items: 0,
            total_items: item_count,
            freed_bytes: 0,
            total_bytes,
        });
        self.status_message = Some("Emptying Recycle Bin...".to_string());
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<EmptyBinWorkerEvent>();
        std::thread::spawn(move || {
            let empty_handle = std::thread::spawn(empty_recycle_bin);
            while !empty_handle.is_finished() {
                std::thread::sleep(Duration::from_millis(120));
                let current = query_recycle_bin();
                let completed_items = item_count.saturating_sub(current.item_count);
                let freed_bytes = total_bytes.saturating_sub(current.total_bytes);
                let _ = tx.send(EmptyBinWorkerEvent::Progress {
                    completed_items,
                    freed_bytes,
                });
            }

            let result = empty_handle
                .join()
                .unwrap_or_else(|_| Err("Recycle Bin worker thread panicked".to_string()));
            let refreshed_volumes = list_volumes();
            let refreshed_bin = query_recycle_bin();
            let _ = tx.send(EmptyBinWorkerEvent::Finished {
                result,
                refreshed_volumes,
                refreshed_bin,
            });
        });

        cx.spawn(
            async move |this: WeakEntity<DiscowApp>, cx: &mut AsyncApp| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;

                    let mut should_stop = false;
                    let update_res = this.update(cx, |app, cx| {
                        let mut latest_progress: Option<(u64, u64)> = None;
                        let mut finished: Option<(
                            Result<(), String>,
                            Vec<VolumeInfo>,
                            RecycleBinInfo,
                        )> = None;
                        let mut disconnected = false;

                        loop {
                            match rx.try_recv() {
                                Ok(EmptyBinWorkerEvent::Progress {
                                    completed_items,
                                    freed_bytes,
                                }) => {
                                    latest_progress = Some((completed_items, freed_bytes));
                                }
                                Ok(EmptyBinWorkerEvent::Finished {
                                    result,
                                    refreshed_volumes,
                                    refreshed_bin,
                                }) => {
                                    finished = Some((result, refreshed_volumes, refreshed_bin));
                                    break;
                                }
                                Err(TryRecvError::Empty) => break,
                                Err(TryRecvError::Disconnected) => {
                                    disconnected = true;
                                    break;
                                }
                            }
                        }

                        if let Some((completed_items, freed_bytes)) = latest_progress {
                            app.delete_modal = Some(DeleteModalState::EmptyingRecycleBin {
                                completed_items,
                                total_items: item_count,
                                freed_bytes,
                                total_bytes,
                            });
                            cx.notify();
                        }

                        if let Some((result, refreshed_volumes, refreshed_bin)) = finished {
                            app.is_deleting = false;
                            app.refresh_volumes_preserving_selection(refreshed_volumes);
                            app.recycle_bin = refreshed_bin;

                            match result {
                                Ok(()) => {
                                    let freed_bytes =
                                        total_bytes.saturating_sub(refreshed_bin.total_bytes);
                                    app.delete_modal = Some(DeleteModalState::EmptiedRecycleBin {
                                        freed_bytes,
                                        item_count,
                                        error: None,
                                    });
                                    app.status_message = Some(format!(
                                        "Emptied Recycle Bin ({} freed)",
                                        format_bytes(freed_bytes)
                                    ));
                                }
                                Err(err) => {
                                    app.delete_modal = Some(DeleteModalState::EmptiedRecycleBin {
                                        freed_bytes: 0,
                                        item_count: 0,
                                        error: Some(err),
                                    });
                                    app.status_message =
                                        Some("Failed to empty Recycle Bin".to_string());
                                }
                            }
                            cx.notify();
                            should_stop = true;
                        } else if disconnected {
                            app.is_deleting = false;
                            app.delete_modal = None;
                            app.status_message = Some(
                                "Failed to empty Recycle Bin: worker disconnected".to_string(),
                            );
                            cx.notify();
                            should_stop = true;
                        }
                    });

                    if should_stop || update_res.is_err() {
                        break;
                    }
                }
            },
        )
        .detach();
    }

    pub fn confirm_delete(&mut self, cx: &mut Context<Self>) {
        if self.is_deleting {
            return;
        }
        if self.has_active_scans() {
            self.delete_modal = None;
            self.status_message =
                Some("Cannot delete items while a scan is in progress.".to_string());
            cx.notify();
            return;
        }
        let Some(DeleteModalState::Confirm {
            targets: pending_ids,
        }) = self.delete_modal.take()
        else {
            return;
        };
        let Some(tree) = &self.tree else {
            cx.notify();
            return;
        };

        let mut total_bytes = 0u64;
        let targets: Vec<(NodeId, PathBuf, u64)> = pending_ids
            .into_iter()
            .filter(|&id| {
                let node = tree.node(id);
                !node.deleted
                    && !matches!(
                        node.safety,
                        SafetyClass::ProtectedSystem | SafetyClass::ReadOnlyApp
                    )
            })
            .map(|id| {
                let size = tree.node(id).size;
                total_bytes = total_bytes.saturating_add(size);
                (id, tree.full_path(id), size)
            })
            .collect();

        if targets.is_empty() {
            cx.notify();
            return;
        }

        let total_count = targets.len();
        let first_item = targets
            .first()
            .and_then(|(_, p, _)| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        let generation = self.tree_generation;
        self.is_deleting = true;
        self.delete_modal = Some(DeleteModalState::Deleting {
            completed: 0,
            total_count,
            reclaimed_bytes: 0,
            processed_bytes: 0,
            total_bytes,
            current_item: first_item,
        });
        self.status_message = Some("Moving items to Recycle Bin...".to_string());
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<DeleteWorkerEvent>();
        std::thread::spawn(move || {
            let mut succeeded = Vec::new();
            let mut rejections = Vec::new();
            let mut reclaimed = 0u64;
            let mut processed = 0u64;

            for (idx, (id, path, size)) in targets.into_iter().enumerate() {
                let item_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                let _ = tx.send(DeleteWorkerEvent::Progress {
                    completed: idx,
                    reclaimed_bytes: reclaimed,
                    processed_bytes: processed,
                    current_item: item_name.clone(),
                });

                match trash_path(&path) {
                    Ok(()) => {
                        succeeded.push(id);
                        reclaimed = reclaimed.saturating_add(size);
                    }
                    Err(reason) => rejections.push((path, reason)),
                }
                processed = processed.saturating_add(size);

                let _ = tx.send(DeleteWorkerEvent::Progress {
                    completed: idx + 1,
                    reclaimed_bytes: reclaimed,
                    processed_bytes: processed,
                    current_item: item_name,
                });
            }

            let refreshed_volumes = list_volumes();
            let _ = tx.send(DeleteWorkerEvent::Finished {
                succeeded,
                rejections,
                refreshed_volumes,
            });
        });

        cx.spawn(
            async move |this: WeakEntity<DiscowApp>, cx: &mut AsyncApp| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;

                    let mut should_stop = false;
                    let update_res = this.update(cx, |app, cx| {
                        if app.tree_generation != generation {
                            should_stop = true;
                            return;
                        }

                        let mut latest_progress: Option<(usize, u64, u64, String)> = None;
                        let mut finished: Option<DeleteOutcome> = None;
                        let mut disconnected = false;

                        loop {
                            match rx.try_recv() {
                                Ok(DeleteWorkerEvent::Progress {
                                    completed,
                                    reclaimed_bytes,
                                    processed_bytes,
                                    current_item,
                                }) => {
                                    latest_progress = Some((
                                        completed,
                                        reclaimed_bytes,
                                        processed_bytes,
                                        current_item,
                                    ));
                                }
                                Ok(DeleteWorkerEvent::Finished {
                                    succeeded,
                                    rejections,
                                    refreshed_volumes,
                                }) => {
                                    finished = Some((succeeded, rejections, refreshed_volumes));
                                    break;
                                }
                                Err(TryRecvError::Empty) => break,
                                Err(TryRecvError::Disconnected) => {
                                    disconnected = true;
                                    break;
                                }
                            }
                        }

                        if let Some((completed, reclaimed_bytes, processed_bytes, current_item)) =
                            latest_progress
                        {
                            app.delete_modal = Some(DeleteModalState::Deleting {
                                completed,
                                total_count,
                                reclaimed_bytes,
                                processed_bytes,
                                total_bytes,
                                current_item,
                            });
                            cx.notify();
                        }

                        if let Some((succeeded, rejections, refreshed_volumes)) = finished {
                            app.is_deleting = false;
                            app.refresh_volumes_preserving_selection(refreshed_volumes);
                            app.recycle_bin = query_recycle_bin();

                            let mut total_reclaimed = 0u64;
                            let mut deleted_count = 0usize;

                            if let Some(tree) = &mut app.tree {
                                for id in succeeded {
                                    if let Ok(reclaimed_bytes) = tree.mark_deleted(id) {
                                        total_reclaimed =
                                            total_reclaimed.saturating_add(reclaimed_bytes);
                                        deleted_count += 1;
                                        app.selected_cleanup_targets.remove(&id);
                                        app.explorer_expanded.remove(&id);
                                    }
                                }

                                if deleted_count > 0 {
                                    app.cleanup_targets = collect_cleanup_targets(tree);
                                    let active_target_ids: HashSet<NodeId> =
                                        app.cleanup_targets.iter().map(|t| t.node_id).collect();
                                    app.selected_cleanup_targets
                                        .retain(|id| active_target_ids.contains(id));

                                    if let Some(active_cat) = app.cleanup_category_filter
                                        && !app
                                            .cleanup_targets
                                            .iter()
                                            .any(|t| t.category == active_cat)
                                    {
                                        app.cleanup_category_filter = None;
                                    }

                                    while tree.node(app.current_node).deleted {
                                        if let Some(parent) = tree.node(app.current_node).parent {
                                            app.current_node = parent;
                                        } else {
                                            app.current_node = tree.root();
                                            break;
                                        }
                                    }

                                    app.hovered_donut_slice = None;
                                    app.hovered_donut_subslice = None;
                                }
                            }

                            let has_rejections = !rejections.is_empty();
                            app.delete_modal = Some(DeleteModalState::Completed {
                                deleted_count,
                                reclaimed_bytes: total_reclaimed,
                                rejections,
                            });

                            if deleted_count > 0 {
                                app.status_message = Some(format!(
                                    "Moved {deleted_count} item(s) to Recycle Bin ({} reclaimed)",
                                    format_bytes(total_reclaimed)
                                ));
                            } else if has_rejections {
                                app.status_message =
                                    Some("Recycle Bin rejected deletion".to_string());
                            } else {
                                app.status_message = None;
                            }
                            cx.notify();
                            should_stop = true;
                        } else if disconnected {
                            app.is_deleting = false;
                            app.delete_modal = None;
                            cx.notify();
                            should_stop = true;
                        }
                    });

                    if update_res.is_err() || should_stop {
                        break;
                    }
                }
            },
        )
        .detach();
    }

    pub fn toggle_cleanup_target(&mut self, id: NodeId, cx: &mut Context<Self>) {
        if !self.selected_cleanup_targets.remove(&id) {
            self.selected_cleanup_targets.insert(id);
        }
        cx.notify();
    }

    pub fn toggle_cleanup_filter(&mut self, category: CleanableCategory, cx: &mut Context<Self>) {
        if self.cleanup_category_filter == Some(category) {
            self.cleanup_category_filter = None;
        } else {
            self.cleanup_category_filter = Some(category);
        }
        cx.notify();
    }

    pub fn clear_cleanup_filter(&mut self, cx: &mut Context<Self>) {
        if self.cleanup_category_filter.take().is_some() {
            cx.notify();
        }
    }

    pub fn select_all_cleanup_targets(&mut self, cx: &mut Context<Self>) {
        let filter = self.cleanup_category_filter;
        for target in &self.cleanup_targets {
            if filter.is_none() || filter == Some(target.category) {
                self.selected_cleanup_targets.insert(target.node_id);
            }
        }
        cx.notify();
    }

    pub fn clear_cleanup_selection(&mut self, cx: &mut Context<Self>) {
        let filter = self.cleanup_category_filter;
        let prev_len = self.selected_cleanup_targets.len();
        if let Some(cat) = filter {
            for target in &self.cleanup_targets {
                if target.category == cat {
                    self.selected_cleanup_targets.remove(&target.node_id);
                }
            }
        } else {
            self.selected_cleanup_targets.clear();
        }
        if self.selected_cleanup_targets.len() != prev_len {
            cx.notify();
        }
    }

    pub fn selected_cleanup_bytes(&self) -> u64 {
        self.cleanup_targets
            .iter()
            .filter(|t| self.selected_cleanup_targets.contains(&t.node_id))
            .map(|t| t.size)
            .sum()
    }

    pub fn selected_cleanup_ids(&self) -> Vec<NodeId> {
        self.cleanup_targets
            .iter()
            .filter(|t| self.selected_cleanup_targets.contains(&t.node_id))
            .map(|t| t.node_id)
            .collect()
    }

    pub fn toggle_explorer_expanded(&mut self, id: NodeId, cx: &mut Context<Self>) {
        if !self.explorer_expanded.remove(&id) {
            self.explorer_expanded.insert(id);
        }
        cx.notify();
    }

    pub fn collapse_all_explorer(&mut self, cx: &mut Context<Self>) {
        if !self.explorer_expanded.is_empty() {
            self.explorer_expanded.clear();
            cx.notify();
        }
    }

    pub fn start_scan_drive(&mut self, cx: &mut Context<Self>) {
        let Some(vol) = self.selected_volume_info().cloned() else {
            return;
        };
        self.start_scan(vol.root, vol.is_system_drive, true, cx);
    }

    pub fn start_scan_folder(&mut self, cx: &mut Context<Self>) {
        if self.is_deleting {
            return;
        }
        let volumes = self.volumes.clone();
        cx.spawn(
            async move |this: WeakEntity<DiscowApp>, cx: &mut AsyncApp| {
                let picked = cx
                    .background_executor()
                    .spawn(async { rfd::FileDialog::new().pick_folder() })
                    .await;

                if let Some(path) = picked {
                    let target_vol_idx = volumes.iter().position(|v| path.starts_with(&v.root));
                    let is_system_drive = target_vol_idx
                        .and_then(|idx| volumes.get(idx))
                        .map(|v| v.is_system_drive)
                        .unwrap_or(false);

                    let _ = this.update(cx, |app, cx| {
                        if app.is_deleting {
                            return;
                        }
                        if let Some(idx) = target_vol_idx
                            && idx != app.selected_volume
                            && idx < app.volumes.len()
                        {
                            app.save_active_scan_to_cache();
                            app.selected_volume = idx;
                        }
                        app.start_scan(path, is_system_drive, false, cx);
                    });
                }
            },
        )
        .detach();
    }

    pub fn start_scan(
        &mut self,
        root: PathBuf,
        is_system_drive: bool,
        is_full_drive: bool,
        cx: &mut Context<Self>,
    ) {
        if self.is_deleting {
            return;
        }
        let vol_key = self
            .selected_volume_key()
            .unwrap_or_else(|| "__custom__".to_string());

        if let Some(prev_scan) = self.active_scans.remove(&vol_key) {
            prev_scan.cancel_flag.store(true, Ordering::Relaxed);
        }

        self.scan_cache.remove(&vol_key);
        self.scan_errors.remove(&vol_key);

        self.next_scan_generation = self.next_scan_generation.wrapping_add(1);
        let generation = self.next_scan_generation;
        self.tree_generation = self.tree_generation.wrapping_add(1);

        let cancel = Arc::new(AtomicBool::new(false));
        let initial_progress = ScanProgress {
            current_path: root.clone(),
            ..ScanProgress::default()
        };
        self.active_scans.insert(
            vol_key.clone(),
            ActiveScan {
                generation,
                cancel_flag: cancel.clone(),
                progress: initial_progress,
                is_full_drive,
            },
        );
        self.scan_is_full_drive = is_full_drive;
        self.is_deleting = false;
        self.tree = None;
        self.cleanup_targets.clear();
        self.selected_cleanup_targets.clear();
        self.cleanup_category_filter = None;
        self.explorer_expanded.clear();
        self.current_node = NodeId(0);
        self.last_progress = None;
        self.hovered_donut_slice = None;
        self.hovered_donut_subslice = None;
        self.delete_modal = None;
        self.status_message = Some(format!("Scanning {}...", root.display()));
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<ScanEvent>();
        std::thread::spawn(move || {
            WinParallelScanner.scan(
                root,
                is_system_drive,
                cancel,
                Box::new(move |event| {
                    let _ = tx.send(event);
                }),
            );
        });

        cx.spawn(
            async move |this: WeakEntity<DiscowApp>, cx: &mut AsyncApp| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;

                    let mut should_stop = false;
                    let update_res = this.update(cx, |app, cx| {
                        let is_current_generation = app
                            .active_scans
                            .get(&vol_key)
                            .is_some_and(|scan| scan.generation == generation);
                        if !is_current_generation {
                            should_stop = true;
                            return;
                        }

                        let mut latest_progress: Option<ScanProgress> = None;
                        let mut terminal_event: Option<ScanEvent> = None;
                        let mut disconnected = false;

                        loop {
                            match rx.try_recv() {
                                Ok(ScanEvent::Progress(p)) => {
                                    latest_progress = Some(p);
                                }
                                Ok(
                                    ev @ (ScanEvent::Finished(_)
                                    | ScanEvent::Cancelled
                                    | ScanEvent::Error(_)),
                                ) => {
                                    terminal_event = Some(ev);
                                    break;
                                }
                                Err(TryRecvError::Empty) => break,
                                Err(TryRecvError::Disconnected) => {
                                    disconnected = true;
                                    break;
                                }
                            }
                        }

                        let is_selected =
                            app.selected_volume_key().as_deref() == Some(vol_key.as_str());

                        if let Some(progress) = latest_progress {
                            if let Some(scan) = app.active_scans.get_mut(&vol_key) {
                                scan.progress = progress.clone();
                            }
                            if is_selected {
                                app.last_progress = Some(progress);
                                cx.notify();
                            }
                        }

                        if let Some(event) = terminal_event {
                            let finished_scan = app.active_scans.remove(&vol_key);
                            let last_progress = finished_scan.as_ref().map(|s| s.progress.clone());
                            let finished_is_full_drive =
                                finished_scan.as_ref().is_some_and(|s| s.is_full_drive);

                            match event {
                                ScanEvent::Finished(tree) => {
                                    let cleanup_targets = collect_cleanup_targets(&tree);
                                    let selected_cleanup_targets: HashSet<NodeId> = cleanup_targets
                                        .iter()
                                        .filter(|t| {
                                            matches!(
                                                t.category,
                                                CleanableCategory::WindowsTemp
                                                    | CleanableCategory::PackageCaches
                                                    | CleanableCategory::AppCaches
                                            )
                                        })
                                        .map(|t| t.node_id)
                                        .collect();

                                    app.refresh_volumes_preserving_selection(list_volumes());
                                    app.recycle_bin = query_recycle_bin();

                                    if app.selected_volume_key().as_deref()
                                        == Some(vol_key.as_str())
                                    {
                                        app.cleanup_targets = cleanup_targets;
                                        app.selected_cleanup_targets = selected_cleanup_targets;
                                        app.cleanup_category_filter = None;
                                        app.explorer_expanded.clear();
                                        app.tree = Some(tree);
                                        app.scan_is_full_drive = finished_is_full_drive;
                                        app.current_node = NodeId(0);
                                        app.last_progress = last_progress;
                                        app.results_anim_id = app.results_anim_id.wrapping_add(1);
                                        app.status_message = None;
                                    } else {
                                        app.scan_cache.insert(
                                            vol_key.clone(),
                                            CachedVolumeScan {
                                                tree,
                                                scan_is_full_drive: finished_is_full_drive,
                                                current_node: NodeId(0),
                                                cleanup_targets,
                                                selected_cleanup_targets,
                                                cleanup_category_filter: None,
                                                explorer_expanded: HashSet::new(),
                                                last_progress,
                                            },
                                        );
                                    }
                                }
                                ScanEvent::Cancelled => {
                                    if is_selected {
                                        app.status_message = Some("Scan cancelled".to_string());
                                    }
                                }
                                ScanEvent::Error(err) => {
                                    app.scan_errors.insert(vol_key.clone(), err);
                                    if is_selected {
                                        app.status_message = None;
                                    }
                                }
                                ScanEvent::Progress(_) => {}
                            }
                            cx.notify();
                            should_stop = true;
                        } else if disconnected {
                            app.active_scans.remove(&vol_key);
                            cx.notify();
                            should_stop = true;
                        }
                    });

                    if update_res.is_err() || should_stop {
                        break;
                    }
                }
            },
        )
        .detach();
    }

    pub fn cancel_scan(&mut self, cx: &mut Context<Self>) {
        if let Some(key) = self.selected_volume_key()
            && let Some(scan) = self.active_scans.get(&key)
        {
            scan.cancel_flag.store(true, Ordering::Relaxed);
            self.status_message = Some("Cancelling scan...".to_string());
            cx.notify();
        }
    }
}
