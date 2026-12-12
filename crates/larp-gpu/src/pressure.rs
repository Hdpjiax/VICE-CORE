//! Unified memory pressure controller: the one owner of the pressure
//! level the rest of the layer reads.
//!
//! Two signals feed it. System-wide pressure (VRAM + physical RAM +
//! commit) is evaluated at most once every 250 ms by [`tick`]. Streaming
//! pressure — the title's streamed pool refusing hand-outs, stepped by
//! band in `crate::cardmem` — is reported through [`note_streaming`].
//! [`level`] publishes the higher of the two, lock-free, consumed by
//! `mips`, `shadow`, `staging`, `texheap`, pipeline retention, and the
//! dynamic performance governor (a consumer, not a second owner: it trims
//! by frame time and this level, and publishes nothing back).
//!
//! The Windows commit guard lives here too, under the same owner: system
//! commit headroom counting what the page files can still grow to, with
//! 4/6 GiB hysteresis ([`commit_retention_paused`]). Pipeline retention
//! reads it (and the level: retention stays blocked under high pressure
//! as before); a low reading no longer pauses retention for the whole
//! run, and a page file Windows has not grown yet no longer reads as
//! out of commit.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::time::{Duration, Instant};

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
/// The streaming pressure level (0..=4) last reported by `crate::cardmem`.
static STREAMING: AtomicU8 = AtomicU8::new(0);
static LAST_MS: AtomicU64 = AtomicU64::new(0);
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

const SAMPLE_INTERVAL_MS: u64 = 250;

/// Current unified pressure level (lock-free, O(1)): the higher of the
/// system level and the streaming level mapped onto it.
#[inline]
pub fn level() -> Level {
    unified(Level::from_u8(LEVEL.load(Relaxed)), STREAMING.load(Relaxed))
}

/// The streaming level as a unified [`Level`]: far bands thinned is
/// elevated, middle bands too is high, near bands thinned is critical.
#[inline]
pub const fn streaming_as_level(streaming: u32) -> Level {
    match streaming {
        0 => Level::Normal,
        1 => Level::Elevated,
        2 => Level::High,
        _ => Level::Critical,
    }
}

#[inline]
const fn unified(system: Level, streaming: u8) -> Level {
    let streamed = streaming_as_level(streaming as u32);
    if (streamed as u8) > (system as u8) { streamed } else { system }
}

/// Reports the streaming pressure level (0..=4) from `crate::cardmem`,
/// stepped there once a frame by band. This module stays the one owner of
/// the level everyone else reads ([`level`]).
pub(crate) fn note_streaming(streaming: u32) {
    STREAMING.store(streaming.min(u8::MAX as u32) as u8, Relaxed);
}

/// The streaming pressure level last reported, 0..=4.
#[inline]
pub fn streaming_level() -> u32 {
    u32::from(STREAMING.load(Relaxed))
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

    let sample = system_sample();
    let (ram_pct, commit_pct) = sample.map_or((0, 0), |s| (s.ram_pct(), s.commit_pct()));
    if let Some(sample) = sample {
        apply_commit_guard(&sample);
    }
    let next = classify(vram_pct, ram_pct, commit_pct);
    let streaming = STREAMING.load(Relaxed);
    let old = unified(Level::from_u8(LEVEL.swap(next as u8, Relaxed)), streaming);
    let next = unified(next, streaming);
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

/// Stop retaining additional pipelines once Windows commit headroom
/// drops below 4 GiB so 16-32 GiB PCs cannot OOM.
const COMMIT_LOW_HEADROOM_BYTES: u64 = 4 << 30;
/// Resume that retention once the headroom is back to 6 GiB or more:
/// 2 GiB above the floor, so a reading near it does not switch the
/// pause on and off every sample.
const COMMIT_RESUME_HEADROOM_BYTES: u64 = 6 << 30;
/// How often the page files' growth is re-read: the query, with a
/// free-space query per volume, is not for every 250 ms sample.
const COMMIT_GROWTH_INTERVAL: Duration = Duration::from_secs(30);

static COMMIT_PAUSED: AtomicBool = AtomicBool::new(false);
static COMMIT_WARNED: AtomicBool = AtomicBool::new(false);

/// Whether pipeline retention is paused by the commit guard: headroom
/// (counting page-file growth) fell below 4 GiB and has not come back
/// to 6 GiB yet. Refreshed by [`tick`]; lock-free to read. Retention
/// also stays blocked under high unified pressure ([`level`]), as
/// before: this guard only adds the commit floor, with hysteresis.
#[inline]
pub fn commit_retention_paused() -> bool {
    COMMIT_PAUSED.load(Relaxed)
}

/// Whether retention is paused after a reading of `headroom_bytes`,
/// given whether it was (`paused`): it pauses below the floor, and
/// resumes only from [`COMMIT_RESUME_HEADROOM_BYTES`] up.
const fn commit_paused(paused: bool, headroom_bytes: u64) -> bool {
    match paused {
        true => headroom_bytes < COMMIT_RESUME_HEADROOM_BYTES,
        false => headroom_bytes < COMMIT_LOW_HEADROOM_BYTES,
    }
}

/// One reading of system memory: physical RAM and system commit, the
/// commit limit counting what the page files can still grow to.
#[derive(Clone, Copy)]
struct SystemSample {
    total_phys: u64,
    avail_phys: u64,
    commit_used: u64,
    commit_limit: u64,
    /// The commit limit the page files can grow to: the limit and what
    /// they can still grow ([`page_file_growth`]), read at one moment.
    /// Windows extends a page file below its maximum on demand, so part
    /// of it is commit the limit does not show yet; and as a file grows,
    /// the limit takes what the growth gives up, so the sum stays what
    /// it was and an older reading of it holds against a fresh limit.
    commit_ceiling: u64,
}

impl SystemSample {
    fn ram_pct(&self) -> u32 {
        pct(self.total_phys.saturating_sub(self.avail_phys), self.total_phys)
    }

    /// Commit against the ceiling, not the limit now: a page file that
    /// can still grow is headroom, not pressure.
    fn commit_pct(&self) -> u32 {
        pct(self.commit_used, self.commit_ceiling.max(self.commit_limit))
    }

    fn growable(&self) -> u64 {
        self.commit_ceiling.saturating_sub(self.commit_limit)
    }

    /// The commit still to be had: up to the limit the page files can
    /// grow to; never less than up to the limit now.
    fn headroom(&self) -> u64 {
        self.commit_ceiling
            .max(self.commit_limit)
            .saturating_sub(self.commit_used)
    }
}

const fn pct(used: u64, total: u64) -> u32 {
    if total == 0 {
        0
    } else {
        let p = used.saturating_mul(100) / total;
        if p > 100 { 100 } else { p as u32 }
    }
}

/// The pause or resume [`commit_paused`] gives for `sample`, said in
/// the log when it changes. Called from [`tick`], whose 250 ms sample
/// gate keeps callers from storing readings out of order.
fn apply_commit_guard(sample: &SystemSample) {
    let was = COMMIT_PAUSED.load(Relaxed);
    let paused = commit_paused(was, sample.headroom());
    if paused == was {
        return;
    }
    COMMIT_PAUSED.store(paused, Relaxed);
    if paused && !COMMIT_WARNED.swap(true, Relaxed) {
        tracing::warn!(
            used_mib = sample.commit_used >> 20,
            limit_mib = sample.commit_limit >> 20,
            page_file_can_grow_mib = sample.growable() >> 20,
            headroom_mib = sample.headroom() >> 20,
            floor_mib = COMMIT_LOW_HEADROOM_BYTES >> 20,
            resume_mib = COMMIT_RESUME_HEADROOM_BYTES >> 20,
            "pressure: Windows commit headroom fell below 4 GiB; pausing pipeline retention to avoid OOM until it is back to 6 GiB"
        );
    } else {
        tracing::info!(
            used_mib = sample.commit_used >> 20,
            limit_mib = sample.commit_limit >> 20,
            headroom_mib = sample.headroom() >> 20,
            "pressure: pipeline retention {}",
            if paused {
                "paused again (Windows commit headroom below 4 GiB)"
            } else {
                "resumed (Windows commit headroom back to 6 GiB or more)"
            }
        );
    }
}

fn system_sample() -> Option<SystemSample> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: plain POD struct zero-initialized with dwLength set.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: valid pointer to sized MEMORYSTATUSEX.
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return None;
    }
    Some(SystemSample {
        total_phys: m.ullTotalPhys,
        avail_phys: m.ullAvailPhys,
        commit_used: m.ullTotalPageFile.saturating_sub(m.ullAvailPageFile),
        commit_limit: m.ullTotalPageFile,
        commit_ceiling: commit_ceiling_cached(m.ullTotalPageFile),
    })
}

/// [`SystemSample::commit_ceiling`]: `limit` (read now) and
/// [`page_file_growth`] added, re-read at most once every
/// [`COMMIT_GROWTH_INTERVAL`]. The sum, not the growth, is kept: a
/// page file that grows after the reading moves commit from the growth
/// to the limit, and a kept growth added to the fresh limit would
/// count it twice.
fn commit_ceiling_cached(limit: u64) -> u64 {
    static LAST: Mutex<Option<(Instant, u64)>> = Mutex::new(None);
    let now = Instant::now();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    match *last {
        Some((at, ceiling)) if now.saturating_duration_since(at) < COMMIT_GROWTH_INTERVAL => {
            ceiling.max(limit)
        }
        _ => {
            let ceiling = limit.saturating_add(page_file_growth());
            *last = Some((now, ceiling));
            ceiling
        }
    }
}

/// One page file: its size now, the most Windows may grow it to, and
/// the free space on its volume (all bytes).
#[derive(Clone, Copy, Debug)]
struct PageFile {
    size: u64,
    most: u64,
    volume_free: u64,
}

/// How much `files` can still grow: per file, its maximum less its
/// size now, never more than its volume's free space (a volume shared
/// by two files is counted once).
fn growth_of(files: &[(PageFile, char)]) -> u64 {
    let mut per_volume: Vec<(char, u64, u64)> = Vec::new();
    for &(f, volume) in files {
        let grows = f.most.saturating_sub(f.size);
        match per_volume.iter_mut().find(|v| v.0 == volume) {
            Some(v) => v.1 = v.1.saturating_add(grows),
            None => per_volume.push((volume, grows, f.volume_free)),
        }
    }
    per_volume.iter().fold(0u64, |sum, &(_, grows, free)| {
        sum.saturating_add(grows.min(free))
    })
}

/// The drive letter of a page file named as the system names it
/// (`\??\C:\pagefile.sys`).
fn page_file_volume(name: &str) -> Option<char> {
    let path = name.strip_prefix(r"\??\").unwrap_or(name);
    let mut chars = path.chars();
    match (chars.next(), chars.next()) {
        (Some(letter), Some(':')) if letter.is_ascii_alphabetic() => {
            Some(letter.to_ascii_uppercase())
        }
        _ => None,
    }
}

/// Where the entries of a list the system wrote lie: `bytes` long,
/// entries of `entry` bytes, each giving (`next`, from its place) how
/// far on the next one begins (0: the last). Only entries that fit
/// whole are given; an offset that would not move past the entry (a
/// loop or an overlap) ends the walk.
fn entry_offsets(bytes: usize, entry: usize, next: impl Fn(usize) -> u32) -> Vec<usize> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at.checked_add(entry).is_some_and(|end| end <= bytes) {
        out.push(at);
        let step = next(at) as usize;
        if step < entry {
            break;
        }
        at += step;
    }
    out
}

/// How much the system's page files can still grow
/// (`SystemPageFileInformationEx`: each file's size now and maximum, a
/// system-managed one's included), capped by its volume's free space.
/// 0 if it cannot be read: the reading without it, the safe side.
fn page_file_growth() -> u64 {
    #[repr(C)]
    struct UnicodeString {
        length: u16,
        maximum_length: u16,
        buffer: *const u16,
    }
    #[repr(C)]
    struct PageFileInformationEx {
        next_entry_offset: u32,
        total_size: u32,
        total_in_use: u32,
        peak_usage: u32,
        page_file_name: UnicodeString,
        minimum_size: u32,
        maximum_size: u32,
    }
    const SYSTEM_PAGE_FILE_INFORMATION_EX: u32 = 144;
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQuerySystemInformation(
            class: u32,
            info: *mut std::ffi::c_void,
            length: u32,
            returned: *mut u32,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            root: *const u16,
            free_to_caller: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
    }
    use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
    // SAFETY: a plain query into a local.
    let page = unsafe {
        let mut info: SYSTEM_INFO = std::mem::zeroed();
        GetSystemInfo(&mut info);
        u64::from(info.dwPageSize)
    };
    /// `STATUS_INFO_LENGTH_MISMATCH`: the buffer is too small.
    const LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;
    // u64s keep the entries (pointers inside) aligned. 4 KiB holds about
    // a hundred files; a longer list is asked for again in a buffer its size.
    let mut buffer = vec![0u64; 512];
    let mut returned = 0u32;
    let mut status = 0;
    for _ in 0..3 {
        // SAFETY: the buffer and its byte length describe writable memory.
        status = unsafe {
            NtQuerySystemInformation(
                SYSTEM_PAGE_FILE_INFORMATION_EX,
                buffer.as_mut_ptr().cast(),
                (buffer.len() * 8) as u32,
                &mut returned,
            )
        };
        if status != LENGTH_MISMATCH {
            break;
        }
        let wanted = (returned as usize).div_ceil(8).max(buffer.len() * 2);
        buffer = vec![0u64; wanted];
    }
    if status < 0 || returned == 0 || page == 0 {
        tracing::debug!(
            status = format_args!("{status:#x}"),
            returned,
            "pressure: the page files' sizes are not read; the commit guard counts no growth"
        );
        return 0;
    }
    let bytes = (returned as usize).min(buffer.len() * 8);
    let base = buffer.as_ptr().cast::<u8>();
    let mut files = Vec::new();
    let entries = entry_offsets(bytes, size_of::<PageFileInformationEx>(), |at| {
        // SAFETY: inside the buffer: `entry_offsets` asks only where a
        // whole entry fits; its first field, 8-aligned.
        unsafe { base.add(at).cast::<u32>().read() }
    });
    for at in entries {
        // SAFETY: an entry the system wrote inside the buffer, 8-aligned.
        let entry = unsafe { &*base.add(at).cast::<PageFileInformationEx>() };
        // SAFETY: the name the system points the entry at, `length` bytes.
        let name = unsafe {
            String::from_utf16_lossy(std::slice::from_raw_parts(
                entry.page_file_name.buffer,
                usize::from(entry.page_file_name.length) / 2,
            ))
        };
        if let Some(volume) = page_file_volume(&name) {
            let root: Vec<u16> = format!("{volume}:\\").encode_utf16().chain([0]).collect();
            let mut free = 0u64;
            // SAFETY: a NUL-terminated root and a local to write.
            let known = unsafe {
                GetDiskFreeSpaceExW(
                    root.as_ptr(),
                    &mut free,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            } != 0;
            files.push((
                PageFile {
                    size: u64::from(entry.total_size) * page,
                    most: u64::from(entry.maximum_size) * page,
                    volume_free: if known { free } else { 0 },
                },
                volume,
            ));
        } else if !UNNAMED_SAID.swap(true, Relaxed) {
            // The system names page files `\??\X:\...`; one named another
            // way (a volume device path) has its growth not counted.
            tracing::debug!(name = %name, "pressure: a page file named without a drive letter; its growth is not counted");
        }
    }
    growth_of(&files)
}

static UNNAMED_SAID: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
mod tests {
    use super::{
        classify, commit_paused, entry_offsets, growth_of, page_file_volume, streaming_as_level,
        unified, Level, PageFile, SystemSample,
    };

    #[test]
    fn classifies_thresholds_correctly() {
        assert_eq!(classify(50, 40, 30), Level::Normal);
        assert_eq!(classify(78, 40, 30), Level::Elevated);
        assert_eq!(classify(50, 88, 30), Level::High);
        assert_eq!(classify(50, 40, 94), Level::Critical);
    }

    #[test]
    fn streaming_levels_map_onto_the_unified_level() {
        assert_eq!(streaming_as_level(0), Level::Normal);
        assert_eq!(streaming_as_level(1), Level::Elevated);
        assert_eq!(streaming_as_level(2), Level::High);
        assert_eq!(streaming_as_level(3), Level::Critical);
        assert_eq!(streaming_as_level(4), Level::Critical);
        // The unified level is the higher of the two signals.
        assert_eq!(unified(Level::Normal, 2), Level::High);
        assert_eq!(unified(Level::Critical, 1), Level::Critical);
        assert_eq!(unified(Level::Elevated, 0), Level::Elevated);
    }

    #[test]
    fn commit_guard_pauses_below_4_gib_and_resumes_at_6() {
        const GIB: u64 = 1 << 30;
        assert!(!commit_paused(false, 4 * GIB));
        assert!(commit_paused(false, 4 * GIB - 1));
        // Hysteresis: between floor and resume, the state holds.
        assert!(commit_paused(true, 5 * GIB));
        assert!(commit_paused(true, 6 * GIB - 1));
        assert!(!commit_paused(true, 6 * GIB));
        assert!(!commit_paused(false, 5 * GIB));
    }

    #[test]
    fn headroom_counts_page_file_growth() {
        const GIB: u64 = 1 << 30;
        let sample = SystemSample {
            total_phys: 16 * GIB,
            avail_phys: 8 * GIB,
            commit_used: 20 * GIB,
            commit_limit: 22 * GIB,
            commit_ceiling: 30 * GIB,
        };
        assert_eq!(sample.headroom(), 10 * GIB);
        assert_eq!(sample.growable(), 8 * GIB);
        // Against the ceiling, not the limit now.
        assert_eq!(sample.commit_pct(), 66);
        assert_eq!(sample.ram_pct(), 50);
    }

    #[test]
    fn growth_is_capped_by_volume_free_space_once_per_volume() {
        const GIB: u64 = 1 << 30;
        let file = |size, most, free| PageFile {
            size,
            most,
            volume_free: free,
        };
        // Two files on C: share its free space, counted once.
        assert_eq!(
            growth_of(&[
                (file(2 * GIB, 10 * GIB, 5 * GIB), 'C'),
                (file(1 * GIB, 4 * GIB, 5 * GIB), 'C'),
                (file(1 * GIB, 3 * GIB, 9 * GIB), 'D'),
            ]),
            5 * GIB + 2 * GIB
        );
        assert_eq!(growth_of(&[]), 0);
        assert_eq!(page_file_volume(r"\??\c:\pagefile.sys"), Some('C'));
        assert_eq!(page_file_volume(r"\Device\HarddiskVolume1\pagefile.sys"), None);
    }

    #[test]
    fn entry_offsets_walk_only_whole_entries() {
        let next = [16u32, 16, 0];
        assert_eq!(entry_offsets(48, 16, |at| next[at / 16]), vec![0, 16, 32]);
        // A looping offset ends the walk; a truncated tail is not given.
        assert_eq!(entry_offsets(48, 16, |_| 0), vec![0]);
        assert_eq!(entry_offsets(40, 16, |_| 16), vec![0, 16]);
    }
}
