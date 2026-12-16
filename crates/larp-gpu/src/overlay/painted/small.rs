//! VICE-CORE v1.9.6 — Signature Mini Telemetry Pill (F9 Small mode)
//! Sleek rounded dark-carbon glass pill with Electric Teal -> Sunset Coral
//! top accent strip, VICE badge, FPS, FG badge, frametime (ms) and 1% low.

use super::super::panels::{self, Part};
use super::canvas::{Align, Canvas};
use super::paint::Snapshot;

const REF_H: f32 = 941.0;

const BG_PILL: [u8; 3] = [10, 14, 24];
const BORDER_RIM: [u8; 3] = [44, 64, 96];
const ACCENT_TEAL: [u8; 3] = [0, 229, 200];
const ACCENT_CORAL: [u8; 3] = [255, 94, 98];
const ACCENT_GOLD: [u8; 3] = [255, 190, 76];
const TXT_WHITE: [u8; 3] = [245, 248, 255];
const TXT_MUTED: [u8; 3] = [138, 154, 184];

pub(super) fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.55)
}

pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    let k = (scale(height) * panels::scale()).clamp(0.55, 2.0);
    let mut parts: Vec<(String, i32, [u8; 3])> = vec![
        ("VICE".into(), 600, ACCENT_TEAL),
        ("·".into(), 400, BORDER_RIM),
        (format!("{:.0}", s.fps), 700, TXT_WHITE),
        ("FPS".into(), 400, TXT_MUTED),
    ];
    if s.generation.0 > 1 {
        parts.push(("FG".into(), 600, ACCENT_TEAL));
        parts.push((format!("{:.0}", s.screen_fps), 700, ACCENT_TEAL));
    }
    if panels::shows(Part::SmallDetail) {
        let ms_col = if s.frame_ms > 50.0 {
            ACCENT_CORAL
        } else if s.frame_ms > 36.5 {
            ACCENT_GOLD
        } else {
            TXT_WHITE
        };
        parts.push((format!("{:.1}", s.frame_ms), 700, ms_col));
        parts.push(("ms".into(), 400, TXT_MUTED));
        if s.counted {
            parts.push(("1%".into(), 400, TXT_MUTED));
            parts.push((format!("{:.0}", s.low1_fps), 700, TXT_WHITE));
        }
    }

    let size = 16.5;
    let pad_x = 14.0;
    let h_ref = 36.0;
    let h = (h_ref * k).ceil() as u32;

    // First pass on a wide scratch canvas to measure exact content width
    let mut measure = Canvas::new((1400.0 * k).ceil() as u32, h);
    measure.k = k;
    let mut x = pad_x + 12.0; // room for glowing status dot
    let mut xs = Vec::with_capacity(parts.len());
    for (i, (t, weight, _)) in parts.iter().enumerate() {
        if i > 0 {
            let gap = if t == "·" || parts[i - 1].0 == "·" {
                7.0
            } else if *weight >= 600 && parts[i - 1].1 == 400 && parts[i - 1].0 != "1%" {
                13.0
            } else {
                5.5
            };
            x += gap;
        }
        xs.push(x);
        let drawn_w = measure.text_clean(x * k, 0.0, size * k, *weight, TXT_WHITE, 0.0, Align::Left, t) / k;
        x += drawn_w;
    }

    let w_ref = x + pad_x;
    let w = (w_ref * k).ceil() as u32;
    let mut c = Canvas::new(w, h);
    c.k = k;

    let bg_alpha = (0.76 + 0.16 * panels::opacity()).clamp(0.64, 0.94);

    // Rounded dark-carbon glass pill + top Teal->Coral signature accent + subtle rim
    c.rounded_rect(0.0, 0.0, w_ref * k, h_ref * k, 10.0 * k, BG_PILL, bg_alpha);
    c.h_gradient(10.0 * k, 0.8 * k, (w_ref - 10.0) * k, 3.0 * k, ACCENT_TEAL, ACCENT_CORAL, 0.96);
    c.rounded_border(0.5 * k, 0.5 * k, (w_ref - 0.5) * k, (h_ref - 0.5) * k, 10.0 * k, 1.0 * k, BORDER_RIM, 0.72);

    // Glowing Teal status dot
    c.rounded_rect((pad_x) * k, (h_ref * 0.5 - 3.0) * k, (pad_x + 6.0) * k, (h_ref * 0.5 + 3.0) * k, 3.0 * k, ACCENT_TEAL, 0.96);

    for (i, (t, weight, colour)) in parts.iter().enumerate() {
        let drawn = if *weight >= 600 {
            size * super::canvas::FIGURES
        } else {
            size
        };
        let y_top = (h_ref * 0.5 - drawn * 0.58) * k;
        c.text_clean(xs[i] * k, y_top, size * k, *weight, *colour, 1.0, Align::Left, t);
    }

    c
}
