use std::fmt;
use std::path::PathBuf;

use crate::safety::SafetyClass;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    File,
    Directory,
    ReparsePoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteGuardError {
    ProtectedNode,
    ReadOnlyNode,
    AlreadyDeleted,
    InvalidNode,
}

impl fmt::Display for DeleteGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProtectedNode => write!(f, "cannot delete a protected system node"),
            Self::ReadOnlyNode => write!(f, "cannot delete a read-only application node"),
            Self::AlreadyDeleted => write!(f, "node has already been deleted"),
            Self::InvalidNode => write!(f, "invalid node id"),
        }
    }
}

impl std::error::Error for DeleteGuardError {}

#[derive(Debug, Clone)]
pub struct FileNode {
    pub id: NodeId,
    pub parent: Option<NodeId>,
    pub name: String,
    pub kind: NodeKind,
    pub safety: SafetyClass,
    pub size: u64,
    pub file_count: u64,
    pub deleted: bool,
    pub children: Vec<NodeId>,
}

#[derive(Debug, Clone)]
pub struct SizeTree {
    root_path: PathBuf,
    nodes: Vec<FileNode>,
}

impl SizeTree {
    pub fn new(root_name: String, root_path: PathBuf) -> Self {
        let root = FileNode {
            id: NodeId(0),
            parent: None,
            name: root_name,
            kind: NodeKind::Directory,
            safety: SafetyClass::UserManageable,
            size: 0,
            file_count: 0,
            deleted: false,
            children: Vec::new(),
        };
        Self {
            root_path,
            nodes: vec![root],
        }
    }

    pub fn root(&self) -> NodeId {
        NodeId(0)
    }

    pub fn node(&self, id: NodeId) -> &FileNode {
        &self.nodes[id.0 as usize]
    }

    fn get_node(&self, id: NodeId) -> Option<&FileNode> {
        self.nodes.get(id.0 as usize)
    }

    pub fn add_child(
        &mut self,
        parent: NodeId,
        name: String,
        kind: NodeKind,
        safety: SafetyClass,
        size: u64,
    ) -> NodeId {
        let parent_idx = parent.0 as usize;
        assert!(parent_idx < self.nodes.len(), "invalid parent NodeId");

        let id =
            NodeId(u32::try_from(self.nodes.len()).expect("SizeTree node count exceeded u32::MAX"));
        let (node_size, file_count) = match kind {
            NodeKind::File => (size, 1),
            NodeKind::Directory | NodeKind::ReparsePoint => (0, 0),
        };

        self.nodes.push(FileNode {
            id,
            parent: Some(parent),
            name,
            kind,
            safety,
            size: node_size,
            file_count,
            deleted: false,
            children: Vec::new(),
        });
        self.nodes[parent_idx].children.push(id);
        id
    }

    pub fn finalize_aggregates(&mut self) {
        let mut stack = vec![(0usize, false)];
        while let Some((idx, visited)) = stack.pop() {
            if self.nodes[idx].deleted {
                continue;
            }
            if visited {
                if self.nodes[idx].kind == NodeKind::File {
                    self.nodes[idx].file_count = 1;
                    continue;
                }
                let mut total_size = 0u64;
                let mut total_files = 0u64;
                for &child_id in &self.nodes[idx].children {
                    let child = &self.nodes[child_id.0 as usize];
                    if !child.deleted {
                        total_size = total_size.saturating_add(child.size);
                        total_files = total_files.saturating_add(child.file_count);
                    }
                }
                self.nodes[idx].size = total_size;
                self.nodes[idx].file_count = total_files;
            } else {
                stack.push((idx, true));
                for &child_id in &self.nodes[idx].children {
                    stack.push((child_id.0 as usize, false));
                }
            }
        }
    }

    pub fn top_children(&self, parent: NodeId, limit: usize) -> Vec<NodeId> {
        if limit == 0 {
            return Vec::new();
        }
        let Some(parent_node) = self.get_node(parent) else {
            return Vec::new();
        };

        let mut visible: Vec<NodeId> = parent_node
            .children
            .iter()
            .copied()
            .filter(|&child_id| {
                let child = self.node(child_id);
                !child.deleted && child.safety != SafetyClass::ProtectedSystem
            })
            .collect();

        visible.sort_by(|&a, &b| self.cmp_desc_by_size(a, b));
        visible.truncate(limit);
        visible
    }

    pub fn top_files_recursive(&self, scope: NodeId, limit: usize) -> Vec<NodeId> {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;

        if limit == 0 {
            return Vec::new();
        }

        // Keep the top `limit` files by (size desc, NodeId asc).
        // `BinaryHeap` is a max-heap, so `(Reverse(size), id.0)` puts the worst kept
        // candidate (smallest size, or largest NodeId on ties) at `.peek()`.
        let mut heap: BinaryHeap<(Reverse<u64>, u32)> = BinaryHeap::with_capacity(limit);
        let mut stack = vec![scope];
        while let Some(id) = stack.pop() {
            let Some(node) = self.get_node(id) else {
                continue;
            };
            if node.deleted || node.safety == SafetyClass::ProtectedSystem {
                continue;
            }
            match node.kind {
                NodeKind::File => {
                    let candidate = (Reverse(node.size), id.0);
                    if heap.len() < limit {
                        heap.push(candidate);
                    } else if let Some(&worst) = heap.peek()
                        && candidate < worst
                    {
                        heap.pop();
                        heap.push(candidate);
                    }
                }
                NodeKind::Directory => stack.extend(node.children.iter().copied()),
                NodeKind::ReparsePoint => {}
            }
        }

        heap.into_sorted_vec()
            .into_iter()
            .map(|(_, raw_id)| NodeId(raw_id))
            .collect()
    }

    pub fn mark_deleted(&mut self, id: NodeId) -> Result<u64, DeleteGuardError> {
        let idx = id.0 as usize;
        let Some(target) = self.nodes.get(idx) else {
            return Err(DeleteGuardError::InvalidNode);
        };
        if target.deleted {
            return Err(DeleteGuardError::AlreadyDeleted);
        }
        match target.safety {
            SafetyClass::ProtectedSystem => return Err(DeleteGuardError::ProtectedNode),
            SafetyClass::ReadOnlyApp => return Err(DeleteGuardError::ReadOnlyNode),
            SafetyClass::UserManageable | SafetyClass::CleanableTarget => {}
        }

        let freed_bytes = target.size;
        let freed_files = target.file_count;
        let mut parent = target.parent;

        let mut stack = vec![idx];
        while let Some(cur) = stack.pop() {
            if self.nodes[cur].deleted {
                continue;
            }
            self.nodes[cur].deleted = true;
            for &child_id in &self.nodes[cur].children {
                stack.push(child_id.0 as usize);
            }
        }

        while let Some(p_id) = parent {
            let p_node = &mut self.nodes[p_id.0 as usize];
            p_node.size = p_node.size.saturating_sub(freed_bytes);
            p_node.file_count = p_node.file_count.saturating_sub(freed_files);
            parent = p_node.parent;
        }

        Ok(freed_bytes)
    }

    pub fn full_path(&self, id: NodeId) -> PathBuf {
        let mut segments = Vec::new();
        let mut current = self.node(id);
        while let Some(parent_id) = current.parent {
            segments.push(current.name.as_str());
            current = self.node(parent_id);
        }

        let mut path = self.root_path.clone();
        for segment in segments.into_iter().rev() {
            path.push(segment);
        }
        path
    }

    pub fn manageable_bytes(&self) -> u64 {
        self.nodes[0]
            .children
            .iter()
            .map(|&child_id| self.node(child_id))
            .filter(|child| !child.deleted && child.safety != SafetyClass::ProtectedSystem)
            .map(|child| child.size)
            .sum()
    }

    pub fn manageable_file_count(&self) -> u64 {
        self.nodes[0]
            .children
            .iter()
            .map(|&child_id| self.node(child_id))
            .filter(|child| !child.deleted && child.safety != SafetyClass::ProtectedSystem)
            .map(|child| child.file_count)
            .sum()
    }

    fn cmp_desc_by_size(&self, a: NodeId, b: NodeId) -> std::cmp::Ordering {
        let na = self.node(a);
        let nb = self.node(b);
        nb.size.cmp(&na.size).then_with(|| a.0.cmp(&b.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_nodes_aggregates_sizes_and_counts() {
        let mut tree = SizeTree::new("C:\\".to_string(), PathBuf::from("C:\\"));
        let root = tree.root();

        let users = tree.add_child(
            root,
            "Users".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let downloads = tree.add_child(
            users,
            "Downloads".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let iso = tree.add_child(
            downloads,
            "ubuntu.iso".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            4_000,
        );
        let notes = tree.add_child(
            users,
            "notes.txt".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            500,
        );
        let symlink = tree.add_child(
            users,
            "All Users".to_string(),
            NodeKind::ReparsePoint,
            SafetyClass::UserManageable,
            0,
        );

        tree.finalize_aggregates();

        assert_eq!(tree.node(iso).file_count, 1);
        assert_eq!(tree.node(iso).size, 4_000);
        assert_eq!(tree.node(notes).file_count, 1);
        assert_eq!(tree.node(symlink).file_count, 0);
        assert_eq!(tree.node(symlink).size, 0);
        assert_eq!(tree.node(downloads).size, 4_000);
        assert_eq!(tree.node(downloads).file_count, 1);
        assert_eq!(tree.node(users).size, 4_500);
        assert_eq!(tree.node(users).file_count, 2);
        assert_eq!(tree.node(root).size, 4_500);
        assert_eq!(tree.node(root).file_count, 2);
    }

    #[test]
    fn test_top_children_excludes_protected_and_deleted() {
        let mut tree = SizeTree::new("C:\\".to_string(), PathBuf::from("C:\\"));
        let root = tree.root();

        let windows = tree.add_child(
            root,
            "Windows".to_string(),
            NodeKind::Directory,
            SafetyClass::ProtectedSystem,
            0,
        );
        let _sys_file = tree.add_child(
            windows,
            "ntoskrnl.exe".to_string(),
            NodeKind::File,
            SafetyClass::ProtectedSystem,
            50_000,
        );

        let program_files = tree.add_child(
            root,
            "Program Files".to_string(),
            NodeKind::Directory,
            SafetyClass::ReadOnlyApp,
            0,
        );
        let _app = tree.add_child(
            program_files,
            "app.bin".to_string(),
            NodeKind::File,
            SafetyClass::ReadOnlyApp,
            2_000,
        );

        let users = tree.add_child(
            root,
            "Users".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let _doc = tree.add_child(
            users,
            "doc.pdf".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            3_000,
        );

        let temp = tree.add_child(
            root,
            "Temp".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        let _cache = tree.add_child(
            temp,
            "cache.tmp".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            4_000,
        );

        tree.finalize_aggregates();

        let top = tree.top_children(root, 10);
        assert_eq!(top, vec![temp, users, program_files]);
        assert!(!top.contains(&windows));

        let top_limited = tree.top_children(root, 2);
        assert_eq!(top_limited, vec![temp, users]);

        tree.mark_deleted(temp).unwrap();
        let top_after_delete = tree.top_children(root, 10);
        assert_eq!(top_after_delete, vec![users, program_files]);
    }

    #[test]
    fn test_mark_deleted_tombstones_and_subtracts_bottom_up() {
        let mut tree = SizeTree::new("C:\\".to_string(), PathBuf::from("C:\\"));
        let root = tree.root();

        let users = tree.add_child(
            root,
            "Users".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let cache_dir = tree.add_child(
            users,
            "Cache".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        let f1 = tree.add_child(
            cache_dir,
            "a.bin".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            1_000,
        );
        let f2 = tree.add_child(
            cache_dir,
            "b.bin".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            2_500,
        );
        let keep = tree.add_child(
            users,
            "keep.txt".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            500,
        );

        tree.finalize_aggregates();
        assert_eq!(tree.node(root).size, 4_000);
        assert_eq!(tree.node(root).file_count, 3);

        let freed = tree.mark_deleted(cache_dir).unwrap();
        assert_eq!(freed, 3_500);
        assert!(tree.node(cache_dir).deleted);
        assert!(tree.node(f1).deleted);
        assert!(tree.node(f2).deleted);
        assert!(!tree.node(keep).deleted);

        assert_eq!(tree.node(users).size, 500);
        assert_eq!(tree.node(users).file_count, 1);
        assert_eq!(tree.node(root).size, 500);
        assert_eq!(tree.node(root).file_count, 1);

        assert_eq!(
            tree.mark_deleted(cache_dir),
            Err(DeleteGuardError::AlreadyDeleted)
        );
        assert_eq!(tree.mark_deleted(f1), Err(DeleteGuardError::AlreadyDeleted));
        assert_eq!(
            tree.mark_deleted(NodeId(999)),
            Err(DeleteGuardError::InvalidNode)
        );

        let files = tree.top_files_recursive(root, 10);
        assert_eq!(files, vec![keep]);
    }

    #[test]
    fn test_mark_deleted_refuses_protected_and_readonly() {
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
            tree.mark_deleted(windows),
            Err(DeleteGuardError::ProtectedNode)
        );
        assert_eq!(
            tree.mark_deleted(program_files),
            Err(DeleteGuardError::ReadOnlyNode)
        );
        assert!(!tree.node(windows).deleted);
        assert!(!tree.node(program_files).deleted);
    }

    #[test]
    fn test_top_files_recursive_full_path_and_manageable_bytes() {
        let mut tree = SizeTree::new("D:\\".to_string(), PathBuf::from("D:\\"));
        let root = tree.root();

        let windows = tree.add_child(
            root,
            "Windows".to_string(),
            NodeKind::Directory,
            SafetyClass::ProtectedSystem,
            0,
        );
        let _sys = tree.add_child(
            windows,
            "huge.sys".to_string(),
            NodeKind::File,
            SafetyClass::ProtectedSystem,
            99_999,
        );

        let apps = tree.add_child(
            root,
            "Program Files".to_string(),
            NodeKind::Directory,
            SafetyClass::ReadOnlyApp,
            0,
        );
        let app_dll = tree.add_child(
            apps,
            "app.dll".to_string(),
            NodeKind::File,
            SafetyClass::ReadOnlyApp,
            1_200,
        );

        let users = tree.add_child(
            root,
            "Users".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let alice = tree.add_child(
            users,
            "Alice".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let video = tree.add_child(
            alice,
            "clip.mp4".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            5_000,
        );
        let pic = tree.add_child(
            alice,
            "photo.png".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            800,
        );

        tree.finalize_aggregates();

        assert_eq!(tree.manageable_bytes(), 7_000);
        assert_eq!(tree.manageable_file_count(), 3);
        assert_eq!(tree.top_files_recursive(root, 2), vec![video, app_dll]);
        assert_eq!(tree.top_files_recursive(root, 0), Vec::<NodeId>::new());
        assert_eq!(tree.full_path(root), PathBuf::from("D:\\"));
        assert_eq!(
            tree.full_path(video),
            PathBuf::from("D:\\")
                .join("Users")
                .join("Alice")
                .join("clip.mp4")
        );
        assert_eq!(pic, tree.top_files_recursive(alice, 5)[1]);
    }

    #[test]
    fn test_top_files_recursive_tie_breaking_bounded_heap() {
        let mut tree = SizeTree::new("C:\\".to_string(), PathBuf::from("C:\\"));
        let root = tree.root();

        let f1 = tree.add_child(
            root,
            "f1.bin".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            100,
        );
        let f2 = tree.add_child(
            root,
            "f2.bin".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            200,
        );
        let f3 = tree.add_child(
            root,
            "f3.bin".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            200,
        );
        let f4 = tree.add_child(
            root,
            "f4.bin".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            200,
        );
        let _f5 = tree.add_child(
            root,
            "f5.bin".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            50,
        );

        tree.finalize_aggregates();

        // Limit 2 with three 200-byte ties: earliest NodeIds (f2, f3) must win.
        assert_eq!(tree.top_files_recursive(root, 2), vec![f2, f3]);
        // Limit 4 includes f4 and f1.
        assert_eq!(tree.top_files_recursive(root, 4), vec![f2, f3, f4, f1]);
    }
}
