//! The dead instructions a fold leaves: the compare it decided and
//! the operand chain only that compare read.

use crate::id_hash::HashMap;

use torajs_core::ssa::{Function, InstKind, Operand, Terminator, ValueId, visit_value_operands};

/// Remove pure instructions whose results are no longer read
/// anywhere (the folded compares and their operand chains). Fixpoint
/// loop — removing a compare frees its operands.
pub(super) fn sweep_dead_insts(func: &mut Function) -> u32 {
    let mut removed = 0u32;
    loop {
        let mut uses: HashMap<ValueId, u32> = HashMap::default();
        let mut bump = |v: ValueId| *uses.entry(v).or_insert(0) += 1;
        for block in &func.blocks {
            for inst in &block.insts {
                visit_value_operands(&inst.kind, &mut bump);
            }
            match &block.term {
                Terminator::Ret(Some(Operand::Value(v))) => bump(*v),
                Terminator::CondBr {
                    cond: Operand::Value(v),
                    ..
                } => bump(*v),
                _ => {}
            }
        }
        let mut changed = false;
        for block in func.blocks.iter_mut() {
            block.insts.retain(|inst| {
                let dead = matches!(inst.result, Some(r) if !uses.contains_key(&r))
                    && is_removable(&inst.kind);
                if dead {
                    removed += 1;
                    changed = true;
                }
                !dead
            });
        }
        if !changed {
            return removed;
        }
    }
}

/// Side-effect-free kinds safe to drop when unused. Calls, memory
/// ops, allocas and reference mints stay.
fn is_removable(kind: &InstKind) -> bool {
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
