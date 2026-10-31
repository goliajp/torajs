//! The block graph facts the plan reads: predecessors, def sites and use
//! counts, and the successor and value of a terminator.

use crate::id_hash::HashMap;

use torajs_core::ssa::{BlockId, Function, Operand, Terminator, ValueId, visit_value_operands};

pub(in crate::unroll_jam) struct Ctx {
    pub(in crate::unroll_jam) preds: HashMap<BlockId, Vec<BlockId>>,
    /// Every def site of each value.
    pub(in crate::unroll_jam) defs: HashMap<ValueId, Vec<(BlockId, usize)>>,
    pub(in crate::unroll_jam) uses: HashMap<ValueId, u32>,
}

pub(super) fn context(func: &Function) -> Ctx {
    let mut ctx = Ctx {
        preds: HashMap::default(),
        defs: HashMap::default(),
        uses: HashMap::default(),
    };
    for block in &func.blocks {
        for s in successors(&block.term) {
            ctx.preds.entry(s).or_default().push(block.id);
        }
        for (i, inst) in block.insts.iter().enumerate() {
            if let Some(r) = inst.result {
                ctx.defs.entry(r).or_default().push((block.id, i));
            }
            visit_value_operands(&inst.kind, |v| *ctx.uses.entry(v).or_insert(0) += 1);
        }
        if let Some(v) = term_value(&block.term) {
            *ctx.uses.entry(v).or_insert(0) += 1;
        }
    }
    ctx
}

pub(in crate::unroll_jam) fn successors(term: &Terminator) -> Vec<BlockId> {
    match term {
        Terminator::Br(t) => vec![*t],
        Terminator::CondBr {
            then_blk, else_blk, ..
        } => vec![*then_blk, *else_blk],
        Terminator::Ret(_) | Terminator::Unreachable => vec![],
    }
}

pub(in crate::unroll_jam) fn term_value(term: &Terminator) -> Option<ValueId> {
    match term {
        Terminator::CondBr {
            cond: Operand::Value(v),
            ..
        }
        | Terminator::Ret(Some(Operand::Value(v))) => Some(*v),
        _ => None,
    }
}

pub(in crate::unroll_jam) fn blk(func: &Function, b: BlockId) -> &torajs_core::ssa::Block {
    &func.blocks[b.0 as usize]
}
