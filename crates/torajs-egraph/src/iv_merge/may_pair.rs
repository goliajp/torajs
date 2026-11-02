//! The cheap test in front of the merge planner.

use crate::id_hash::HashMap;

use torajs_core::ssa::{BinOp, Function, InstKind, Operand, ValueId};

/// Whether two cells of `func` are stepped as `t = c + k; c = copy t`
/// by the same `k` in the same block: every pair `find_merge` can
/// plan is two such cells, and finding none costs no index of the
/// function's defs and uses.
pub(super) fn may_pair(func: &Function) -> bool {
    let mut adds: HashMap<ValueId, (ValueId, i64)> = HashMap::default();
    for inst in func.blocks.iter().flat_map(|b| &b.insts) {
        if let (
            Some(t),
            InstKind::BinOp(BinOp::Add, Operand::Value(c), Operand::ConstI64(k))
            | InstKind::BinOp(BinOp::Add, Operand::ConstI64(k), Operand::Value(c)),
        ) = (inst.result, &inst.kind)
        {
            adds.insert(t, (*c, *k));
        }
    }
    if adds.len() < 2 {
        return false;
    }
    let mut steps: HashMap<(usize, i64), ValueId> = HashMap::default();
    for (bi, block) in func.blocks.iter().enumerate() {
        for inst in &block.insts {
            let (Some(c), InstKind::Copy(_, Operand::Value(t))) = (inst.result, &inst.kind) else {
                continue;
            };
            let Some(&(cell, k)) = adds.get(t) else {
                continue;
            };
            if cell != c {
                continue;
            }
            match steps.insert((bi, k), c) {
                Some(other) if other != c => return true,
                _ => {}
            }
        }
    }
    false
}
