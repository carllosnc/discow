use std::path::{Path, PathBuf};

use crate::safety::{SafetyClass, normalize_windows_segments};
use crate::tree::{NodeId, NodeKind, SizeTree};

/// High-level grouping for reclaimable cleanup targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CleanableCategory {
    BuildArtifacts,
    WindowsTemp,
    PackageCaches,
    Other,
}

/// A reclaimable directory or file discovered in a [`SizeTree`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupTarget {
    pub node_id: NodeId,
    pub path: PathBuf,
    pub category: CleanableCategory,
    pub size: u64,
}

/// Heuristic ruleset for categorizing and collecting reclaimable cleanup targets.
#[derive(Debug, Clone, Copy, Default)]
pub struct CleanupRuleSet;

const BUILD_ARTIFACT_DIRS: &[&str] = &[
    "target",
    "node_modules",
    ".venv",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".parcel-cache",
    ".turbo",
    ".next",
    ".nuxt",
];

const MULTI_SEGMENT_RULES: &[(&[&str], CleanableCategory)] = &[
    (
        &["appdata", "local", "temp"],
        CleanableCategory::WindowsTemp,
    ),
    (
        &["appdata", "local", "crashdumps"],
        CleanableCategory::WindowsTemp,
    ),
    (
        &["appdata", "local", "npm-cache"],
        CleanableCategory::PackageCaches,
    ),
    (
        &["appdata", "local", "pip", "cache"],
        CleanableCategory::PackageCaches,
    ),
    (
        &["appdata", "local", "yarn", "cache"],
        CleanableCategory::PackageCaches,
    ),
    (
        &["appdata", "local", "pnpm", "store"],
        CleanableCategory::PackageCaches,
    ),
    (
        &["appdata", "local", "nuget", "v3-cache"],
        CleanableCategory::PackageCaches,
    ),
    (
        &["appdata", "local", "uv", "cache"],
        CleanableCategory::PackageCaches,
    ),
    (
        &[".cargo", "registry", "cache"],
        CleanableCategory::PackageCaches,
    ),
    (&[".gradle", "caches"], CleanableCategory::PackageCaches),
    (&[".npm", "_cacache"], CleanableCategory::PackageCaches),
];

impl CleanupRuleSet {
    /// Classifies an already-flagged cleanable path into a [`CleanableCategory`].
    pub fn categorize_path(&self, path: &Path) -> CleanableCategory {
        let segments = normalize_windows_segments(path);
        if let Some(category) = match_cleanable_category(&segments) {
            return category;
        }

        if let Some(last) = segments.last().map(String::as_str) {
            if matches!(last, "temp" | "tmp") {
                return CleanableCategory::WindowsTemp;
            }
            if last.contains("cache") {
                return CleanableCategory::PackageCaches;
            }
        }

        CleanableCategory::Other
    }

    /// Collects non-deleted [`SafetyClass::CleanableTarget`] entries from `tree`,
    /// skipping protected/read-only subtrees and stopping descent once a cleanable
    /// directory is collected to prevent nested double-counting.
    pub fn collect(&self, tree: &SizeTree) -> Vec<CleanupTarget> {
        let mut targets = Vec::new();
        let mut stack = vec![tree.root()];

        while let Some(id) = stack.pop() {
            let node = tree.node(id);
            if node.deleted
                || matches!(
                    node.safety,
                    SafetyClass::ProtectedSystem | SafetyClass::ReadOnlyApp
                )
                || node.kind == NodeKind::ReparsePoint
            {
                continue;
            }

            if node.safety == SafetyClass::CleanableTarget {
                let path = tree.full_path(id);
                let category = self.categorize_path(&path);
                targets.push(CleanupTarget {
                    node_id: id,
                    path,
                    category,
                    size: node.size,
                });
                continue;
            }

            if node.kind == NodeKind::Directory {
                stack.extend(node.children.iter().copied());
            }
        }

        targets.sort_by(|a, b| {
            b.size
                .cmp(&a.size)
                .then_with(|| a.node_id.0.cmp(&b.node_id.0))
        });
        targets
    }
}

/// Collects reclaimable cleanup targets from `tree` using the default [`CleanupRuleSet`].
pub fn collect_cleanup_targets(tree: &SizeTree) -> Vec<CleanupTarget> {
    CleanupRuleSet.collect(tree)
}

pub(crate) fn match_cleanable_category(segments: &[String]) -> Option<CleanableCategory> {
    for (pattern, category) in MULTI_SEGMENT_RULES {
        if segments.len() >= pattern.len()
            && segments.windows(pattern.len()).any(|window| {
                window
                    .iter()
                    .map(String::as_str)
                    .eq(pattern.iter().copied())
            })
        {
            return Some(*category);
        }
    }

    if segments
        .iter()
        .any(|seg| BUILD_ARTIFACT_DIRS.contains(&seg.as_str()))
    {
        return Some(CleanableCategory::BuildArtifacts);
    }

    None
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::{NodeKind, SafetyClass, SizeTree};

    #[test]
    fn test_collect_cleanup_targets_skips_deleted_protected_and_readonly() {
        let mut tree = SizeTree::new("C:\\".to_string(), PathBuf::from("C:\\"));
        let root = tree.root();

        let windows = tree.add_child(
            root,
            "Windows".to_string(),
            NodeKind::Directory,
            SafetyClass::ProtectedSystem,
            0,
        );
        let win_temp = tree.add_child(
            windows,
            "Temp".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        tree.add_child(
            win_temp,
            "cab.tmp".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            5_000,
        );

        let pf = tree.add_child(
            root,
            "Program Files".to_string(),
            NodeKind::Directory,
            SafetyClass::ReadOnlyApp,
            0,
        );
        let pf_nm = tree.add_child(
            pf,
            "node_modules".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        tree.add_child(
            pf_nm,
            "mod.js".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            3_000,
        );

        let users = tree.add_child(
            root,
            "Users".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let carl = tree.add_child(
            users,
            "carl".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let appdata = tree.add_child(
            carl,
            "AppData".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let local = tree.add_child(
            appdata,
            "Local".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let user_temp = tree.add_child(
            local,
            "Temp".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        tree.add_child(
            user_temp,
            "setup.exe".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            1_200,
        );

        let pip = tree.add_child(
            local,
            "pip".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let pip_cache = tree.add_child(
            pip,
            "cache".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        tree.add_child(
            pip_cache,
            "wheel.whl".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            2_000,
        );

        let projects = tree.add_child(
            root,
            "Projects".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let app = tree.add_child(
            projects,
            "app".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let target = tree.add_child(
            app,
            "target".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        tree.add_child(
            target,
            "app.exe".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            4_000,
        );

        let old_app = tree.add_child(
            projects,
            "old_app".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let deleted_target = tree.add_child(
            old_app,
            "target".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        tree.add_child(
            deleted_target,
            "old.exe".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            9_000,
        );

        let videos = tree.add_child(
            root,
            "Videos".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        tree.add_child(
            videos,
            "clip.mp4".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            8_000,
        );

        tree.finalize_aggregates();
        tree.mark_deleted(deleted_target).unwrap();

        let targets = collect_cleanup_targets(&tree);
        assert_eq!(
            targets,
            vec![
                CleanupTarget {
                    node_id: target,
                    path: tree.full_path(target),
                    category: CleanableCategory::BuildArtifacts,
                    size: 4_000,
                },
                CleanupTarget {
                    node_id: pip_cache,
                    path: tree.full_path(pip_cache),
                    category: CleanableCategory::PackageCaches,
                    size: 2_000,
                },
                CleanupTarget {
                    node_id: user_temp,
                    path: tree.full_path(user_temp),
                    category: CleanableCategory::WindowsTemp,
                    size: 1_200,
                },
            ]
        );
    }

    #[test]
    fn test_collect_cleanup_targets_avoids_nested_double_counting() {
        let mut tree = SizeTree::new("D:\\".to_string(), PathBuf::from("D:\\"));
        let root = tree.root();

        let projects = tree.add_child(
            root,
            "Projects".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let web = tree.add_child(
            projects,
            "web".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let outer_nm = tree.add_child(
            web,
            "node_modules".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        tree.add_child(
            outer_nm,
            "index.js".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            1_000,
        );
        let pkg = tree.add_child(
            outer_nm,
            "pkg".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        let inner_nm = tree.add_child(
            pkg,
            "node_modules".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        tree.add_child(
            inner_nm,
            "nested.js".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            500,
        );

        tree.finalize_aggregates();

        let targets = collect_cleanup_targets(&tree);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].node_id, outer_nm);
        assert_eq!(targets[0].category, CleanableCategory::BuildArtifacts);
        assert_eq!(targets[0].size, 1_500);
    }

    #[test]
    fn test_collect_cleanup_targets_skips_reparse_points_and_categorizes_other() {
        let mut tree = SizeTree::new("D:\\".to_string(), PathBuf::from("D:\\"));
        let root = tree.root();

        let symlink = tree.add_child(
            root,
            "node_modules".to_string(),
            NodeKind::ReparsePoint,
            SafetyClass::CleanableTarget,
            0,
        );
        let custom = tree.add_child(
            root,
            "CustomJunk".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        tree.add_child(
            custom,
            "junk.dat".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            750,
        );

        tree.finalize_aggregates();

        let targets = collect_cleanup_targets(&tree);
        assert_eq!(targets.len(), 1);
        assert_ne!(targets[0].node_id, symlink);
        assert_eq!(targets[0].node_id, custom);
        assert_eq!(targets[0].category, CleanableCategory::Other);
        assert_eq!(targets[0].size, 750);
    }
}
