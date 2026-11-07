//! Lane bookkeeping for the linear-scan sweep — which register each
//! parameter arrives in, whether the return value may be parked in the
//! return register, and the moves that bring each parameter from its
//! lane to its final home.

use torajs_core::ssa::id_hash::HashMap;

use torajs_core::ssa::{Function, Type};

use crate::isa::Isa;
use crate::liveness::Interval;
use crate::reg::Reg;
use crate::value_map::ValueMap;

/// One value's argument lane: an argument register, or a stack slot
/// when its register class is exhausted. Stack slots number in
/// declaration order at 8 bytes each, based at the call-moment SP —
/// both sides classify the same sequence with [`classify_lanes`], so
/// caller stores and callee loads agree by construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArgLane {
    Reg(Reg),
    /// Stack slot index `j` → byte offset `j * 8` from the call SP.
    Stack(u32),
}

/// Classify a parameter / argument sequence into lanes: ints/ptrs
/// take `I::ARG`, floats `I::FP_ARG`, indexed by each class's own count
/// or, under [`Isa::ARG_BY_POSITION`], by the position in the sequence;
/// each value past its class's registers takes the next stack slot
/// (every stack arg is 8-byte-sized here, so the two classes share one
/// slot counter).
pub(crate) fn classify_lanes<I: Isa>(is_fp_seq: impl Iterator<Item = bool>) -> Vec<ArgLane> {
    let mut gpr_idx = 0usize;
    let mut fpr_idx = 0usize;
    let mut stack_slot = 0u32;
    is_fp_seq
        .enumerate()
        .map(|(pos, is_fp)| {
            let (count, exhausted) = if is_fp {
                (&mut fpr_idx, I::FP_ARG.len())
            } else {
                (&mut gpr_idx, I::ARG.len())
            };
            let idx = if I::ARG_BY_POSITION { pos } else { *count };
            if idx >= exhausted {
                let j = stack_slot;
                stack_slot += 1;
                return ArgLane::Stack(j);
            }
            *count += 1;
            if is_fp {
                ArgLane::Reg(Reg::Fpr(I::FP_ARG[idx]))
            } else {
                ArgLane::Reg(Reg::Gpr(I::ARG[idx]))
            }
        })
        .collect()
}

/// How many stack slots a sequence of lanes takes, `true` for a
/// double: those past each class's registers
/// ([`classify_lanes`]), counted without building them.
pub(crate) fn stack_slots<I: Isa>(fp: impl Iterator<Item = bool>) -> u32 {
    let (mut ints, mut fps, mut past) = (0usize, 0usize, 0u32);
    for (pos, is_fp) in fp.enumerate() {
        let (count, regs) = if is_fp {
            (&mut fps, I::FP_ARG.len())
        } else {
            (&mut ints, I::ARG.len())
        };
        let idx = if I::ARG_BY_POSITION { pos } else { *count };
        *count += 1;
        past += u32::from(idx >= regs);
    }
    past
}

/// Param lanes for the sweep — register params as `vid → Reg`, stack
/// params (past their class's `I::ARG` / `I::FP_ARG` registers) as
/// `vid → stack slot index`.
pub(crate) fn param_lanes<I: Isa>(func: &Function) -> (HashMap<u32, Reg>, HashMap<u32, u32>) {
    let is_fp_seq = func.params.iter().map(|p| {
        let ty = func
            .values
            .get(p.0 as usize)
            .map(|vi| &vi.ty)
            .expect("ValueId(param) out of bounds");
        matches!(ty, Type::F64)
    });
    let mut regs: HashMap<u32, Reg> = HashMap::default();
    let mut stack: HashMap<u32, u32> = HashMap::default();
    for (lane, &param) in classify_lanes::<I>(is_fp_seq).into_iter().zip(&func.params) {
        match lane {
            ArgLane::Reg(r) => {
                regs.insert(param.0, r);
            }
            ArgLane::Stack(j) => {
                stack.insert(param.0, j);
            }
        }
    }
    (regs, stack)
}

/// Whether the return value may be parked directly in `reg` — the
/// ISA's `RET` or `FP_RET`, the ABI sink `emit_terminator::Ret` reads
/// from.
///
/// Never when `reg` is a reserved scratch register: the emitters
/// overwrite those between any two instructions.
///
/// On AArch64 that lane is also the FIRST PARAM's. A param that doesn't
/// cross a call stays in its arg register and is never pushed onto
/// `active`, and neither is a return value parked here, so the sweep
/// cannot see the clash on its own: X0 would hold both the incoming
/// argument and the outgoing result. A callee-free body that reads its
/// parameter after the result is first written then reads the result
/// instead — `leaf_count(parents)` over a widened `number[]` put
/// `count = 0` on top of `parents`, and the next element read
/// dereferenced 0.
///
/// `false` sends the value through the general allocator instead;
/// `emit_terminator::Ret` moves it into the return register at the
/// actual ret, and that move is skipped when the source already is the
/// return register, so a value the allocator happens to place there
/// still costs nothing.
pub(crate) fn ret_lane_free<I: Isa>(
    func: &Function,
    reg: Reg,
    ret_interval: Interval,
    intervals: &HashMap<u32, Interval>,
    by_value: &ValueMap<Reg>,
) -> bool {
    !reserved_scratch::<I>(reg)
        && !func.params.iter().any(|p| {
            by_value.get(&p.0) == Some(&reg)
                && intervals
                    .get(&p.0)
                    .is_some_and(|pi| pi.start <= ret_interval.end && ret_interval.start <= pi.end)
        })
}

/// The argument registers of the parameters something reads, by
/// `weights` before copy classes fold them (a param no use reads has
/// none); empty when no parameter can arrive in reserved scratch, the
/// only case that asks.
pub(crate) fn read_arrivals<I: Isa>(
    func: &Function,
    param_arg_reg: &HashMap<u32, Reg>,
    weights: &HashMap<u32, u64>,
) -> Vec<Reg> {
    if !I::ARG_IN_RESERVED {
        return Vec::new();
    }
    (func.params.iter())
        .filter(|p| weights.contains_key(&p.0))
        .filter_map(|p| param_arg_reg.get(&p.0).copied())
        .collect()
}

/// Whether `reg` is one of the ISA's reserved scratch registers, which
/// the emitters may overwrite at any instruction: no value can stay in
/// one.
pub(crate) fn reserved_scratch<I: Isa>(reg: Reg) -> bool {
    match reg {
        Reg::Gpr(g) => I::RESERVED_OP_SCRATCH.contains(&g),
        Reg::Fpr(f) => I::FP_RESERVED_OP_SCRATCH.contains(&f),
        Reg::SpillGpr(_) | Reg::SpillFpr(_) => false,
    }
}

/// Register moves `(arg_reg, home)` and stack loads `(slot, home)` that
/// put each parameter in its home on entry.
type ParamEntries = (Vec<(Reg, Reg)>, Vec<(u32, Reg)>);

/// The entry moves of the parameters, from the post-sweep `by_value`:
/// a param the sweep parked in a callee-saved reg may later be evicted
/// to a spill slot by `spill_at_active`; the original push would still
/// `mov` to the reassigned reg while load sites read from the
/// never-written spill slot. Walking final state gives the correct
/// `(arg_reg → callee_reg | SpillGpr)` shape regardless of victim.
pub(crate) fn param_entries(
    func: &Function,
    by_value: &ValueMap<Reg>,
    param_arg_reg: &HashMap<u32, Reg>,
    stack_params: &HashMap<u32, u32>,
) -> ParamEntries {
    let mut param_entry_moves: Vec<(Reg, Reg)> = Vec::new();
    let mut stack_param_entry_loads: Vec<(u32, Reg)> = Vec::new();
    for &param in &func.params {
        let vid = param.0;
        let final_reg = *by_value
            .get(&vid)
            .expect("param must have a final assignment after sweep");
        if let Some(&slot) = stack_params.get(&vid) {
            stack_param_entry_loads.push((slot, final_reg));
            continue;
        }
        let arg_reg = *param_arg_reg
            .get(&vid)
            .expect("param must have an ABI arg register");
        if final_reg != arg_reg {
            param_entry_moves.push((arg_reg, final_reg));
        }
    }
    // Deterministic emit order (walked off func.params, but keep the
    // slot order explicit for the reader + any future map-driven walk).
    stack_param_entry_loads.sort_by_key(|&(slot, _)| slot);
    (param_entry_moves, stack_param_entry_loads)
}

#[cfg(test)]
#[path = "linear_scan_lanes_tests.rs"]
mod tests;
