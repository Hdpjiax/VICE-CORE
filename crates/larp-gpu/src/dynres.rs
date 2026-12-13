//! Optional dynamic upscaler input resolution, driven by the once-per-second
//! frame report. The selected profile remains the upper bound; this controller
//! lowers it only when the GPU is busy and frame time is over target, then
//! raises it slowly after sustained headroom.

use std::sync::Mutex;

const MIN_SCALE: f32 = 0.5;
const MAX_SCALE: f32 = 1.0;
const STEP: f32 = 0.05;

#[derive(Clone, Copy, Debug)]
struct State {
    scale: f32,
    over: u8,
    headroom: u8,
}

impl Default for State {
    fn default() -> Self {
        Self {
            scale: MAX_SCALE,
            over: 0,
            headroom: 0,
        }
    }
}

static STATE: Mutex<State> = Mutex::new(State {
    scale: MAX_SCALE,
    over: 0,
    headroom: 0,
});

/// Whether the user enabled dynamic resolution for this process.
pub fn enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var("LARP_DYNRES").is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true"))
    })
}

/// Current dynamic multiplier (1.0 is the profile's configured scale).
pub fn scale() -> f32 {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).scale
}

/// Restore the profile scale when the user changes the configured scale.
pub fn reset() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = State::default();
}

/// Observe a once-per-second frame sample. CPU-bound or unmeasured intervals
/// do not lower image quality because reducing render size cannot fix them.
pub fn observe(frametime_ms: f32, target_ms: f32, gpu_busy: Option<f32>) -> f32 {
    if !enabled() || !crate::dlss::live() {
        return scale();
    }
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if step(&mut s, frametime_ms, target_ms, gpu_busy) {
        crate::dlss::ask_dynamic_scale(s.scale);
        tracing::info!(
            scale = s.scale,
            frametime_ms,
            target_ms,
            ?gpu_busy,
            "dynamic resolution: render scale changed"
        );
    }
    s.scale
}

fn step(s: &mut State, frametime_ms: f32, target_ms: f32, gpu_busy: Option<f32>) -> bool {
    let old = s.scale;
    match gpu_busy {
        Some(busy) if busy >= 85.0 && frametime_ms > target_ms * 1.04 => {
            s.headroom = 0;
            s.over = s.over.saturating_add(1);
            if s.over >= 2 && s.scale > MIN_SCALE {
                s.scale = (s.scale - STEP).max(MIN_SCALE);
                s.over = 0;
            }
        }
        Some(busy) if busy <= 80.0 && frametime_ms < target_ms * 0.82 => {
            s.over = 0;
            s.headroom = s.headroom.saturating_add(1);
            if s.headroom >= 12 && s.scale < MAX_SCALE {
                s.scale = (s.scale + STEP).min(MAX_SCALE);
                s.headroom = 0;
            }
        }
        _ => {
            s.over = 0;
            s.headroom = 0;
        }
    }
    s.scale != old
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_scale_has_hysteresis_and_stops_at_half() {
        let mut s = State::default();
        for _ in 0..2 {
            step(&mut s, 20.0, 16.7, Some(95.0));
        }
        assert!((s.scale - 0.95).abs() < 0.001);
        for _ in 0..40 {
            step(&mut s, 20.0, 16.7, Some(95.0));
        }
        assert!((s.scale - MIN_SCALE).abs() < 0.001);
    }

    #[test]
    fn dynamic_scale_does_not_drop_resolution_for_cpu_bound_samples() {
        let mut s = State::default();
        for _ in 0..20 {
            step(&mut s, 30.0, 16.7, Some(50.0));
        }
        assert_eq!(s.scale, MAX_SCALE);
    }

    #[test]
    fn dynamic_scale_recovers_slowly_and_stops_at_one() {
        let mut s = State {
            scale: MIN_SCALE,
            over: 0,
            headroom: 0,
        };
        for _ in 0..12 {
            step(&mut s, 12.0, 16.7, Some(60.0));
        }
        assert!((s.scale - MIN_SCALE - STEP).abs() < 0.001);
        for _ in 0..240 {
            step(&mut s, 12.0, 16.7, Some(60.0));
        }
        assert_eq!(s.scale, MAX_SCALE);
    }
}
