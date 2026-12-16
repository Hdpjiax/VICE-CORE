//! Console-grade dynamic upscaler input resolution (FSR / XeSS / DLSS / Own),
//! driven by the once-per-second frame report.
//!
//! The user's selected upscaler profile remains the upper bound (`1.0x`); this
//! controller smoothly lowers the internal scale only when the GPU is saturated
//! (`gpu_busy >= 85%`) and frame time exceeds the active FPS target, then raises
//! it back once GPU headroom returns (even under a 30 FPS cap where frame time
//! stays at 33.3 ms while `gpu_busy` drops below 82%).

use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

const MAX_SCALE: f32 = 1.0;

/// Runtime mode for Dynamic Resolution Scaling:
/// - `0`: Off (fixed profile resolution)
/// - `1`: Auto / Balanced (floor `0.82x`, smooth `0.03` steps — crisp console DRS)
/// - `2`: Aggressive (floor `0.70x`, `0.04` steps — locks 30/60 even in heavy scenes)
pub const MODE_OFF: u8 = 0;
pub const MODE_AUTO: u8 = 1;
pub const MODE_AGGRESSIVE: u8 = 2;

// Default to Off: live scale changes trigger a full title frame reset + FSR
// context rebuild + transient VRAM spike (~1.5s hitch on RAGE). Users can still
// opt in via F10 (`dynamic_resolution = auto|aggressive`) or `LARP_DYNRES=1`.
static MODE: AtomicU8 = AtomicU8::new(MODE_OFF);
static ENV_INITIALIZED: OnceLock<()> = OnceLock::new();
/// Target frame budget in milliseconds, updated whenever `frame_rate` changes.
/// Defaults to 33.33 ms (30 FPS native base -> 60 FPS with 2x FG).
static TARGET_FRAME_MS_BITS: AtomicU32 = AtomicU32::new((1000.0_f32 / 30.0_f32).to_bits());

fn ensure_env_initialized() {
    ENV_INITIALIZED.get_or_init(|| {
        if let Ok(v) = std::env::var("LARP_DYNRES") {
            let mode = match v.trim().to_ascii_lowercase().as_str() {
                "0" | "off" | "false" | "no" => MODE_OFF,
                "2" | "aggressive" | "perf" | "performance" => MODE_AGGRESSIVE,
                "1" | "on" | "true" | "auto" | "balanced" => MODE_AUTO,
                _ => MODE_OFF,
            };
            MODE.store(mode, Ordering::Relaxed);
        }
    });
}

/// Set dynamic resolution mode live from F10 / `settings.ini` / launcher.
pub fn set_mode(mode: u8) {
    ensure_env_initialized();
    let clamped = mode.min(MODE_AGGRESSIVE);
    let prev = MODE.swap(clamped, Ordering::Relaxed);
    if clamped == MODE_OFF {
        reset();
        crate::dlss::ask_dynamic_scale(MAX_SCALE);
    } else if prev != clamped {
        // Clamp current scale into the new floor if switching Aggressive -> Auto.
        let floor = min_scale_for(clamped);
        let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if s.scale < floor {
            s.scale = floor;
            crate::dlss::ask_dynamic_scale(s.scale);
        }
    }
}

/// Current configured mode (`MODE_OFF`, `MODE_AUTO`, or `MODE_AGGRESSIVE`).
pub fn mode() -> u8 {
    ensure_env_initialized();
    MODE.load(Ordering::Relaxed)
}

/// Update the active frame-rate target (e.g. `30.0`, `40.0`, `60.0`) so both
/// DRS and the governor pace against the user's real FPS cap instead of a
/// hardcoded 16.7 ms.
pub fn set_target_fps(fps: f32) {
    let clamped = fps.clamp(20.0, 240.0);
    TARGET_FRAME_MS_BITS.store((1000.0_f32 / clamped).to_bits(), Ordering::Relaxed);
}

/// Active target frame time in milliseconds.
pub fn target_frame_ms() -> f32 {
    f32::from_bits(TARGET_FRAME_MS_BITS.load(Ordering::Relaxed)).clamp(4.0, 50.0)
}

fn min_scale_for(mode: u8) -> f32 {
    match mode {
        MODE_AGGRESSIVE => 0.70,
        MODE_AUTO => 0.82,
        _ => MAX_SCALE,
    }
}

fn step_for(mode: u8) -> f32 {
    match mode {
        MODE_AGGRESSIVE => 0.04,
        _ => 0.03,
    }
}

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

/// Whether dynamic resolution is currently active.
pub fn enabled() -> bool {
    mode() != MODE_OFF
}

/// Current dynamic multiplier (`1.0` is the profile's configured scale).
pub fn scale() -> f32 {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).scale
}

/// Restore the profile scale when the user changes the configured scale.
pub fn reset() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = State::default();
}

/// Human-readable status string for the F10 settings menu.
pub fn status() -> String {
    let m = mode();
    let pct = (scale() * 100.0).round() as u32;
    match m {
        MODE_OFF => "Desactivada (escala fija)".to_owned(),
        MODE_AUTO => format!("Auto 82-100% — escala actual: {pct}%"),
        MODE_AGGRESSIVE => format!("Agresiva 70-100% — escala actual: {pct}%"),
        _ => format!("Activa ({pct}%)"),
    }
}

/// Observe a once-per-second frame sample. CPU-bound or unmeasured intervals
/// do not lower image quality because reducing render size cannot fix them.
pub fn observe(frametime_ms: f32, target_ms: f32, gpu_busy: Option<f32>) -> f32 {
    let m = mode();
    if m == MODE_OFF || !crate::dlss::live() {
        return scale();
    }
    let min_scale = min_scale_for(m);
    let delta = step_for(m);
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if step(&mut s, frametime_ms, target_ms, gpu_busy, min_scale, delta) {
        crate::dlss::ask_dynamic_scale(s.scale);
        tracing::info!(
            scale = s.scale,
            frametime_ms,
            target_ms,
            ?gpu_busy,
            mode = m,
            "dynamic resolution: render scale changed"
        );
    }
    s.scale
}

fn step(
    s: &mut State,
    frametime_ms: f32,
    target_ms: f32,
    gpu_busy: Option<f32>,
    min_scale: f32,
    delta: f32,
) -> bool {
    let old = s.scale;
    match gpu_busy {
        // Severe GPU overload (>15% over budget, e.g. >38.3 ms at 30 FPS): drop immediately.
        Some(busy) if busy >= 88.0 && frametime_ms > target_ms * 1.15 => {
            s.headroom = 0;
            s.over = 0;
            if s.scale > min_scale {
                s.scale = (s.scale - delta * 2.0).max(min_scale);
            }
        }
        // Moderate GPU overload (>3% over budget, e.g. >34.3 ms at 30 FPS): 2s hysteresis.
        Some(busy) if busy >= 85.0 && frametime_ms > target_ms * 1.03 => {
            s.headroom = 0;
            s.over = s.over.saturating_add(1);
            if s.over >= 2 && s.scale > min_scale {
                s.scale = (s.scale - delta).max(min_scale);
                s.over = 0;
            }
        }
        // Headroom recovery: works BOTH uncapped and under a 30/60 FPS cap
        // (under a cap, frametime_ms stays near target_ms while gpu_busy drops <= 82%).
        Some(busy) if busy <= 82.0 && frametime_ms <= target_ms * 1.02 => {
            s.over = 0;
            s.headroom = s.headroom.saturating_add(1);
            if s.headroom >= 4 && s.scale < MAX_SCALE {
                s.scale = (s.scale + delta).min(MAX_SCALE);
                s.headroom = 0;
            }
        }
        _ => {
            s.over = 0;
            s.headroom = 0;
        }
    }
    (s.scale - old).abs() > 0.0005
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_scale_has_hysteresis_and_stops_at_floor() {
        let mut s = State::default();
        for _ in 0..2 {
            step(&mut s, 36.0, 33.33, Some(95.0), 0.82, 0.03);
        }
        assert!((s.scale - 0.97).abs() < 0.001);
        for _ in 0..40 {
            step(&mut s, 36.0, 33.33, Some(95.0), 0.82, 0.03);
        }
        assert!((s.scale - 0.82).abs() < 0.001);
    }

    #[test]
    fn dynamic_scale_reacts_fast_to_severe_gpu_overload() {
        let mut s = State::default();
        assert!(step(&mut s, 44.0, 33.33, Some(99.0), 0.82, 0.03));
        assert!((s.scale - 0.94).abs() < 0.001);
    }

    #[test]
    fn dynamic_scale_does_not_drop_resolution_for_cpu_bound_samples() {
        let mut s = State::default();
        for _ in 0..20 {
            step(&mut s, 40.0, 33.33, Some(50.0), 0.82, 0.03);
        }
        assert_eq!(s.scale, MAX_SCALE);
    }

    #[test]
    fn dynamic_scale_recovers_under_30fps_cap_when_gpu_headroom_returns() {
        let mut s = State {
            scale: 0.82,
            over: 0,
            headroom: 0,
        };
        // Under a 30 FPS cap, frametime stays at 33.3 ms while GPU busy drops to 76%.
        for _ in 0..4 {
            step(&mut s, 33.3, 33.33, Some(76.0), 0.82, 0.03);
        }
        assert!((s.scale - 0.85).abs() < 0.001);
        for _ in 0..100 {
            step(&mut s, 33.3, 33.33, Some(76.0), 0.82, 0.03);
        }
        assert_eq!(s.scale, MAX_SCALE);
    }
}
