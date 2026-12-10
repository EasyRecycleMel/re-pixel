//! Whether this computer has room for a large model: its memory, and free disk for the files an install writes.
//! What cannot be read is not guessed: an unknown figure refuses nothing.

use std::path::Path;

/// The least memory the fine-detail model is installed and run with: a run peaks at 8.5–9 GB, and below this a Mac
/// swaps and becomes many times slower (the repository owner's decision, docs/design/kandinsky-imagesr.md).
pub const FINE_DETAIL_MIN_MEMORY: u64 = 16 << 30;
/// Whether this computer is a Mac: the only system Fine detail is offered on until it has run on real PCs
/// (docs/design/windows-linux.md).
pub(crate) const ON_A_MAC: bool = cfg!(target_os = "macos");
/// Why Fine detail is refused off the Mac.
const MAC_ONLY: &str = "Fine detail runs only on a Mac for now. On Windows and Linux it comes once it has been tested on real graphics cards.";
/// Free disk kept beyond what an install writes, so the disk is never filled to the last byte.
pub(crate) const DISK_MARGIN: u64 = 512 << 20;

/// This computer's memory in bytes; `None` where it cannot be read.
pub(crate) fn total_memory() -> Option<u64> {
    let mut system = sysinfo::System::new();
    system.refresh_memory_specifics(sysinfo::MemoryRefreshKind::nothing().with_ram());
    Some(system.total_memory()).filter(|bytes| *bytes > 0)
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

/// Whether the fine-detail model fits: on a Mac (`mac`), `memory` at least [`FINE_DETAIL_MIN_MEMORY`], and `free`
/// disk at least `writes` plus a margin. A sentence a person can act on when it does not.
pub(crate) fn fine_detail_fits(mac: bool, memory: Option<u64>, free: Option<u64>, writes: u64) -> Result<(), String> {
    fine_detail_offered(mac)?;
    if let Some(memory) = memory.filter(|m| *m < FINE_DETAIL_MIN_MEMORY) {
        return Err(format!("Fine detail needs a Mac with at least {} GB of memory; this one has {}.", FINE_DETAIL_MIN_MEMORY >> 30, gb_memory(memory)));
    }
    let needed = writes.saturating_add(DISK_MARGIN);
    if let Some(free) = free.filter(|f| *f < needed) {
        return Err(format!("Installing Fine detail needs about {} free on the disk that holds the models; {} is free.", gb(needed), gb(free)));
    }
    Ok(())
}

/// Whether Fine detail is offered on this computer at all: on a Mac (`mac`) only. Installing and running both ask, so
/// a tool found in the shared store (one carried over from a Mac, say) does not run elsewhere either.
pub(crate) fn fine_detail_offered(mac: bool) -> Result<(), String> {
    if mac { Ok(()) } else { Err(MAC_ONLY.to_owned()) }
}

/// Memory as Macs are sold: binary gigabytes, whole.
fn gb_memory(bytes: u64) -> String {
    format!("{} GB", bytes >> 30)
}

/// What installing a large model needs of this computer, and what it has, for a person to read before the download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    /// The free disk the install needs, in bytes: what it writes, plus a margin.
    pub disk: u64,
    /// The free disk now on the disk that holds the models; `None` where it cannot be read.
    pub disk_free: Option<u64>,
    /// The memory the model needs, in bytes.
    pub memory: u64,
    /// This computer's memory; `None` where it cannot be read.
    pub memory_here: Option<u64>,
    /// Why it cannot be installed here, when it cannot.
    pub refusal: Option<String>,
}

/// The fine-detail model's [`Room`] for an install that writes `writes` bytes, on a Mac or not (`mac`).
pub(crate) fn fine_detail_room(mac: bool, memory: Option<u64>, free: Option<u64>, writes: u64) -> Room {
    Room {
        disk: writes.saturating_add(DISK_MARGIN),
        disk_free: free,
        memory: FINE_DETAIL_MIN_MEMORY,
        memory_here: memory,
        refusal: fine_detail_fits(mac, memory, free, writes).err(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_little_memory_or_disk_is_refused_and_unknowns_are_not() {
        let enough = Some(FINE_DETAIL_MIN_MEMORY);
        assert!(fine_detail_fits(true, enough, Some(20_000_000_000), 12_000_000_000).is_ok());
        assert!(fine_detail_fits(true, Some(FINE_DETAIL_MIN_MEMORY / 2), Some(u64::MAX), 0).is_err(), "an 8 GB Mac");
        assert!(fine_detail_fits(true, enough, Some(12_000_000_000), 12_000_000_000).is_err(), "no margin left");
        assert!(fine_detail_fits(true, None, None, u64::MAX).is_ok(), "what cannot be read refuses nothing");
        assert!(fine_detail_room(false, enough, Some(u64::MAX), 0).refusal.is_some(), "off the Mac, before any download");
        let short = fine_detail_room(true, enough, Some(12_000_000_000), 12_000_000_000);
        assert!(short.refusal.is_some() && short.disk > 12_000_000_000, "the room reports the refusal and the margin it needs");
    }

    #[test]
    fn this_computers_figures_are_read() {
        assert!(total_memory().is_some_and(|m| m > 1 << 30));
        assert!(free_disk(&std::env::temp_dir().join("a/folder/not/made/yet")).is_some());
    }
}
