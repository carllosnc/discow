use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use discow_core::{
    CapacitySegments, CleanupTarget, DiskScanner, NodeId, SafetyClass, ScanEvent, ScanProgress,
    SizeTree, VolumeInfo, collect_cleanup_targets,
};
use discow_win::{WinParallelScanner, list_volumes, open_in_explorer};
use gpui::{AsyncApp, Bounds, Context, Pixels, WeakEntity};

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

pub struct DiscowApp {
    pub volumes: Vec<VolumeInfo>,
    pub selected_volume: usize,
    pub tree: Option<SizeTree>,
    pub scan_is_full_drive: bool,
    pub current_node: NodeId,
    pub active_tab: ActiveTab,
    pub chart_mode: ChartMode,
    pub scan_state: ScanState,
    pub cancel_flag: Option<Arc<AtomicBool>>,
    pub cleanup_targets: Vec<CleanupTarget>,
    pub status_message: Option<String>,
    pub last_progress: Option<ScanProgress>,
    pub hovered_donut_slice: Option<usize>,
    pub hovered_donut_subslice: Option<(usize, usize)>,
    pub pending_delete: Option<NodeId>,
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
            cancel_flag: None,
            cleanup_targets: Vec::new(),
            status_message: None,
            last_progress: None,
            hovered_donut_slice: None,
            hovered_donut_subslice: None,
            pending_delete: None,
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

    pub fn reclaimable_bytes(&self) -> u64 {
        self.cleanup_targets.iter().map(|t| t.size).sum()
    }

    pub fn volume_segments(&self, index: usize) -> Option<CapacitySegments> {
        let vol = self.volumes.get(index)?;
        if index == self.selected_volume
            && self.scan_is_full_drive
            && let Some(tree) = &self.tree
        {
            let manageable = tree.node(tree.root()).size;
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
        self.scan_state = ScanState::Idle;
        self.last_progress = None;
        self.status_message = None;
        self.hovered_donut_slice = None;
        self.hovered_donut_subslice = None;
        self.pending_delete = None;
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
        if let Err(err) = open_in_explorer(&path) {
            self.status_message = Some(format!("Failed to open Explorer: {err}"));
            cx.notify();
        }
    }

    pub fn request_delete(&mut self, id: NodeId, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let node = tree.node(id);
        if node.deleted
            || matches!(
                node.safety,
                SafetyClass::ProtectedSystem | SafetyClass::ReadOnlyApp
            )
        {
            return;
        }
        self.pending_delete = Some(id);
        self.status_message = Some(format!("Delete requested: {}", node.name));
        cx.notify();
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
        self.tree = None;
        self.cleanup_targets.clear();
        self.current_node = NodeId(0);
        self.last_progress = None;
        self.hovered_donut_slice = None;
        self.hovered_donut_subslice = None;
        self.pending_delete = None;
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
