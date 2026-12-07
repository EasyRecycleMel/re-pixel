//! Whether this computer has room for a large model: its memory, and free disk for the files an install writes.
//! What cannot be read is not guessed: an unknown figure refuses nothing.

use std::path::Path;

/// The least memory the fine-detail model is installed and run with: a run peaks at 8.5–9 GB, and below this a Mac
/// swaps and becomes many times slower (the repository owner's decision, docs/design/kandinsky-imagesr.md).
pub const FINE_DETAIL_MIN_MEMORY: u64 = 16 << 30;
/// Free disk kept beyond what an install writes, so the disk is never filled to the last byte.
pub(crate) const DISK_MARGIN: u64 = 512 << 20;

/// This computer's memory in bytes; `None` where it cannot be read.
pub(crate) fn total_memory() -> Option<u64> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    // The system's own tool by its full path, so nothing earlier on the PATH answers instead.
    let out = std::process::Command::new("/usr/sbin/sysctl").args(["-n", "hw.memsize"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()?.trim().parse().ok()
}

/// Bytes free on the disk holding `path` (or the nearest folder above it that exists); `None` where it cannot be read.
pub(crate) fn free_disk(path: &Path) -> Option<u64> {
    let existing = path.ancestors().find(|p| p.exists())?;
    fs4::available_space(existing).ok()
}

/// Gigabytes, one decimal, for a sentence.
fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

/// Whether the fine-detail model fits: `memory` at least [`FINE_DETAIL_MIN_MEMORY`], and `free` disk at least
/// `writes` plus a margin. A sentence a person can act on when it does not.
pub(crate) fn fine_detail_fits(memory: Option<u64>, free: Option<u64>, writes: u64) -> Result<(), String> {
    if let Some(memory) = memory.filter(|m| *m < FINE_DETAIL_MIN_MEMORY) {
        return Err(format!("Fine detail needs a Mac with at least {} GB of memory; this one has {}.", FINE_DETAIL_MIN_MEMORY >> 30, gb_memory(memory)));
    }
    let needed = writes.saturating_add(DISK_MARGIN);
    if let Some(free) = free.filter(|f| *f < needed) {
        return Err(format!("Installing Fine detail needs about {} free on the disk that holds the models; {} is free.", gb(needed), gb(free)));
    }
    Ok(())
}

/// Memory as Macs are sold: binary gigabytes, whole.
fn gb_memory(bytes: u64) -> String {
    format!("{} GB", bytes >> 30)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_little_memory_or_disk_is_refused_and_unknowns_are_not() {
        let enough = Some(FINE_DETAIL_MIN_MEMORY);
        assert!(fine_detail_fits(enough, Some(20_000_000_000), 12_000_000_000).is_ok());
        assert!(fine_detail_fits(Some(FINE_DETAIL_MIN_MEMORY / 2), Some(u64::MAX), 0).is_err(), "an 8 GB Mac");
        assert!(fine_detail_fits(enough, Some(12_000_000_000), 12_000_000_000).is_err(), "no margin left");
        assert!(fine_detail_fits(None, None, u64::MAX).is_ok(), "what cannot be read refuses nothing");
    }

    #[test]
    fn this_computers_figures_are_read() {
        if cfg!(target_os = "macos") {
            assert!(total_memory().is_some_and(|m| m > 1 << 30));
        }
        assert!(free_disk(&std::env::temp_dir().join("a/folder/not/made/yet")).is_some());
    }
}
