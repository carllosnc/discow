use std::path::{Path, PathBuf};

use crate::safety::{SafetyClass, normalize_windows_segments};
use crate::tree::{NodeId, NodeKind, SizeTree};

/// High-level grouping for reclaimable cleanup targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CleanableCategory {
    BuildArtifacts,
    WindowsTemp,
    PackageCaches,
    AppCaches,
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

/// Ancestor path segments where generic build artifact names (like `node_modules`, `target`, or
/// `__pycache__`) belong to installed apps, IDE extensions, or global toolchains and must NOT be suggested.
const BUILD_ARTIFACT_EXCLUDED_ANCESTORS: &[&str] = &[
    "appdata",
    ".cache",
    "tools",
    "pipx",
    "runtimes",
    "ghcup",
    "mingw",
    "site-packages",
    "lib",
    "venv",
    "venvs",
    "miniconda",
    "anaconda",
    "conda",
    "extensions",
    "languages",
    "nvm",
    "node_modules",
    ".vscode",
    ".vscode-insiders",
    ".cursor",
    ".windsurf",
    ".antigravity",
    ".gemini",
    ".bun",
    ".hub-global",
    "scoop",
    "chocolatey",
];

const BUILD_ARTIFACT_EXCLUDED_SUBSEQUENCES: &[&[&str]] = &[
    &["appdata", "roaming"],
    &["appdata", "local", "zed"],
    &["appdata", "local", "programs"],
    &["appdata", "local", "packages"],
    &["install", "global"],
];

const MULTI_SEGMENT_RULES: &[(&[&str], CleanableCategory)] = &[
    // Windows Temp & Crash Dumps
    (
        &["appdata", "local", "temp"],
        CleanableCategory::WindowsTemp,
    ),
    (
        &["appdata", "local", "crashdumps"],
        CleanableCategory::WindowsTemp,
    ),
    // Package & Developer Tool Caches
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
        &["appdata", "local", "go-build"],
        CleanableCategory::PackageCaches,
    ),
    (
        &[".cargo", "registry", "cache"],
        CleanableCategory::PackageCaches,
    ),
    (&[".gradle", "caches"], CleanableCategory::PackageCaches),
    (
        &[".gradle", "wrapper", "dists"],
        CleanableCategory::PackageCaches,
    ),
    (&[".npm", "_cacache"], CleanableCategory::PackageCaches),
    (
        &[".bun", "install", "cache"],
        CleanableCategory::PackageCaches,
    ),
    (&[".android", "cache"], CleanableCategory::PackageCaches),
    // GPU / Shader Caches
    (
        &["appdata", "local", "nvidia", "dxcache"],
        CleanableCategory::AppCaches,
    ),
    (
        &["appdata", "local", "nvidia", "glcache"],
        CleanableCategory::AppCaches,
    ),
    (
        &["appdata", "local", "amd", "dxcache"],
        CleanableCategory::AppCaches,
    ),
    (
        &["appdata", "local", "d3dscache"],
        CleanableCategory::AppCaches,
    ),
    // Browser & Desktop App Caches
    (
        &["google", "chrome", "user data", "default", "cache"],
        CleanableCategory::AppCaches,
    ),
    (
        &["google", "chrome", "user data", "default", "code cache"],
        CleanableCategory::AppCaches,
    ),
    (
        &["google", "chrome", "user data", "default", "gpucache"],
        CleanableCategory::AppCaches,
    ),
    (
        &[
            "bravesoftware",
            "brave-browser",
            "user data",
            "default",
            "cache",
        ],
        CleanableCategory::AppCaches,
    ),
    (
        &[
            "bravesoftware",
            "brave-browser",
            "user data",
            "default",
            "code cache",
        ],
        CleanableCategory::AppCaches,
    ),
    (
        &[
            "bravesoftware",
            "brave-browser",
            "user data",
            "default",
            "gpucache",
        ],
        CleanableCategory::AppCaches,
    ),
    // Microsoft Edge (Stable and Beta channels)
    (
        &[
            "appdata",
            "local",
            "microsoft",
            "edge",
            "user data",
            "default",
            "cache",
        ],
        CleanableCategory::AppCaches,
    ),
    (
        &[
            "appdata",
            "local",
            "microsoft",
            "edge",
            "user data",
            "default",
            "code cache",
        ],
        CleanableCategory::AppCaches,
    ),
    (
        &[
            "appdata",
            "local",
            "microsoft",
            "edge",
            "user data",
            "default",
            "gpucache",
        ],
        CleanableCategory::AppCaches,
    ),
    // Firefox (with additional profiles)
    (
        &["mozilla", "firefox", "profiles"],
        CleanableCategory::Other, // handled dynamically below for `cache2`
    ),
    // Discord
    (
        &["appdata", "roaming", "discord", "cache"],
        CleanableCategory::AppCaches,
    ),
    (
        &["appdata", "roaming", "discord", "code cache"],
        CleanableCategory::AppCaches,
    ),
    (
        &["appdata", "roaming", "discord", "gpucache"],
        CleanableCategory::AppCaches,
    ),
    // Visual Studio Code
    (
        &["appdata", "roaming", "code", "cache"],
        CleanableCategory::AppCaches,
    ),
    (
        &["appdata", "roaming", "code", "cacheddata"],
        CleanableCategory::AppCaches,
    ),
    (
        &["appdata", "roaming", "code", "gpucache"],
        CleanableCategory::AppCaches,
    ),
    // Cursor
    (
        &["appdata", "roaming", "cursor", "cache"],
        CleanableCategory::AppCaches,
    ),
    (
        &["appdata", "roaming", "cursor", "cacheddata"],
        CleanableCategory::AppCaches,
    ),
    (
        &["appdata", "roaming", "cursor", "gpucache"],
        CleanableCategory::AppCaches,
    ),
    // CapCut
    (
        &["appdata", "local", "capcut", "user data", "cache"],
        CleanableCategory::AppCaches,
    ),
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
                let segments = normalize_windows_segments(&path);

                // Never delete the Windows `%TEMP%` root folder itself; collect its contents instead.
                if node.kind == NodeKind::Directory && is_windows_temp_root(&segments) {
                    stack.extend(node.children.iter().copied());
                    continue;
                }

                let category = self.categorize_path(&path);
                if category == CleanableCategory::BuildArtifacts
                    && node.kind == NodeKind::Directory
                    && !has_required_project_marker(tree, id, &node.name)
                {
                    continue;
                }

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

fn is_windows_temp_root(segments: &[String]) -> bool {
    segments.len() >= 3
        && segments[segments.len() - 3..]
            .iter()
            .map(String::as_str)
            .eq(["appdata", "local", "temp"])
}

fn has_required_project_marker(tree: &SizeTree, node_id: NodeId, dir_name: &str) -> bool {
    let required_markers: &[&str] = match dir_name.to_ascii_lowercase().as_str() {
        "target" => &["cargo.toml", "pom.xml"],
        "node_modules" | ".next" | ".nuxt" | ".turbo" | ".parcel-cache" => &["package.json"],
        _ => return true,
    };

    let Some(parent_id) = tree.node(node_id).parent else {
        return false;
    };
    tree.node(parent_id).children.iter().any(|&sibling_id| {
        let sibling = tree.node(sibling_id);
        !sibling.deleted
            && sibling.kind == NodeKind::File
            && required_markers
                .iter()
                .any(|marker| sibling.name.eq_ignore_ascii_case(marker))
    })
}

fn has_subsequence(segments: &[String], pattern: &[&str]) -> bool {
    segments.len() >= pattern.len()
        && segments.windows(pattern.len()).any(|window| {
            window
                .iter()
                .map(String::as_str)
                .eq(pattern.iter().copied())
        })
}

fn is_browser_profile_cache(segments: &[String]) -> bool {
    let has_firefox = has_subsequence(segments, &["mozilla", "firefox", "profiles"]);
    if has_firefox && segments.iter().any(|s| s == "cache2") {
        return true;
    }
    let has_chromium_user_data = has_subsequence(segments, &["google", "chrome", "user data"])
        || has_subsequence(segments, &["bravesoftware", "brave-browser", "user data"])
        || has_subsequence(
            segments,
            &["appdata", "local", "microsoft", "edge", "user data"],
        );
    has_chromium_user_data
        && segments
            .iter()
            .any(|s| matches!(s.as_str(), "cache" | "code cache" | "gpucache"))
}

fn is_excluded_build_artifact_location(ancestors: &[String]) -> bool {
    if ancestors
        .iter()
        .any(|seg| BUILD_ARTIFACT_EXCLUDED_ANCESTORS.contains(&seg.as_str()))
    {
        return true;
    }
    BUILD_ARTIFACT_EXCLUDED_SUBSEQUENCES
        .iter()
        .any(|pattern| has_subsequence(ancestors, pattern))
}

pub(crate) fn match_cleanable_category(segments: &[String]) -> Option<CleanableCategory> {
    if is_browser_profile_cache(segments) {
        return Some(CleanableCategory::AppCaches);
    }

    for (pattern, category) in MULTI_SEGMENT_RULES {
        if *category == CleanableCategory::Other {
            continue;
        }
        if has_subsequence(segments, pattern) {
            return Some(*category);
        }
    }

    if let Some(first_artifact_idx) = segments
        .iter()
        .position(|seg| BUILD_ARTIFACT_DIRS.contains(&seg.as_str()))
        && !is_excluded_build_artifact_location(&segments[..first_artifact_idx])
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
        let temp_setup = tree.add_child(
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
        tree.add_child(
            app,
            "Cargo.toml".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            120,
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

        // Non-project folder named "Target" without Cargo.toml/pom.xml must be ignored.
        let llvm = tree.add_child(
            projects,
            "llvm".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let llvm_target = tree.add_child(
            llvm,
            "Target".to_string(),
            NodeKind::Directory,
            SafetyClass::CleanableTarget,
            0,
        );
        tree.add_child(
            llvm_target,
            "TargetMachine.h".to_string(),
            NodeKind::File,
            SafetyClass::CleanableTarget,
            5_000,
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
                    node_id: temp_setup,
                    path: tree.full_path(temp_setup),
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
        tree.add_child(
            web,
            "package.json".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            200,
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

    #[test]
    fn test_false_positive_build_artifacts_excluded_and_new_caches_detected() {
        use crate::SafetyClassifier;
        let classifier = SafetyClassifier;

        // Installed extensions & global toolchains must NOT be flagged as CleanableTarget.
        let non_cleanable = [
            r"C:\Users\carll\.antigravity\extensions\svelte-1.0\node_modules",
            r"C:\Users\carll\.vscode\extensions\rust-analyzer\node_modules",
            r"C:\Users\carll\AppData\Local\Zed\languages\eslint\node_modules",
            r"C:\Users\carll\AppData\Roaming\nvm\v21.7.1\node_modules",
            r"C:\Users\carll\.bun\install\global\node_modules",
            r"C:\Users\carll\.cache\firebase\tools\lib\node_modules",
            r"C:\Users\carll\pipx\venvs\poetry\Lib\site-packages\__pycache__",
            r"C:\Users\carll\.hub-global\runtimes\python\Lib\__pycache__",
            r"C:\ghcup\ghc\9.6.7\mingw\include\llvm\Target",
        ];
        for raw in non_cleanable {
            assert_eq!(
                classifier.classify_path(Path::new(raw), true),
                SafetyClass::UserManageable,
                "expected false-positive guard for {raw}"
            );
        }

        // Browser, GPU, IDE, and new dev caches ARE detected with the right categories.
        let rules = CleanupRuleSet;
        let expected_caches = [
            (
                r"C:\Users\carll\AppData\Local\Google\Chrome\User Data\Profile 1\Cache",
                CleanableCategory::AppCaches,
            ),
            (
                r"C:\Users\carll\AppData\Local\Mozilla\Firefox\Profiles\abc.default\cache2",
                CleanableCategory::AppCaches,
            ),
            (
                r"C:\Users\carll\AppData\Local\NVIDIA\DXCache",
                CleanableCategory::AppCaches,
            ),
            (
                r"C:\Users\carll\AppData\Roaming\Code\CachedData",
                CleanableCategory::AppCaches,
            ),
            (
                r"C:\Users\carll\.bun\install\cache",
                CleanableCategory::PackageCaches,
            ),
            (
                r"C:\Users\carll\AppData\Local\go-build",
                CleanableCategory::PackageCaches,
            ),
        ];
        for (raw, expected_cat) in expected_caches {
            assert_eq!(
                classifier.classify_path(Path::new(raw), true),
                SafetyClass::CleanableTarget,
                "expected CleanableTarget for {raw}"
            );
            assert_eq!(
                rules.categorize_path(Path::new(raw)),
                expected_cat,
                "expected {expected_cat:?} for {raw}"
            );
        }
    }
}
