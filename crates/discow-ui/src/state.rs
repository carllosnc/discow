use std::cell::Cell;
use std::collections::HashSet;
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
use discow_win::{WinParallelScanner, list_volumes, open_in_explorer, trash_path};
use gpui::{AsyncApp, Bounds, Context, Pixels, UniformListScrollHandle, WeakEntity};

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
pub struct PendingDelete {
    pub targets: Vec<NodeId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteWarning {
    pub rejections: Vec<(PathBuf, String)>,
}

pub struct DiscowApp {
    pub volumes: Vec<VolumeInfo>,
    pub selected_volume: usize,
    pub tree: Option<SizeTree>,
    pub scan_is_full_drive: bool,
    pub current_node: NodeId,
    pub active_tab: ActiveTab,
    pub chart_mode: ChartMode,
    pub scan_state: ScanState,
    pub is_deleting: bool,
    pub cancel_flag: Option<Arc<AtomicBool>>,
    pub cleanup_targets: Vec<CleanupTarget>,
    pub selected_cleanup_targets: HashSet<NodeId>,
    pub explorer_expanded: HashSet<NodeId>,
    pub explorer_scroll_handle: UniformListScrollHandle,
    pub cleanup_scroll_handle: UniformListScrollHandle,
    pub status_message: Option<String>,
    pub last_progress: Option<ScanProgress>,
    pub hovered_donut_slice: Option<usize>,
    pub hovered_donut_subslice: Option<(usize, usize)>,
    pub pending_delete: Option<PendingDelete>,
    pub delete_warning: Option<DeleteWarning>,
    pub donut_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    scan_generation: u64,
}

impl DiscowApp {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        let volumes = list_volumes();
        let selected_volume = volumes
            .iter()
            .position(|v| v.is_system_drive)
            .unwrap_or(0);

        Self {
            volumes,
            selected_volume,
            tree: None,
            scan_is_full_drive: false,
            current_node: NodeId(0),
            active_tab: ActiveTab::Overview,
            chart_mode: ChartMode::Donut,
            scan_state: ScanState::Idle,
            is_deleting: false,
            cancel_flag: None,
            cleanup_targets: Vec::new(),
            selected_cleanup_targets: HashSet::new(),
            explorer_expanded: HashSet::new(),
            explorer_scroll_handle: UniformListScrollHandle::new(),
            cleanup_scroll_handle: UniformListScrollHandle::new(),
            status_message: None,
            last_progress: None,
            hovered_donut_slice: None,
            hovered_donut_subslice: None,
            pending_delete: None,
            delete_warning: None,
            donut_bounds: Rc::new(Cell::new(None)),
            scan_generation: 0,
        }
    }

    pub fn is_scanning(&self) -> bool {
        matches!(self.scan_state, ScanState::Scanning(_))
    }

    pub fn selected_volume_info(&self) -> Option<&VolumeInfo> {
        self.volumes.get(self.selected_volume)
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
        if index == self.selected_volume
            && self.scan_is_full_drive
            && let Some(tree) = &self.tree
        {
            let manageable = tree.manageable_bytes();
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
        if index >= self.volumes.len() || index == self.selected_volume {
            return;
        }
        if let Some(flag) = self.cancel_flag.take() {
            flag.store(true, Ordering::Relaxed);
        }
        self.scan_generation = self.scan_generation.wrapping_add(1);
        self.selected_volume = index;
        self.tree = None;
        self.scan_is_full_drive = false;
        self.current_node = NodeId(0);
        self.cleanup_targets.clear();
        self.selected_cleanup_targets.clear();
        self.explorer_expanded.clear();
        self.scan_state = ScanState::Idle;
        self.is_deleting = false;
        self.last_progress = None;
        self.status_message = None;
        self.hovered_donut_slice = None;
        self.hovered_donut_subslice = None;
        self.pending_delete = None;
        self.delete_warning = None;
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

        self.pending_delete = Some(PendingDelete { targets: valid_ids });
        cx.notify();
    }

    pub fn cancel_delete(&mut self, cx: &mut Context<Self>) {
        if self.pending_delete.take().is_some() {
            cx.notify();
        }
    }

    pub fn dismiss_delete_warning(&mut self, cx: &mut Context<Self>) {
        if self.delete_warning.take().is_some() {
            cx.notify();
        }
    }

    pub fn confirm_delete(&mut self, cx: &mut Context<Self>) {
        if self.is_deleting {
            return;
        }
        let Some(pending) = self.pending_delete.take() else {
            return;
        };
        let Some(tree) = &self.tree else {
            cx.notify();
            return;
        };

        let targets: Vec<(NodeId, PathBuf)> = pending
            .targets
            .into_iter()
            .filter(|&id| {
                let node = tree.node(id);
                !node.deleted
                    && !matches!(
                        node.safety,
                        SafetyClass::ProtectedSystem | SafetyClass::ReadOnlyApp
                    )
            })
            .map(|id| (id, tree.full_path(id)))
            .collect();

        if targets.is_empty() {
            cx.notify();
            return;
        }

        let generation = self.scan_generation;
        self.is_deleting = true;
        self.status_message = Some("Moving items to Recycle Bin...".to_string());
        cx.notify();

        cx.spawn(async move |this: WeakEntity<DiscowApp>, cx: &mut AsyncApp| {
            let (succeeded, rejections, refreshed_volumes) = cx
                .background_executor()
                .spawn(async move {
                    let mut succeeded = Vec::new();
                    let mut rejections = Vec::new();
                    for (id, path) in targets {
                        match trash_path(&path) {
                            Ok(()) => succeeded.push(id),
                            Err(reason) => rejections.push((path, reason)),
                        }
                    }
                    let volumes = list_volumes();
                    (succeeded, rejections, volumes)
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                if app.scan_generation != generation {
                    return;
                }
                app.is_deleting = false;
                app.refresh_volumes_preserving_selection(refreshed_volumes);

                let mut total_reclaimed = 0u64;
                let mut deleted_count = 0usize;

                if let Some(tree) = &mut app.tree {
                    for id in succeeded {
                        if let Ok(reclaimed_bytes) = tree.mark_deleted(id) {
                            total_reclaimed = total_reclaimed.saturating_add(reclaimed_bytes);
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

                app.delete_warning = if rejections.is_empty() {
                    None
                } else {
                    Some(DeleteWarning { rejections })
                };

                if deleted_count > 0 {
                    app.status_message = Some(format!(
                        "Moved {deleted_count} item(s) to Recycle Bin ({} reclaimed)",
                        format_bytes(total_reclaimed)
                    ));
                } else if app.delete_warning.is_some() {
                    app.status_message = Some("Recycle Bin rejected deletion".to_string());
                } else {
                    app.status_message = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_cleanup_target(&mut self, id: NodeId, cx: &mut Context<Self>) {
        if !self.selected_cleanup_targets.remove(&id) {
            self.selected_cleanup_targets.insert(id);
        }
        cx.notify();
    }

    pub fn select_all_cleanup_targets(&mut self, cx: &mut Context<Self>) {
        self.selected_cleanup_targets = self.cleanup_targets.iter().map(|t| t.node_id).collect();
        cx.notify();
    }

    pub fn clear_cleanup_selection(&mut self, cx: &mut Context<Self>) {
        if !self.selected_cleanup_targets.is_empty() {
            self.selected_cleanup_targets.clear();
            cx.notify();
        }
    }

    pub fn toggle_cleanup_category(&mut self, category: CleanableCategory, cx: &mut Context<Self>) {
        let cat_ids: Vec<NodeId> = self
            .cleanup_targets
            .iter()
            .filter(|t| t.category == category)
            .map(|t| t.node_id)
            .collect();
        if cat_ids.is_empty() {
            return;
        }
        let all_selected = cat_ids
            .iter()
            .all(|id| self.selected_cleanup_targets.contains(id));
        if all_selected {
            for id in cat_ids {
                self.selected_cleanup_targets.remove(&id);
            }
        } else {
            for id in cat_ids {
                self.selected_cleanup_targets.insert(id);
            }
        }
        cx.notify();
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
        let volumes = self.volumes.clone();
        cx.spawn(async move |this: WeakEntity<DiscowApp>, cx: &mut AsyncApp| {
            let picked = cx
                .background_executor()
                .spawn(async { rfd::FileDialog::new().pick_folder() })
                .await;

            if let Some(path) = picked {
                let is_system_drive = volumes
                    .iter()
                    .find(|v| path.starts_with(&v.root))
                    .map(|v| v.is_system_drive)
                    .unwrap_or(false);

                let _ = this.update(cx, |app, cx| {
                    app.start_scan(path, is_system_drive, false, cx);
                });
            }
        })
        .detach();
    }

    pub fn start_scan(
        &mut self,
        root: PathBuf,
        is_system_drive: bool,
        is_full_drive: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(prev_flag) = self.cancel_flag.take() {
            prev_flag.store(true, Ordering::Relaxed);
        }

        self.scan_generation = self.scan_generation.wrapping_add(1);
        let generation = self.scan_generation;

        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel_flag = Some(cancel.clone());
        self.scan_state = ScanState::Scanning(ScanProgress {
            current_path: root.clone(),
            ..ScanProgress::default()
        });
        self.scan_is_full_drive = is_full_drive;
        self.is_deleting = false;
        self.tree = None;
        self.cleanup_targets.clear();
        self.selected_cleanup_targets.clear();
        self.explorer_expanded.clear();
        self.current_node = NodeId(0);
        self.last_progress = None;
        self.hovered_donut_slice = None;
        self.hovered_donut_subslice = None;
        self.pending_delete = None;
        self.delete_warning = None;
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

        cx.spawn(async move |this: WeakEntity<DiscowApp>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;

                let mut should_stop = false;
                let update_res = this.update(cx, |app, cx| {
                    if app.scan_generation != generation {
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
                            Ok(ev @ (ScanEvent::Finished(_) | ScanEvent::Cancelled | ScanEvent::Error(_))) => {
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

                    if let Some(progress) = latest_progress {
                        app.last_progress = Some(progress.clone());
                        app.scan_state = ScanState::Scanning(progress);
                        cx.notify();
                    }

                    if let Some(event) = terminal_event {
                        match event {
                            ScanEvent::Finished(tree) => {
                                app.cleanup_targets = collect_cleanup_targets(&tree);
                                app.tree = Some(tree);
                                app.current_node = NodeId(0);
                                app.scan_state = ScanState::Idle;
                                app.cancel_flag = None;
                                app.status_message = None;
                                app.refresh_volumes_preserving_selection(list_volumes());
                            }
                            ScanEvent::Cancelled => {
                                app.scan_state = ScanState::Idle;
                                app.cancel_flag = None;
                                app.status_message = Some("Scan cancelled".to_string());
                            }
                            ScanEvent::Error(err) => {
                                app.scan_state = ScanState::Error(err);
                                app.cancel_flag = None;
                                app.status_message = None;
                            }
                            ScanEvent::Progress(_) => {}
                        }
                        cx.notify();
                        should_stop = true;
                    } else if disconnected {
                        app.scan_state = ScanState::Idle;
                        app.cancel_flag = None;
                        cx.notify();
                        should_stop = true;
                    }
                });

                if update_res.is_err() || should_stop {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn cancel_scan(&mut self, cx: &mut Context<Self>) {
        if let Some(flag) = &self.cancel_flag {
            flag.store(true, Ordering::Relaxed);
            self.status_message = Some("Cancelling scan...".to_string());
            cx.notify();
        }
    }
}
