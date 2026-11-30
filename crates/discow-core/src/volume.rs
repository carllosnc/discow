use std::path::PathBuf;

/// Metadata and capacity figures for a mounted filesystem volume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeInfo {
    pub root: PathBuf,
    pub label: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub is_system_drive: bool,
}

/// Capacity breakdown segments displayed by the volume capacity bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapacitySegments {
    /// Used vs. free breakdown before a full scan completes (or for subfolder scans).
    PreScan { used: u64, free: u64 },
    /// Three-segment breakdown after a full-drive scan completes.
    PostScan {
        manageable: u64,
        system_and_unreadable: u64,
        free: u64,
    },
}

impl VolumeInfo {
    /// Computes capacity bar segments that always sum to `total_bytes`.
    pub fn segments(&self, scanned_manageable: Option<u64>) -> CapacitySegments {
        let free = self.free_bytes.min(self.total_bytes);
        let used = self.total_bytes.saturating_sub(free);

        match scanned_manageable {
            None => CapacitySegments::PreScan { used, free },
            Some(raw_manageable) => {
                // Clamp to `used` so hardlinks, compression, or live writes never underflow.
                let manageable = raw_manageable.min(used);
                let system_and_unreadable = used.saturating_sub(manageable);
                CapacitySegments::PostScan {
                    manageable,
                    system_and_unreadable,
                    free,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn sample_volume(total_bytes: u64, free_bytes: u64) -> VolumeInfo {
        VolumeInfo {
            root: PathBuf::from("C:\\"),
            label: "Windows".to_string(),
            fs_type: "NTFS".to_string(),
            total_bytes,
            free_bytes,
            is_system_drive: true,
        }
    }

    #[test]
    fn test_volume_segments_pre_scan_two_segments() {
        let vol = sample_volume(1_000, 350);
        assert_eq!(
            vol.segments(None),
            CapacitySegments::PreScan {
                used: 650,
                free: 350,
            }
        );

        let full = sample_volume(500, 0);
        assert_eq!(
            full.segments(None),
            CapacitySegments::PreScan { used: 500, free: 0 }
        );
    }

    #[test]
    fn test_volume_segments_post_scan_three_segments_sum_to_total() {
        let vol = sample_volume(1_000, 400);
        let segs = vol.segments(Some(450));
        assert_eq!(
            segs,
            CapacitySegments::PostScan {
                manageable: 450,
                system_and_unreadable: 150,
                free: 400,
            }
        );
        if let CapacitySegments::PostScan {
            manageable,
            system_and_unreadable,
            free,
        } = segs
        {
            assert_eq!(manageable + system_and_unreadable + free, vol.total_bytes);
        }

        // Edge case: scanned manageable bytes exceed (total - free)
        let clamped = vol.segments(Some(750));
        assert_eq!(
            clamped,
            CapacitySegments::PostScan {
                manageable: 600,
                system_and_unreadable: 0,
                free: 400,
            }
        );
        if let CapacitySegments::PostScan {
            manageable,
            system_and_unreadable,
            free,
        } = clamped
        {
            assert_eq!(manageable + system_and_unreadable + free, vol.total_bytes);
        }
    }

    #[test]
    fn test_volume_segments_clamps_free_exceeding_total() {
        let malformed = sample_volume(500, 700);
        assert_eq!(
            malformed.segments(None),
            CapacitySegments::PreScan { used: 0, free: 500 }
        );
        assert_eq!(
            malformed.segments(Some(100)),
            CapacitySegments::PostScan {
                manageable: 0,
                system_and_unreadable: 0,
                free: 500,
            }
        );
    }
}
