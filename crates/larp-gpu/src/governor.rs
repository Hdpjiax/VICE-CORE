//! Dynamic Performance Governor (`frametime_ms` + `pressure::level()`).
//!
//! Adjusts `When::Now` rendering budget hints (`level: 0..=3`) with smooth
//! hysteresis so GPU/CPU spikes are absorbed without triggering `frame_reset`
//! or corrupting textures. It is a consumer of the unified pressure level
//! (`crate::pressure`, which also carries the streaming pressure by band),
//! not a second owner of it: reclaim under memory pressure stays with the
//! pressure consumers (`mips`, `staging`, shadow idle, pipeline retention),
//! and this module only trims by frame time.

use std::sync::atomic::{AtomicU64, AtomicU8, Ordering::Relaxed};

/// Current governor trim level: 0 = nominal, 1 = light, 2 = medium, 3 = aggressive.
static LEVEL: AtomicU8 = AtomicU8::new(0);
static ABOVE_STREAK: AtomicU64 = AtomicU64::new(0);
static BELOW_STREAK: AtomicU64 = AtomicU64::new(0);

/// Returns the current governor level (`0..=3`).
#[inline]
pub fn level() -> u8 {
    LEVEL.load(Relaxed)
}

/// Updates the governor from the latest observed frame time (in ms) and
/// target frame time (e.g. `33.3` for 30 FPS, `16.6` for 60 FPS).
pub fn observe_frametime(frametime_ms: f32, target_ms: f32) {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let enabled = *ENABLED.get_or_init(|| {
        !std::env::var("LARP_GOVERNOR").is_ok_and(|v| matches!(v.trim(), "0" | "off" | "false"))
    });
    if !enabled {
        return;
    }
    let pressure_high = crate::pressure::level() >= crate::pressure::Level::High;
    let cur = LEVEL.load(Relaxed);

    if frametime_ms > target_ms * 1.12 || pressure_high {
        BELOW_STREAK.store(0, Relaxed);
        let streak = ABOVE_STREAK.fetch_add(1, Relaxed) + 1;
        if streak >= 3 && cur < 3 {
            let next = cur + 1;
            LEVEL.store(next, Relaxed);
            ABOVE_STREAK.store(0, Relaxed);
            tracing::info!(
                from = cur,
                to = next,
                frametime_ms,
                target_ms,
                "governor: stepping up safe GPU/CPU trim"
            );
        }
    } else if frametime_ms < target_ms * 0.82 && !pressure_high {
        ABOVE_STREAK.store(0, Relaxed);
        let streak = BELOW_STREAK.fetch_add(1, Relaxed) + 1;
        if streak >= 8 && cur > 0 {
            let next = cur - 1;
            LEVEL.store(next, Relaxed);
            BELOW_STREAK.store(0, Relaxed);
            tracing::info!(
                from = cur,
                to = next,
                frametime_ms,
                target_ms,
                "governor: relaxing trim (headroom available)"
            );
        }
    } else {
        ABOVE_STREAK.store(0, Relaxed);
        BELOW_STREAK.store(0, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn governor_steps_up_and_down_with_hysteresis() {
        LEVEL.store(0, Relaxed);
        ABOVE_STREAK.store(0, Relaxed);
        BELOW_STREAK.store(0, Relaxed);

        for _ in 0..3 {
            observe_frametime(25.0, 16.6);
        }
        assert_eq!(level(), 1);

        for _ in 0..8 {
            observe_frametime(12.0, 16.6);
        }
        assert_eq!(level(), 0);
    }
}
