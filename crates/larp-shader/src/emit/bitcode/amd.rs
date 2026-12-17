//! AMD RDNA 2/3/4 DXIL bitcode analyses & transforms (ported from Kelvaroq).
//!
//! - `vector_slot`: detects whether a heap descriptor index originates from a
//!   `rawBufferLoad` (VGPR) so `AmdHeapFirst` (`waveReadLaneFirst.i32`) only
//!   fires on uniform pixel-shader VGPR indices, eliminating waterfall loops.
//! - `shares_uavs` / `coherent_uavs`: exact CFG data-flow check that marks UAV
//!   handles `globallycoherent` (`1 << 14`) ONLY when a compute shader actually
//!   writes/atomics a UAV -> crosses a device/UAV barrier -> reads a UAV,
//!   unlocking RDNA 2's full L1 vector cache on the remaining ~95% of shaders
//!   without risking Frame-1 TDR hangs.

use super::{Const, Module, Op, V, for_each_operand, successors};

const UAV: i64 = 1 << 12;
const COHERENT: i64 = 1 << 14;

impl Module {
    fn intrinsic(&self, value: V) -> Option<(i64, &[V])> {
        let V::Inst(i) = value else { return None };
        let Op::Call(_, args) = &self.insts[i as usize].op else {
            return None;
        };
        Some((self.int_value(*args.first()?)?, &args[1..]))
    }

    /// True if `index` depends on a `rawBufferLoad` (opcode 139, VGPR) without
    /// already passing through `waveReadLaneFirst` (opcode 118).
    pub(crate) fn vector_slot(&self, index: V) -> bool {
        if matches!(index, V::Const(_)) || matches!(self.intrinsic(index), Some((118, _))) {
            return false;
        }
        let mut todo = vec![index];
        let mut seen = std::collections::HashSet::new();
        while let Some(v) = todo.pop() {
            let V::Inst(i) = v else { continue };
            if !seen.insert(i) {
                continue;
            }
            match self.intrinsic(v) {
                Some((93 | 139, _)) => return true,
                Some((118, _)) => continue,
                _ => for_each_operand(&self.insts[i as usize].op, |arg| todo.push(arg)),
            }
        }
        false
    }

    fn properties(&self, handle: V) -> Option<(i64, V)> {
        let (216, [_, V::Const(p)]) = self.intrinsic(handle)? else {
            return None;
        };
        let Const::Aggregate(fields) = &self.consts[*p as usize].1 else {
            return None;
        };
        Some((self.int_value(V::Const(fields[0]))?, V::Const(fields[1])))
    }

    /// Exact CFG reachability: does any path perform
    ///   UAV write / atomic -> device/UAV barrier -> UAV load/atomic?
    fn shares_uavs(&self) -> bool {
        let mut entry = vec![None; self.blocks.len()];
        let mut work = vec![(0, 0u8)];
        while let Some((b, mut state)) = work.pop() {
            if entry[b].is_some_and(|old| old >= state) {
                continue;
            }
            entry[b] = Some(state);
            for &i in &self.blocks[b].body {
                match self.intrinsic(V::Inst(i)) {
                    // bufferStore (69), textureStore (67), rawBufferStore (140)
                    Some((67 | 69 | 140, _)) => state = state.max(1),
                    // atomicBinOp (78), atomicCompareExchange (79)
                    Some((78 | 79, _)) => {
                        if state == 2 {
                            return true;
                        }
                        state = 1;
                    }
                    // barrier (80) with group sync (bit 0) + UAV/device memory fence (bits 1|2)
                    Some((80, [mode]))
                        if state == 1
                            && self
                                .int_value(*mode)
                                .is_some_and(|m| m & 1 != 0 && m & 6 != 0) =>
                    {
                        state = 2;
                    }
                    // textureLoad (66), bufferLoad (68), rawBufferLoad (139) on a UAV handle
                    Some((66 | 68 | 139, [h, ..]))
                        if state == 2 && self.properties(*h).is_some_and(|(k, _)| k & UAV != 0) =>
                    {
                        return true;
                    }
                    _ => {}
                }
            }
            for &next in successors(self.blocks[b].term).iter() {
                work.push((next, state));
            }
        }
        false
    }

    /// Mark UAV `annotateHandle` properties `globallycoherent` (`1 << 14`) ONLY
    /// when `shares_uavs()` detects real cross-barrier UAV sharing in this CS.
    pub(crate) fn coherent_uavs(&mut self) -> bool {
        if !self.func_ids.contains_key("dx.op.barrier") || !self.shares_uavs() {
            return false;
        }
        for i in 0..self.insts.len() {
            let Some((kind, info)) = self.properties(V::Inst(i as u32)) else {
                continue;
            };
            if kind & UAV == 0 {
                continue;
            }
            let Some((_, [_, properties])) = self.intrinsic(V::Inst(i as u32)) else {
                continue;
            };
            let ty = self.type_of(*properties);
            let word = self.i32((kind | COHERENT) as u32);
            let updated = self.aggregate(ty, &[word, info]);
            if let Op::Call(_, args) = &mut self.insts[i].op {
                args[2] = updated;
            }
        }
        true
    }
}
