use std::path::Path;

use crate::cleanup::match_cleanable_category;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SafetyClass {
    ProtectedSystem,
    ReadOnlyApp,
    UserManageable,
    CleanableTarget,
}

/// Classifies Windows filesystem paths into visibility and deletion safety tiers.
#[derive(Debug, Clone, Copy, Default)]
pub struct SafetyClassifier;

const PROTECTED_ANY_DRIVE_ROOT_DIRS: &[&str] = &["system volume information", "$recycle.bin"];
const PROTECTED_SYSTEM_DRIVE_ROOT_DIRS: &[&str] = &["windows", "recovery", "boot"];
const PROTECTED_SYSTEM_DRIVE_ROOT_FILES: &[&str] = &[
    "pagefile.sys",
    "hiberfil.sys",
    "swapfile.sys",
    "dumpstack.log.tmp",
];
const READ_ONLY_APP_ROOT_DIRS: &[&str] = &["program files", "program files (x86)"];
const READ_ONLY_SYSTEM_DRIVE_ROOT_DIRS: &[&str] = &["programdata"];
const READ_ONLY_APPDATA_SUBTREES: &[&[&str]] = &[
    &["appdata", "local", "packages"],
    &["appdata", "local", "microsoft"],
    &["appdata", "local", "programs"],
    &["appdata", "roaming", "microsoft"],
];

fn matches_subsequence(segments: &[String], pattern: &[&str]) -> bool {
    segments.len() >= pattern.len()
        && segments.windows(pattern.len()).any(|window| {
            window
                .iter()
                .map(String::as_str)
                .eq(pattern.iter().copied())
        })
}

impl SafetyClassifier {
    /// Classifies `path` given whether it resides on the Windows system drive.
    pub fn classify_path(&self, path: &Path, is_system_drive: bool) -> SafetyClass {
        let segments = normalize_windows_segments(path);
        let Some(first) = segments.first().map(String::as_str) else {
            return SafetyClass::UserManageable;
        };

        if PROTECTED_ANY_DRIVE_ROOT_DIRS.contains(&first) {
            return SafetyClass::ProtectedSystem;
        }

        if is_system_drive
            && (PROTECTED_SYSTEM_DRIVE_ROOT_DIRS.contains(&first)
                || (segments.len() == 1 && PROTECTED_SYSTEM_DRIVE_ROOT_FILES.contains(&first)))
        {
            return SafetyClass::ProtectedSystem;
        }

        if READ_ONLY_APP_ROOT_DIRS.contains(&first)
            || (is_system_drive && READ_ONLY_SYSTEM_DRIVE_ROOT_DIRS.contains(&first))
            || READ_ONLY_APPDATA_SUBTREES
                .iter()
                .any(|pattern| matches_subsequence(&segments, pattern))
        {
            return SafetyClass::ReadOnlyApp;
        }

        if match_cleanable_category(&segments).is_some() {
            return SafetyClass::CleanableTarget;
        }

        SafetyClass::UserManageable
    }
}

/// Normalizes a Windows path into lowercase `\`-separated segments with any drive or `\\?\` prefix stripped.
pub(crate) fn normalize_windows_segments(path: &Path) -> Vec<String> {
    let mut normalized = path
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase();
    if let Some(rest) = normalized.strip_prefix("\\\\?\\") {
        normalized = rest.to_string();
    }

    let without_drive = if normalized.len() >= 2
        && normalized.as_bytes()[0].is_ascii_alphabetic()
        && normalized.as_bytes()[1] == b':'
    {
        &normalized[2..]
    } else {
        normalized.as_str()
    };

    without_drive
        .split('\\')
        .filter(|seg| !seg.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn test_classify_protected_system_paths() {
        let classifier = SafetyClassifier;

        let protected_system_drive = [
            r"c:\windows\system32",
            "C:/Windows/WinSxS/amd64",
            r"C:\System Volume Information",
            r"C:\$Recycle.Bin",
            r"C:\$Recycle.Bin\S-1-5-21-123",
            r"C:\pagefile.sys",
            r"C:\HIBERFIL.SYS",
            r"C:\swapfile.sys",
            r"C:\DumpStack.log.tmp",
            r"C:\Recovery",
            r"C:\Boot",
            r"\\?\C:\Windows\System32\ntoskrnl.exe",
        ];

        for raw in protected_system_drive {
            assert_eq!(
                classifier.classify_path(Path::new(raw), true),
                SafetyClass::ProtectedSystem,
                "expected ProtectedSystem for {raw}"
            );
        }

        // System Volume Information and $Recycle.Bin are ProtectedSystem on any drive.
        assert_eq!(
            classifier.classify_path(Path::new(r"D:\System Volume Information"), false),
            SafetyClass::ProtectedSystem
        );
        assert_eq!(
            classifier.classify_path(Path::new("d:/$recycle.bin"), false),
            SafetyClass::ProtectedSystem
        );

        // Windows / pagefile.sys on a non-system drive or non-root folder are not ProtectedSystem.
        assert_eq!(
            classifier.classify_path(Path::new(r"D:\Windows\System32"), false),
            SafetyClass::UserManageable
        );
        assert_eq!(
            classifier.classify_path(Path::new(r"D:\pagefile.sys"), false),
            SafetyClass::UserManageable
        );
        assert_eq!(
            classifier.classify_path(Path::new(r"C:\Users\carl\Windows\notes.txt"), true),
            SafetyClass::UserManageable
        );
        assert_eq!(
            classifier.classify_path(Path::new(r"C:\WindowsBackup\old.zip"), true),
            SafetyClass::UserManageable
        );
    }

    #[test]
    fn test_classify_read_only_app_paths() {
        let classifier = SafetyClassifier;

        assert_eq!(
            classifier.classify_path(Path::new(r"c:\program files\Steam"), true),
            SafetyClass::ReadOnlyApp
        );
        assert_eq!(
            classifier.classify_path(Path::new(r"C:\PROGRAM FILES (X86)\App"), true),
            SafetyClass::ReadOnlyApp
        );
        assert_eq!(
            classifier.classify_path(Path::new("D:/Program Files/Games"), false),
            SafetyClass::ReadOnlyApp
        );
        assert_eq!(
            classifier.classify_path(Path::new(r"D:\Backups\Program Files\OldApp"), false),
            SafetyClass::UserManageable
        );
        assert_eq!(
            classifier.classify_path(Path::new(r"C:\ProgramData\Microsoft"), true),
            SafetyClass::ReadOnlyApp
        );
        assert_eq!(
            classifier.classify_path(
                Path::new(r"C:\Users\carll\AppData\Local\Packages\CanonicalGroupLimited"),
                true
            ),
            SafetyClass::ReadOnlyApp
        );
        assert_eq!(
            classifier.classify_path(Path::new(r"C:\Users\carll\AppData\Local\Microsoft"), true),
            SafetyClass::ReadOnlyApp
        );
        assert_eq!(
            classifier.classify_path(
                Path::new(r"C:\Users\carll\AppData\Local\Programs\VSCode"),
                true
            ),
            SafetyClass::ReadOnlyApp
        );
        assert_eq!(
            classifier.classify_path(Path::new(r"C:\Users\carll\AppData\Roaming\Microsoft"), true),
            SafetyClass::ReadOnlyApp
        );
    }

    #[test]
    fn test_classify_cleanable_and_user_manageable_paths() {
        let classifier = SafetyClassifier;

        let cleanable = [
            (r"D:\Projects\app\target", false),
            (r"D:\Projects\web\node_modules", false),
            (r"D:\Projects\py\.venv", false),
            (r"D:\Projects\py\__pycache__", false),
            (r"C:\Users\carl\AppData\Local\Temp", true),
            ("c:/users/carl/appdata/local/temp/installer.exe", true),
            (r"C:\Users\carl\AppData\Local\pip\cache", true),
        ];

        for (raw, is_sys) in cleanable {
            assert_eq!(
                classifier.classify_path(Path::new(raw), is_sys),
                SafetyClass::CleanableTarget,
                "expected CleanableTarget for {raw}"
            );
        }

        // ProtectedSystem and ReadOnlyApp take precedence over CleanableTarget.
        assert_eq!(
            classifier.classify_path(Path::new(r"C:\Windows\Temp"), true),
            SafetyClass::ProtectedSystem
        );
        assert_eq!(
            classifier.classify_path(Path::new(r"C:\Program Files\App\node_modules"), true),
            SafetyClass::ReadOnlyApp
        );

        assert_eq!(
            classifier.classify_path(Path::new(r"D:\Videos\movie.mkv"), false),
            SafetyClass::UserManageable
        );
        assert_eq!(
            classifier.classify_path(Path::new(r"D:\Projects\app\targets.txt"), false),
            SafetyClass::UserManageable
        );
    }
}
