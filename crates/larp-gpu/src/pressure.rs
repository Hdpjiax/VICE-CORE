//! Unified memory pressure controller (VRAM + physical RAM + commit).
//!
//! Evaluates system-wide memory pressure at most once every 250 ms and
//! publishes a lock-free [`Level`] consumed by `mips`, `shadow`, `staging`,
//! `texheap`, `pager`, and the dynamic performance governor.

use std::sync::atomic::{AtomicU64, AtomicU8, Ordering::Relaxed};
use std::time::Instant;

/// System-wide memory pressure level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    Normal = 0,
    Elevated = 1,
    High = 2,
    Critical = 3,
}

impl Level {
    #[inline]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Elevated,
            2 => Self::High,
            3.. => Self::Critical,
            _ => Self::Normal,
        }
    }

    /// Idle timeout (ms) for loose host shadow copies & staging arenas.
    #[inline]
    pub const fn shadow_idle_ms(self) -> u64 {
        match self {
            Self::Normal => 4_000,
            Self::Elevated => 1_500,
            Self::High => 500,
            Self::Critical => 150,
        }
    }
}

static LEVEL: AtomicU8 = AtomicU8::new(Level::Normal as u8);
static LAST_MS: AtomicU64 = AtomicU64::new(0);
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

const SAMPLE_INTERVAL_MS: u64 = 250;

/// Current unified pressure level (lock-free, O(1)).
#[inline]
pub fn level() -> Level {
    Level::from_u8(LEVEL.load(Relaxed))
}

/// Samples VRAM, physical RAM, and commit pressure at most once per 250 ms.
pub fn tick() {
    let now = START.get_or_init(Instant::now).elapsed().as_millis() as u64;
    let prev = LAST_MS.load(Relaxed);
    if now < prev.saturating_add(SAMPLE_INTERVAL_MS) {
        return;
    }
    if LAST_MS
        .compare_exchange(prev, now, Relaxed, Relaxed)
        .is_err()
    {
        return;
    }

    let vram_pct = crate::cardmem::figures()
        .filter(|f| f.budget > 0)
        .map_or(0, |f| ((f.used.saturating_mul(100)) / f.budget).min(100) as u32);

    let (ram_pct, commit_pct) = system_memory_pct();
    let next = classify(vram_pct, ram_pct, commit_pct);
    let old = Level::from_u8(LEVEL.swap(next as u8, Relaxed));
    if next != old {
        tracing::info!(
            ?old,
            ?next,
            vram_pct,
            ram_pct,
            commit_pct,
            "pressure: unified memory pressure level changed"
        );
    }
}

/// Classifies pressure from VRAM%, physical RAM%, and commit%.
#[inline]
pub const fn classify(vram_pct: u32, ram_pct: u32, commit_pct: u32) -> Level {
    let peak = if vram_pct >= ram_pct && vram_pct >= commit_pct {
        vram_pct
    } else if ram_pct >= commit_pct {
        ram_pct
    } else {
        commit_pct
    };
    if peak >= 94 || vram_pct >= 94 {
        Level::Critical
    } else if peak >= 88 || vram_pct >= 88 {
        Level::High
    } else if peak >= 78 || vram_pct >= 78 {
        Level::Elevated
    } else {
        Level::Normal
    }
}

fn system_memory_pct() -> (u32, u32) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: plain POD struct zero-initialized with dwLength set.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: valid pointer to sized MEMORYSTATUSEX.
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return (0, 0);
    }
    let ram_pct = if m.ullTotalPhys > 0 {
        let used = m.ullTotalPhys.saturating_sub(m.ullAvailPhys);
        ((used.saturating_mul(100)) / m.ullTotalPhys).min(100) as u32
    } else {
        0
    };
    let commit_pct = if m.ullTotalPageFile > 0 {
        let used = m.ullTotalPageFile.saturating_sub(m.ullAvailPageFile);
        ((used.saturating_mul(100)) / m.ullTotalPageFile).min(100) as u32
    } else {
        0
    };
    (ram_pct, commit_pct)
}

#[cfg(test)]
mod tests {
    use super::{classify, Level};

    #[test]
    fn classifies_thresholds_correctly() {
        assert_eq!(classify(50, 40, 30), Level::Normal);
        assert_eq!(classify(78, 40, 30), Level::Elevated);
        assert_eq!(classify(50, 88, 30), Level::High);
        assert_eq!(classify(50, 40, 94), Level::Critical);
    }
}
