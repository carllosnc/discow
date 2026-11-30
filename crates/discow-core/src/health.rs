use std::path::{Path, PathBuf};

/// Summary of physical drive health metrics (planned for v2 SMART integration).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveHealthSummary {
    pub drive_root: PathBuf,
    pub status: String,
    pub temperature_c: Option<i32>,
}

/// Provider interface for querying physical disk health / SMART attributes.
pub trait DiskHealthProvider: Send + Sync {
    fn query_health(&self, drive_root: &Path) -> Option<DriveHealthSummary>;
}

/// Default v1 stub implementation that reports no SMART health data.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopDiskHealthProvider;

impl DiskHealthProvider for NoopDiskHealthProvider {
    fn query_health(&self, _drive_root: &Path) -> Option<DriveHealthSummary> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn test_noop_health_provider_returns_none() {
        let provider: Box<dyn DiskHealthProvider> = Box::new(NoopDiskHealthProvider);
        assert_eq!(provider.query_health(Path::new("C:\\")), None);
    }
}
