//! `LARP_INTERP_HIGH_HALF` / `KOVAK_INTERP_HIGH_HALF`: 16-bit pixel
//! interpolation (`v_interp_p2_f16`) into the HIGH half of its destination
//! register (ported from Kovak `interphigh.rs`).
//!
//! Honors `op_sel[3]` (bit 14), output modifier (`omod`), and `clamp` before
//! rounding to 16 bits and writing into the selected half with the other kept.

use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;

use crate::gfx10::Fields;
use crate::ir::Program;
use crate::native::HwStage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpHigh {
    Off,
    Report,
    Live,
}

impl InterpHigh {
    pub fn name(self) -> &'static str {
        match self {
            InterpHigh::Off => "0",
            InterpHigh::Report => "report",
            InterpHigh::Live => "1",
        }
    }
}

fn parse(v: Option<&str>) -> (InterpHigh, Option<String>) {
    let Some(v) = v else {
        return (InterpHigh::Live, None);
    };
    let v = v.trim().to_ascii_lowercase();
    match v.as_str() {
        "0" | "off" => (InterpHigh::Off, None),
        "report" => (InterpHigh::Report, None),
        "" | "1" | "on" => (InterpHigh::Live, None),
        _ => (InterpHigh::Off, Some(v)),
    }
}

pub fn interp_high_half_setting() -> (InterpHigh, Option<&'static str>) {
    static SET: std::sync::OnceLock<(InterpHigh, Option<&'static str>)> = std::sync::OnceLock::new();
    *SET.get_or_init(|| {
        let v = std::env::var_os("LARP_INTERP_HIGH_HALF")
            .or_else(|| std::env::var_os("KOVAK_INTERP_HIGH_HALF"));
        let (mode, unknown) = parse(v.as_ref().map(|v| v.to_string_lossy()).as_deref());
        (mode, unknown.map(|u| &*Box::leak(u.into_boxed_str())))
    })
}

pub fn interp_high_half() -> InterpHigh {
    interp_high_half_setting().0
}

#[derive(Default, Clone, Copy)]
struct Counts {
    p2_f16: u64,
    dst_high: u64,
    clamp: u64,
    omod: u64,
    attr_high: u64,
    programs: u64,
    programs_high: u64,
}

struct Tally {
    by_stage: BTreeMap<HwStage, Counts>,
    seen: HashSet<u64>,
}

static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

pub(super) fn scan(hash: u64, stage: HwStage, p: &Program) {
    if interp_high_half() == InterpHigh::Off {
        return;
    }
    let mut t = TALLY.lock().unwrap_or_else(|e| e.into_inner());
    let t = t.get_or_insert_with(|| Tally { by_stage: BTreeMap::new(), seen: HashSet::new() });
    if !t.seen.insert(hash) {
        return;
    }
    let mut c = Counts { programs: 1, ..Counts::default() };
    for inst in p.blocks.iter().flat_map(|b| &b.insts) {
        if inst.name() != "v_interp_p2_f16" {
            continue;
        }
        let Fields::Valu(v) = &inst.fields else { continue };
        c.p2_f16 += 1;
        c.dst_high += u64::from(v.opsel >> 3 & 1 != 0);
        c.clamp += u64::from(v.clamp);
        c.omod += u64::from(v.omod != 0);
        c.attr_high += u64::from(matches!(v.src.first(), Some(crate::gfx10::Operand::Attr { high: true, .. })));
    }
    c.programs_high = u64::from(c.dst_high > 0);
    let s = t.by_stage.entry(stage).or_default();
    s.p2_f16 += c.p2_f16;
    s.dst_high += c.dst_high;
    s.clamp += c.clamp;
    s.omod += c.omod;
    s.attr_high += c.attr_high;
    s.programs += c.programs;
    s.programs_high += c.programs_high;
}

pub fn summary() -> Option<String> {
    let mode = interp_high_half();
    if mode == InterpHigh::Off {
        return None;
    }
    let t = TALLY.lock().unwrap_or_else(|e| e.into_inner());
    let stages: Vec<String> = t
        .as_ref()
        .map(|t| {
            t.by_stage
                .iter()
                .map(|(stage, c)| {
                    format!(
                        "{stage:?}: programs {} (high {}), v_interp_p2_f16 {}: op_sel[3] {}, clamp {}, omod {}",
                        c.programs, c.programs_high, c.p2_f16, c.dst_high, c.clamp, c.omod
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    Some(format!(
        "interp high half (LARP_INTERP_HIGH_HALF={}): {}",
        mode.name(),
        if stages.is_empty() { "none yet".to_owned() } else { stages.join("; ") }
    ))
}

#[cfg(test)]
mod tests {
    use super::{InterpHigh, parse};

    #[test]
    fn the_switch_parses_with_live_default() {
        assert_eq!(parse(None).0, InterpHigh::Live);
        assert_eq!(parse(Some("0")).0, InterpHigh::Off);
        assert_eq!(parse(Some("off")).0, InterpHigh::Off);
        assert_eq!(parse(Some(" Report ")).0, InterpHigh::Report);
        assert_eq!(parse(Some("1")).0, InterpHigh::Live);
        let (mode, unknown) = parse(Some("yes"));
        assert_eq!(mode, InterpHigh::Off);
        assert_eq!(unknown.as_deref(), Some("yes"));
    }
}
