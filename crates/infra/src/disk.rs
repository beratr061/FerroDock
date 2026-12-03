use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskUsage {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub used_percent: u8,
}

#[cfg(any(unix, test))]
impl DiskUsage {
    fn from_blocks(total: u64, free: u64, available: u64, size: u64) -> Option<Self> {
        let used = total.checked_sub(free)?;
        let usable = used + available;
        if usable == 0 {
            return None;
        }
        let percent = (u128::from(used) * 100).div_ceil(u128::from(usable));
        Some(Self {
            total_bytes: total * size,
            used_bytes: used * size,
            available_bytes: available * size,
            used_percent: u8::try_from(percent).unwrap_or(100),
        })
    }
}

#[cfg(unix)]
pub fn disk_usage(path: &Path) -> Option<DiskUsage> {
    let found = rustix::fs::statvfs(path).ok()?;
    DiskUsage::from_blocks(
        found.f_blocks,
        found.f_bfree,
        found.f_bavail,
        found.f_frsize,
    )
}

#[cfg(not(unix))]
pub fn disk_usage(_path: &Path) -> Option<DiskUsage> {
    None
}

#[cfg(test)]
mod tests {
    use super::DiskUsage;

    #[test]
    fn counts_reserved_blocks_like_df() {
        let usage = DiskUsage::from_blocks(1000, 200, 150, 4096);
        assert_eq!(usage.map(|usage| usage.used_percent), Some(85));
        assert_eq!(usage.map(|usage| usage.available_bytes), Some(150 * 4096));
        assert_eq!(DiskUsage::from_blocks(0, 0, 0, 4096), None);
    }
}
