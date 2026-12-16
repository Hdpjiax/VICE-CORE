//! VICE-CORE v1.9.3 — Modern anti-aliased GDI Medium Performance HUD (F9)
//! Renders a translucent rounded dark-carbon glass telemetry card with:
//! - Big FPS hero + Frame Generation badge + frametime (ms)
//! - Smooth color-graded frametime graph in a dark recessed chart well
//! - 1% Low / 0.1% Low / Longest metric chips
//! - GPU utilization bar, System & Process RAM bar, and segmented VRAM bar
//! - Compact VRAM pool breakdown & Pipelines count

use super::super::panels;
use super::canvas::{Align, Canvas};

const REF_H: f32 = 1080.0;

// Vice Carbon & Sunset Telemetry palette
const BG_CARD: [u8; 3] = [10, 13, 22];
const BG_CHIP: [u8; 3] = [17, 23, 38];
const BG_WELL: [u8; 3] = [6, 9, 15];
const BORDER_RIM: [u8; 3] = [44, 62, 92];
const TRACK_BG: [u8; 3] = [26, 35, 56];

const ACCENT_TEAL: [u8; 3] = [0, 229, 200];
const ACCENT_CORAL: [u8; 3] = [255, 94, 98];
const ACCENT_GOLD: [u8; 3] = [255, 190, 76];
const ACCENT_BLUE: [u8; 3] = [86, 178, 255];

const TXT_BRIGHT: [u8; 3] = [245, 248, 255];
const TXT_MAIN: [u8; 3] = [212, 222, 240];
const TXT_MUTED: [u8; 3] = [132, 148, 178];

#[derive(Clone)]
pub(crate) struct MediumSnapshot {
    pub fps: Option<f32>,
    pub fg_fps: Option<f64>,
    pub frame_ms: Option<f32>,
    pub times: Vec<f32>,
    pub low1_ms: Option<f32>,
    pub low01_ms: Option<f32>,
    pub longest_ms: Option<f32>,
    pub gpu_busy: Option<f32>,
    pub gpu_copied_mb: Option<f32>,
    pub proc_ram_gb: f64,
    pub sys_ram_used_gb: f64,
    pub sys_ram_total_gb: f64,
    pub vram_used_gb: Option<f64>,
    pub vram_budget_gb: Option<f64>,
    pub shared_vram: Option<(f64, f64)>,
    pub pools: Vec<(String, u64, [u8; 3])>,
    pub pipelines: u64,
    pub compiling: Option<(u64, u64)>,
}

/// Query total & used physical RAM via Windows `GlobalMemoryStatusEx`.
pub(crate) fn system_ram_gb() -> (f64, f64) {
    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    }
    let mut st = MemoryStatusEx {
        dw_length: size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    // SAFETY: `dw_length` is initialized to the exact struct size.
    if unsafe { GlobalMemoryStatusEx(&mut st) } != 0 && st.ull_total_phys > 0 {
        let total = st.ull_total_phys as f64 / (1024.0 * 1024.0 * 1024.0);
        let used = st.ull_total_phys.saturating_sub(st.ull_avail_phys) as f64 / (1024.0 * 1024.0 * 1024.0);
        (used, total)
    } else {
        (0.0, 0.0)
    }
}

fn fmt_size(bytes: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    if bytes >= (1000.0 * MIB) as u64 {
        format!("{:.1} GB", bytes as f64 / GIB)
    } else {
        format!("{:.0} MB", bytes as f64 / MIB)
    }
}

pub(crate) fn paint(s: &MediumSnapshot, screen_h: u32) -> (u32, u32, Vec<[u8; 4]>) {
    let k = ((screen_h as f32 / REF_H).max(0.65) * panels::scale()).clamp(0.65, 2.0);
    let pad = 14.0;
    let card_w = 334.0;

    let max_pools = s.pools.len().min(5);
    let mut card_h = 266.0; // Header + Graph + 3 chips + GPU + RAM + VRAM
    if s.vram_used_gb.is_some() {
        card_h += 38.0;
    }
    if max_pools > 0 {
        card_h += 10.0 + max_pools as f32 * 18.0;
    }
    if s.shared_vram.is_some() {
        card_h += 18.0;
    }
    card_h += 24.0; // Pipelines footer

    let pw = (card_w * k).ceil() as u32;
    let ph = (card_h * k).ceil() as u32;
    let mut c = Canvas::new(pw, ph);
    c.k = k;

    let bg_alpha = (0.76 + 0.16 * panels::opacity()).clamp(0.62, 0.94);

    // 1. Rounded dark-carbon glass card + subtle rim + top Teal->Coral signature accent
    c.rounded_rect(0.0, 0.0, card_w * k, card_h * k, 12.0 * k, BG_CARD, bg_alpha);
    c.h_gradient(12.0 * k, 1.0 * k, (card_w - 12.0) * k, 3.5 * k, ACCENT_TEAL, ACCENT_CORAL, 0.96);
    c.rounded_border(0.5 * k, 0.5 * k, (card_w - 0.5) * k, (card_h - 0.5) * k, 12.0 * k, 1.0 * k, BORDER_RIM, 0.72);

    let mut y = 11.0;

    // 2. Top Header: VICE-CORE tag + FPS Hero + FG Badge + Frametime
    c.text_clean(pad * k, y * k, 10.5 * k, 600, ACCENT_TEAL, 0.95, Align::Left, "VICE-CORE");
    c.text_clean((card_w - pad) * k, y * k, 10.5 * k, 400, TXT_MUTED, 0.85, Align::Right, "TELEMETRY");
    y += 16.0;

    let fps_str = s.fps.map_or_else(|| "--".to_owned(), |v| format!("{v:.0}"));
    let fps_w = c.text_clean(pad * k, (y - 3.0) * k, 32.0 * k, 700, TXT_BRIGHT, 1.0, Align::Left, &fps_str) / k;
    let mut hx = pad + fps_w + 6.0;
    c.text_clean(hx * k, (y + 11.0) * k, 12.0 * k, 400, TXT_MUTED, 0.95, Align::Left, "FPS");
    hx += 28.0;

    if let Some(fg) = s.fg_fps {
        let fg_label = format!("FG {fg:.0}");
        let pill_w = 54.0;
        c.rounded_rect(hx * k, (y + 6.0) * k, (hx + pill_w) * k, (y + 24.0) * k, 5.0 * k, ACCENT_TEAL, 0.18);
        c.rounded_border(hx * k, (y + 6.0) * k, (hx + pill_w) * k, (y + 24.0) * k, 5.0 * k, 1.0 * k, ACCENT_TEAL, 0.55);
        c.text_clean((hx + pill_w * 0.5) * k, (y + 8.5) * k, 11.5 * k, 600, ACCENT_TEAL, 1.0, Align::Center, &fg_label);
    }

    let ms_str = s.frame_ms.map_or_else(|| "-- ms".to_owned(), |v| format!("{v:.1} ms"));
    let ms_col = match s.frame_ms {
        Some(ms) if ms > 50.0 => ACCENT_CORAL,
        Some(ms) if ms > 36.5 => ACCENT_GOLD,
        _ => ACCENT_TEAL,
    };
    c.text_clean((card_w - pad) * k, (y + 6.0) * k, 18.0 * k, 600, ms_col, 1.0, Align::Right, &ms_str);
    y += 35.0;

    // 3. Frametime Graph Well
    let gw = card_w - pad * 2.0;
    let gh = 42.0;
    c.rounded_rect(pad * k, y * k, (pad + gw) * k, (y + gh) * k, 7.0 * k, BG_WELL, 0.88);
    c.rounded_border(pad * k, y * k, (pad + gw) * k, (y + gh) * k, 7.0 * k, 1.0 * k, BORDER_RIM, 0.40);

    // 33.3ms reference line
    let longest = s.times.iter().copied().fold(0.0f32, f32::max);
    let top_ms = longest.max(45.0).min(120.0);
    let ref_y = y + gh - 3.0 - ((33.33 / top_ms).clamp(0.0, 1.0) * (gh - 8.0));
    c.h_gradient((pad + 4.0) * k, ref_y * k, (pad + gw - 4.0) * k, (ref_y + 1.0) * k, BORDER_RIM, BORDER_RIM, 0.45);

    if !s.times.is_empty() {
        let mut sorted = s.times.clone();
        sorted.sort_by(f32::total_cmp);
        let median = sorted.get(sorted.len() / 2).copied().unwrap_or(33.3);
        let inner_w = gw - 10.0;
        let slot = 3.0;
        let max_bars = (inner_w / slot) as usize;
        let shown = s.times.len().min(max_bars);
        let start = s.times.len() - shown;
        let mut bx = pad + gw - 5.0 - shown as f32 * slot;
        for &ms in &s.times[start..] {
            let frac = (ms / top_ms).clamp(0.04, 1.0);
            let bh = frac * (gh - 8.0);
            let col = if ms > 50.0 || ms > 2.0 * median {
                ACCENT_CORAL
            } else if ms > 36.5 || ms > 1.35 * median {
                ACCENT_GOLD
            } else {
                ACCENT_TEAL
            };
            c.rounded_rect(bx * k, (y + gh - 3.0 - bh) * k, (bx + 2.0) * k, (y + gh - 3.0) * k, 0.8 * k, col, 0.92);
            bx += slot;
        }
    }
    y += gh + 9.0;

    // 4. 3-Column Metric Chips (1% Min | 0.1% Min | Max)
    let gap = 7.0;
    let chip_w = (gw - gap * 2.0) / 3.0;
    let chip_h = 34.0;
    let fmt_low = |ms: Option<f32>| match ms {
        Some(m) if m > 0.0 => format!("{:.0} fps", 1000.0 / m),
        _ => "--".to_owned(),
    };
    let chips = [
        ("1% MIN", fmt_low(s.low1_ms), ACCENT_TEAL),
        ("0.1% MIN", fmt_low(s.low01_ms), ACCENT_BLUE),
        ("MAX", s.longest_ms.map_or_else(|| "--".to_owned(), |m| format!("{m:.0} ms")), ACCENT_GOLD),
    ];
    for (i, (lbl, val, col)) in chips.iter().enumerate() {
        let cx = pad + i as f32 * (chip_w + gap);
        c.rounded_rect(cx * k, y * k, (cx + chip_w) * k, (y + chip_h) * k, 7.0 * k, BG_CHIP, 0.85);
        c.rounded_border(cx * k, y * k, (cx + chip_w) * k, (y + chip_h) * k, 7.0 * k, 1.0 * k, BORDER_RIM, 0.35);
        c.text_clean((cx + 7.0) * k, (y + 3.5) * k, 9.5 * k, 400, TXT_MUTED, 0.9, Align::Left, lbl);
        c.text_clean((cx + 7.0) * k, (y + 15.5) * k, 13.0 * k, 600, *col, 1.0, Align::Left, val);
    }
    y += chip_h + 11.0;

    // Helper for sleek labeled progress bar rows
    let draw_bar_row = |c: &mut Canvas, y: f32, label: &str, right_val: &str, frac: f32, col: [u8; 3]| {
        c.text_clean(pad * k, y * k, 11.5 * k, 600, TXT_MUTED, 0.95, Align::Left, label);
        c.text_clean((card_w - pad) * k, y * k, 11.5 * k, 600, TXT_BRIGHT, 1.0, Align::Right, right_val);
        let by = y + 17.0;
        c.rounded_rect(pad * k, by * k, (pad + gw) * k, (by + 5.5) * k, 2.75 * k, TRACK_BG, 0.92);
        let fw = (gw * frac.clamp(0.0, 1.0)).max(if frac > 0.0 { 4.0 } else { 0.0 });
        if fw > 0.0 {
            c.rounded_rect(pad * k, by * k, (pad + fw) * k, (by + 5.5) * k, 2.75 * k, col, 0.95);
        }
    };

    // 5. GPU Row
    let gpu_pct = s.gpu_busy.unwrap_or(0.0).clamp(0.0, 100.0);
    let gpu_val = match (s.gpu_busy, s.gpu_copied_mb) {
        (Some(b), Some(mb)) => format!("{b:.0}%  ({mb:.0} MB/f)"),
        (Some(b), None) => format!("{b:.0}%"),
        _ => "--".to_owned(),
    };
    let gpu_col = if gpu_pct > 96.0 { ACCENT_GOLD } else { ACCENT_TEAL };
    draw_bar_row(&mut c, y, "GPU", &gpu_val, gpu_pct / 100.0, gpu_col);
    y += 30.0;

    // 6. RAM Row (System Used / Total + Process Commit)
    let (ram_val, ram_frac) = if s.sys_ram_total_gb > 0.1 {
        (
            format!("{:.1} / {:.0} GB  (Juego {:.1})", s.sys_ram_used_gb, s.sys_ram_total_gb, s.proc_ram_gb),
            (s.sys_ram_used_gb / s.sys_ram_total_gb) as f32,
        )
    } else {
        (format!("Juego {:.1} GB", s.proc_ram_gb), 0.35)
    };
    let ram_col = if ram_frac > 0.88 { ACCENT_CORAL } else if ram_frac > 0.75 { ACCENT_GOLD } else { ACCENT_BLUE };
    draw_bar_row(&mut c, y, "RAM", &ram_val, ram_frac, ram_col);
    y += 30.0;

    // 7. VRAM Row + Segmented Pool Bar
    if let (Some(used), Some(budget)) = (s.vram_used_gb, s.vram_budget_gb) {
        let vram_frac = if budget > 0.01 { (used / budget) as f32 } else { 0.0 };
        let vram_col = if vram_frac > 0.92 { ACCENT_CORAL } else if vram_frac > 0.80 { ACCENT_GOLD } else { ACCENT_TEAL };
        let vram_val = format!("{used:.1} / {budget:.1} GB");
        c.text_clean(pad * k, y * k, 11.5 * k, 600, TXT_MUTED, 0.95, Align::Left, "VRAM");
        c.text_clean((card_w - pad) * k, y * k, 11.5 * k, 600, vram_col, 1.0, Align::Right, &vram_val);
        let by = y + 17.0;
        c.rounded_rect(pad * k, by * k, (pad + gw) * k, (by + 6.0) * k, 3.0 * k, TRACK_BG, 0.92);
        let total_b = (budget * 1024.0 * 1024.0 * 1024.0).max(1.0);
        let mut sx = pad;
        for &(_, bytes, col) in &s.pools {
            let sw = (bytes as f64 / total_b) as f32 * gw;
            if sw >= 1.5 && sx < pad + gw {
                let end = (sx + sw).min(pad + gw);
                c.rounded_rect(sx * k, by * k, end * k, (by + 6.0) * k, 2.0 * k, col, 0.95);
                sx = end;
            }
        }
        y += 32.0;
    }

    // 8. Top VRAM Pools (compact dot legend)
    if max_pools > 0 {
        c.h_gradient(pad * k, y * k, (pad + gw) * k, (y + 1.0) * k, BORDER_RIM, BORDER_RIM, 0.4);
        y += 7.0;
        for (name, bytes, col) in s.pools.iter().take(max_pools) {
            c.rounded_rect(pad * k, (y + 4.5) * k, (pad + 6.0) * k, (y + 10.5) * k, 3.0 * k, *col, 0.95);
            c.text_clean((pad + 11.0) * k, y * k, 10.5 * k, 400, TXT_MAIN, 0.92, Align::Left, name);
            c.text_clean((card_w - pad) * k, y * k, 10.5 * k, 600, TXT_BRIGHT, 0.92, Align::Right, &fmt_size(*bytes));
            y += 18.0;
        }
    }

    if let Some((sh_used, sh_bud)) = s.shared_vram {
        c.text_clean(pad * k, y * k, 10.5 * k, 400, TXT_MUTED, 0.9, Align::Left, "VRAM Compartida");
        c.text_clean((card_w - pad) * k, y * k, 10.5 * k, 600, ACCENT_GOLD, 0.95, Align::Right, &format!("{sh_used:.1} / {sh_bud:.1} GB"));
        y += 18.0;
    }

    // 9. Pipelines Footer
    y += 3.0;
    c.h_gradient(pad * k, y * k, (pad + gw) * k, (y + 1.0) * k, BORDER_RIM, BORDER_RIM, 0.4);
    y += 6.0;
    c.text_clean(pad * k, y * k, 10.5 * k, 400, TXT_MUTED, 0.9, Align::Left, "Pipelines");
    let pipe_str = match s.compiling {
        Some((m, q)) => format!("{}  (+{m} / {q})", s.pipelines),
        None => format!("{}", s.pipelines),
    };
    c.text_clean((card_w - pad) * k, y * k, 10.5 * k, 600, ACCENT_TEAL, 0.95, Align::Right, &pipe_str);

    // Convert premultiplied RGBA to straight RGBA for overlay GPU blender
    let straight = c
        .px
        .chunks_exact(4)
        .map(|p| {
            let a = p[3];
            if a == 0 {
                [0, 0, 0, 0]
            } else {
                let un = |v: u8| ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
                [un(p[0]), un(p[1]), un(p[2]), a]
            }
        })
        .collect();
    (pw, ph, straight)
}
