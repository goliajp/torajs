//! The dead instructions a fold leaves: the compare it decided and
//! the operand chain only that compare read.

use torajs_core::ssa::{Function, InstKind, Operand, Terminator, visit_value_operands};

/// Remove pure instructions whose results are no longer read
/// anywhere (the folded compares and their operand chains). Removing
/// one frees its operands: a value whose last reader went has its pure
/// defs removed in turn, until no reader goes.
pub(super) fn sweep_dead_insts(func: &mut Function) -> u32 {
    sweep_dead(func, is_removable)
}

/// [`sweep_dead_insts`] over the kinds `removable` admits.
pub(crate) fn sweep_dead(func: &mut Function, removable: impl Fn(&InstKind) -> bool) -> u32 {
    const NONE: u32 = u32::MAX;
    let mut uses = vec![0u32; func.values.len()];
    // per value its last removable def, and per instruction (numbered
    // across the blocks in order) the removable def of the same value
    // before it: each value's removable defs as a chain
    let mut last = vec![NONE; func.values.len()];
    let mut prev: Vec<u32> = Vec::new();
    let mut kinds: Vec<&InstKind> = Vec::new();
    for block in &func.blocks {
        for inst in &block.insts {
            visit_value_operands(&inst.kind, |v| uses[v.0 as usize] += 1);
            let at = kinds.len() as u32;
            kinds.push(&inst.kind);
            prev.push(match inst.result {
                Some(r) if removable(&inst.kind) => std::mem::replace(&mut last[r.0 as usize], at),
                _ => NONE,
            });
        }
        if let Terminator::Ret(Some(Operand::Value(v)))
        | Terminator::CondBr {
            cond: Operand::Value(v),
            ..
        } = &block.term
        {
            uses[v.0 as usize] += 1;
        }
    }
    let mut work: Vec<usize> = (0..last.len())
        .filter(|&v| last[v] != NONE && uses[v] == 0)
        .collect();
    let mut dead = vec![false; kinds.len()];
    let mut removed = 0u32;
    while let Some(v) = work.pop() {
        let mut i = last[v];
        while i != NONE {
            if !std::mem::replace(&mut dead[i as usize], true) {
                removed += 1;
                visit_value_operands(kinds[i as usize], |w| {
                    uses[w.0 as usize] -= 1;
                    if uses[w.0 as usize] == 0 {
                        work.push(w.0 as usize);
                    }
                });
            }
            i = prev[i as usize];
        }
    }
    if removed > 0 {
        let mut i = 0;
        for block in func.blocks.iter_mut() {
            block.insts.retain(|_| {
                i += 1;
                !dead[i - 1]
            });
        }
    }
    removed
}

/// Side-effect-free kinds safe to drop when unused. Calls, memory
/// ops, allocas and reference mints stay.
pub(crate) fn is_removable(kind: &InstKind) -> bool {
    matches!(
        kind,
        InstKind::BinOp(..)
            | InstKind::ICmp(..)
            | InstKind::FCmp(..)
            | InstKind::Copy(..)
            | InstKind::Identity(_)
            | InstKind::Neg(_)
            | InstKind::Ctpop(_)
            | InstKind::Cttz(_)
            | InstKind::Select(..)
            | InstKind::ZExtBoolToI64(_)
            | InstKind::ZExtI32ToI64(_)
            | InstKind::TruncI64ToBool(_)
            | InstKind::SiToFp(_)
            | InstKind::FpToSi(_)
            | InstKind::FpToInt32(_)
            | InstKind::BitCastF64ToI64(_)
            | InstKind::BitCastI64ToF64(_)
    )
}
