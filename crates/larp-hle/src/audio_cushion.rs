//! VICE-CORE: Decoupled asynchronous WASAPI audio cushion & ring-buffer.
//!
//! Absorbs GPU/Frame-Generation frametime spikes (up to 40–60 ms) without
//! audible crackling by buffering PCM frames asynchronously, gently adjusting
//! playback rate (±1.5% linear interpolation) to keep fill level centered, and
//! applying a smooth fade-out instead of a hard zero-drop on extreme underruns.

use std::sync::OnceLock;

/// Default WASAPI cushion duration in milliseconds (`VICE_WASAPI_BUFFER_MS`).
pub const DEFAULT_CUSHION_MS: u32 = 40;

/// Returns the configured WASAPI audio cushion in milliseconds (clamped 20..=100 ms).
pub fn wasapi_target_buffer_ms() -> u32 {
    static MS: OnceLock<u32> = OnceLock::new();
    *MS.get_or_init(|| {
        std::env::var("VICE_WASAPI_BUFFER_MS")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(DEFAULT_CUSHION_MS)
            .clamp(20, 100)
    })
}

/// Returns the minimum WASAPI buffer duration in 100-nanosecond units (`REFERENCE_TIME`).
pub fn wasapi_min_buffer_hns() -> i64 {
    i64::from(wasapi_target_buffer_ms()) * 10_000
}

/// Asynchronous interleaved f32 PCM ring-buffer with soft time-stretching
/// and click-free underrun attenuation.
pub struct AudioCushionRing {
    channels: usize,
    sample_rate: u32,
    capacity_frames: usize,
    target_frames: usize,
    buf: Vec<f32>,
    read_pos: f64,
    write_frame: usize,
    buffered_frames: usize,
    last_frame: Vec<f32>,
    underrun_fade: f32,
}

impl AudioCushionRing {
    /// Creates a new ring-buffer sized for `cushion_ms * 2` total capacity
    /// with a nominal target fill of `cushion_ms`.
    pub fn new(sample_rate: u32, channels: usize, cushion_ms: u32) -> Self {
        let ch = channels.max(1);
        let sr = sample_rate.max(8_000);
        let target_frames = ((sr as u64 * cushion_ms.clamp(10, 120) as u64) / 1000).max(64) as usize;
        let capacity_frames = (target_frames * 3).max(256);
        Self {
            channels: ch,
            sample_rate: sr,
            capacity_frames,
            target_frames,
            buf: vec![0.0; capacity_frames * ch],
            read_pos: 0.0,
            write_frame: 0,
            buffered_frames: 0,
            last_frame: vec![0.0; ch],
            underrun_fade: 1.0,
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn buffered_frames(&self) -> usize {
        self.buffered_frames
    }

    /// Pushes interleaved PCM samples (`samples.len()` must be a multiple of `channels`).
    /// Drops oldest frames if the buffer overflows so latency never drifts unboundedly.
    pub fn push_interleaved(&mut self, samples: &[f32]) -> usize {
        let frames = samples.len() / self.channels;
        for f in 0..frames {
            if self.buffered_frames >= self.capacity_frames - 1 {
                // Advance read pointer by 1 frame to avoid overwriting unread audio.
                self.read_pos = (self.read_pos + 1.0) % (self.capacity_frames as f64);
                self.buffered_frames = self.buffered_frames.saturating_sub(1);
            }
            let dst = self.write_frame * self.channels;
            let src = f * self.channels;
            self.buf[dst..dst + self.channels].copy_from_slice(&samples[src..src + self.channels]);
            self.write_frame = (self.write_frame + 1) % self.capacity_frames;
            self.buffered_frames += 1;
        }
        frames
    }

    /// Computes the gentle playback rate (0.985..=1.015) that steers `buffered_frames`
    /// back toward `target_frames` without audible pitch distortion.
    pub fn adaptive_rate(&self) -> f64 {
        let err = (self.buffered_frames as f64 - self.target_frames as f64) / (self.target_frames as f64);
        (1.0 + err * 0.015).clamp(0.985, 1.015)
    }

    /// Reads `out.len() / channels` interleaved frames with linear interpolation
    /// (soft time-stretching) and smooth decay on underrun.
    pub fn pull_interleaved(&mut self, out: &mut [f32]) {
        let frames = out.len() / self.channels;
        let rate = self.adaptive_rate();
        for f in 0..frames {
            let dst = f * self.channels;
            if self.buffered_frames >= 2 {
                let idx0 = (self.read_pos.floor() as usize) % self.capacity_frames;
                let idx1 = (idx0 + 1) % self.capacity_frames;
                let frac = (self.read_pos - self.read_pos.floor()) as f32;
                let base0 = idx0 * self.channels;
                let base1 = idx1 * self.channels;
                // Smoothly recover gain after any prior underrun.
                self.underrun_fade = (self.underrun_fade + 0.02).min(1.0);
                for c in 0..self.channels {
                    let s = self.buf[base0 + c] * (1.0 - frac) + self.buf[base1 + c] * frac;
                    let out_s = s * self.underrun_fade;
                    out[dst + c] = out_s;
                    self.last_frame[c] = out_s;
                }
                let prev_floor = self.read_pos.floor();
                self.read_pos += rate;
                let stepped = (self.read_pos.floor() - prev_floor) as usize;
                if self.read_pos >= self.capacity_frames as f64 {
                    self.read_pos -= self.capacity_frames as f64;
                }
                self.buffered_frames = self.buffered_frames.saturating_sub(stepped);
            } else {
                // Click-free underrun fade-out instead of hard zero discontinuity.
                self.underrun_fade *= 0.94;
                for c in 0..self.channels {
                    let s = self.last_frame[c] * self.underrun_fade;
                    out[dst + c] = s;
                    self.last_frame[c] = s;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cushion_buffers_and_pulls_smoothly() {
        let mut ring = AudioCushionRing::new(48_000, 2, 40);
        let input: Vec<f32> = (0..1920 * 2).map(|i| ((i as f32) * 0.01).sin()).collect();
        ring.push_interleaved(&input);
        assert_eq!(ring.buffered_frames(), 1920);
        let mut out = vec![0.0f32; 960 * 2];
        ring.pull_interleaved(&mut out);
        assert!(ring.buffered_frames() > 900);
        assert!(out.iter().any(|&v| v.abs() > 0.1));
    }

    #[test]
    fn cushion_underrun_fades_without_nan() {
        let mut ring = AudioCushionRing::new(48_000, 2, 20);
        ring.push_interleaved(&[0.5, -0.5, 0.5, -0.5]);
        let mut out = vec![0.0f32; 128 * 2];
        ring.pull_interleaved(&mut out);
        assert!(out.iter().all(|v| v.is_finite()));
        assert!(out[out.len() - 1].abs() < 0.01);
    }

    #[test]
    fn wasapi_min_buffer_hns_is_at_least_20ms() {
        assert!(wasapi_min_buffer_hns() >= 200_000);
    }
}
