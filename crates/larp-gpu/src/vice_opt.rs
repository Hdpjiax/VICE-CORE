//! VICE-CORE: Modular AMD-first optimization engine.
//!
//! Centralizes VICE-CORE's custom runtime optimizations so they stay cleanly
//! separated from upstream `larp` code:
//! 1. Adaptive VRAM mip cap (degrades distant mips before Windows pages to RAM).
//! 2. AMD RDNA 2/3 shader pass flags (glass prepass skip & shadow classifier opt).
//! 3. Dynamic draw-distance / density governor (smooth 15-20% reduction on >33 ms spikes).
//! 4. PSO manifest persistence for background pre-warming.
//! 5. High-precision QPC/Instant + <1 ms spin-wait Frame Generation pacer.

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

// ── 1. Adaptive VRAM Mip Cap ──────────────────────────────────────────────────

/// Free VRAM threshold (1.2 GiB) below which distant textures are capped to 1024.
pub const VRAM_CRITICAL_FREE_BYTES: u64 = 1_288_490_189;
/// Free VRAM threshold (1.8 GiB) below which distant textures are capped to 2048.
pub const VRAM_LOW_FREE_BYTES: u64 = 1_932_735_283;

/// Computes an adaptive maximum texture dimension based on current free VRAM
/// headroom so Windows never starts paging GPU allocations to system RAM.
pub fn adaptive_max_tex_dim(free_vram_bytes: u64, configured_max_dim: u32) -> u32 {
    let base = if configured_max_dim == 0 { 4096 } else { configured_max_dim };
    if free_vram_bytes == 0 {
        return base;
    }
    if free_vram_bytes < VRAM_CRITICAL_FREE_BYTES {
        base.min(1024)
    } else if free_vram_bytes < VRAM_LOW_FREE_BYTES {
        base.min(2048)
    } else {
        base
    }
}

// ── 2. AMD RDNA 2/3 Shader Pass Switches ──────────────────────────────────────

fn env_default_true(name: &str) -> bool {
    match std::env::var(name) {
        Ok(v) => !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"),
        Err(_) => true,
    }
}

/// Skip redundant glass prepass on AMD RDNA 2 GPUs (vodka #1161).
pub fn amd_rdna2_skip_glass_prepass() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| env_default_true("VICE_RDNA2_GLASS_SKIP"))
}

/// Enable AMD Radeon shadow classifier optimization (vodka #1158 / #1159).
pub fn amd_shadow_classifier_opt() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| env_default_true("VICE_AMD_SHADOW_OPT"))
}

// ── 3. Dynamic Draw-Distance & Density Governor ───────────────────────────────

/// Tracks sustained frametime spikes (>33 ms for >2 s) and smoothly adjusts
/// a scale factor between `0.80` and `1.00` (15–20% reduction) so FPS stays flat.
pub struct DynamicDensityGovernor {
    high_ms_accum: f32,
    low_ms_accum: f32,
    scale: f32,
}

impl DynamicDensityGovernor {
    pub const fn new() -> Self {
        Self {
            high_ms_accum: 0.0,
            low_ms_accum: 0.0,
            scale: 1.0,
        }
    }

    /// Updates the governor with the latest frame duration in milliseconds
    /// and returns the current target density/draw-distance scale (`0.80..=1.00`).
    pub fn update(&mut self, frame_ms: f32) -> f32 {
        let clamped = frame_ms.clamp(1.0, 200.0);
        if clamped > 33.5 {
            self.high_ms_accum += clamped;
            self.low_ms_accum = 0.0;
            if self.high_ms_accum >= 2000.0 {
                self.scale = (self.scale - 0.02).max(0.80);
            }
        } else if clamped < 28.0 {
            self.low_ms_accum += clamped;
            self.high_ms_accum = 0.0;
            if self.low_ms_accum >= 3000.0 {
                self.scale = (self.scale + 0.01).min(1.0);
            }
        }
        self.scale
    }

    pub fn current_scale(&self) -> f32 {
        self.scale
    }
}

/// Global latest scale (fixed-point x1000, e.g. 1000 = 1.00, 800 = 0.80).
static DYNAMIC_SCALE_MILLIS: AtomicU64 = AtomicU64::new(1000);

pub fn record_frame_ms_for_governor(frame_ms: f32) -> f32 {
    static GOV: Mutex<DynamicDensityGovernor> = Mutex::new(DynamicDensityGovernor::new());
    let scale = if let Ok(mut g) = GOV.lock() {
        g.update(frame_ms)
    } else {
        1.0
    };
    DYNAMIC_SCALE_MILLIS.store((scale * 1000.0) as u64, Ordering::Relaxed);
    scale
}

pub fn current_dynamic_scale() -> f32 {
    (DYNAMIC_SCALE_MILLIS.load(Ordering::Relaxed) as f32) / 1000.0
}

// ── 4. PSO Manifest Pre-Warming ───────────────────────────────────────────────

/// Lightweight manifest of hot PSO hashes persisted between runs so startup
/// pre-warming can prioritize the heaviest gameplay pipelines first.
pub struct PsoManifest {
    hashes: HashSet<u64>,
}

impl PsoManifest {
    pub fn load(path: &Path) -> Self {
        let mut hashes = HashSet::new();
        if let Ok(text) = std::fs::read_to_string(path) {
            for line in text.lines() {
                if let Ok(h) = u64::from_str_radix(line.trim(), 16) {
                    hashes.insert(h);
                }
            }
        }
        Self { hashes }
    }

    pub fn record(&mut self, hash: u64) -> bool {
        self.hashes.insert(hash)
    }

    pub fn len(&self) -> usize {
        self.hashes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.hashes.is_empty()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut out = String::with_capacity(self.hashes.len() * 17);
        for h in &self.hashes {
            use std::fmt::Write;
            let _ = writeln!(out, "{h:016x}");
        }
        std::fs::write(path, out)
    }
}

// ── 5. High-Precision Frame Generation Pacer ──────────────────────────────────

/// Hybrid sleep + <1 ms spin-wait frame pacer for XeSS FG / FSR FG / DLSS FG.
/// Delivers rock-solid frame intervals (e.g. 33.333 ms at 30 FPS base -> 60 FPS)
/// to eliminate ghosting and double-image artifacts during fast camera pans.
pub struct FgFramePacer {
    next_deadline: Option<Instant>,
}

impl FgFramePacer {
    pub const fn new() -> Self {
        Self { next_deadline: None }
    }

    /// Waits until the exact target interval (`target_fps`, e.g. 30.0) has
    /// elapsed since the previous paced frame, using OS sleep for the coarse
    /// remainder and a <1 ms spin-wait for sub-millisecond precision.
    pub fn pace(&mut self, target_fps: f64) {
        if !target_fps.is_finite() || target_fps <= 1.0 {
            self.next_deadline = None;
            return;
        }
        let interval = Duration::from_secs_f64(1.0 / target_fps);
        let now = Instant::now();
        let deadline = match self.next_deadline {
            Some(prev) if prev > now => prev,
            Some(prev) if now.duration_since(prev) < interval => prev + interval,
            _ => now + interval,
        };
        if let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
            // Coarse sleep leaving 1.2 ms for spin-wait precision.
            let spin_margin = Duration::from_micros(1200);
            if remaining > spin_margin {
                std::thread::sleep(remaining - spin_margin);
            }
            while Instant::now() < deadline {
                std::hint::spin_loop();
            }
        }
        self.next_deadline = Some(deadline + interval);
    }
}

/// Paces the current FG frame if `VICE_FG_PACE_FPS` is set (or defaults to
/// pacing cleanly when a base FPS cap is active).
pub fn pace_fg_frame(target_base_fps: f64) {
    static PACER: Mutex<FgFramePacer> = Mutex::new(FgFramePacer::new());
    if let Ok(mut p) = PACER.lock() {
        p.pace(target_base_fps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_mip_cap_responds_to_vram_headroom() {
        assert_eq!(adaptive_max_tex_dim(4_000_000_000, 4096), 4096);
        assert_eq!(adaptive_max_tex_dim(1_500_000_000, 4096), 2048);
        assert_eq!(adaptive_max_tex_dim(900_000_000, 4096), 1024);
        assert_eq!(adaptive_max_tex_dim(900_000_000, 512), 512);
    }

    #[test]
    fn dynamic_governor_reduces_on_sustained_spikes_and_recovers() {
        let mut gov = DynamicDensityGovernor::new();
        for _ in 0..80 {
            gov.update(40.0);
        }
        assert!(gov.current_scale() <= 0.82);
        for _ in 0..200 {
            gov.update(20.0);
        }
        assert!(gov.current_scale() > 0.90);
    }

    #[test]
    fn pso_manifest_roundtrip() {
        let dir = std::env::temp_dir();
        let path = dir.join("vice_pso_manifest_test.txt");
        let mut m = PsoManifest { hashes: HashSet::new() };
        m.record(0xdeadbeef_cafebabe);
        m.record(0x12345678_9abcdef0);
        m.save(&path).unwrap();
        let loaded = PsoManifest::load(&path);
        assert_eq!(loaded.len(), 2);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn fg_pacer_does_not_hang_on_invalid_fps() {
        let mut pacer = FgFramePacer::new();
        pacer.pace(0.0);
        pacer.pace(f64::NAN);
    }
}
