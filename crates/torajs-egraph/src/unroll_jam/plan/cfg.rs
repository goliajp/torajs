//! The block graph facts the plan reads: predecessors, def sites and use
//! counts, and the successor and value of a terminator.

use crate::id_hash::HashMap;

use torajs_core::ssa::loop_analysis::{LoopAnalysis, NaturalLoop};
use torajs_core::ssa::{
    BlockId, Function, InstKind, Operand, Terminator, ValueId, visit_value_operands,
};

pub(in crate::unroll_jam) struct Ctx {
    pub(in crate::unroll_jam) preds: HashMap<BlockId, Vec<BlockId>>,
    /// Every def site of each value.
    pub(in crate::unroll_jam) defs: HashMap<ValueId, Vec<(BlockId, usize)>>,
    pub(in crate::unroll_jam) uses: HashMap<ValueId, u32>,
    /// The target lowers vector nodes (`TargetFacts::vectors`), so a
    /// masked group may pack its steps into them.
    pub(in crate::unroll_jam) vectors: bool,
}

pub(super) fn context(func: &Function, vectors: bool) -> Ctx {
    let mut ctx = Ctx {
        preds: HashMap::default(),
        defs: HashMap::default(),
        uses: HashMap::default(),
        vectors,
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

/// The block shape `plan_loop` asks of `l` before it reads any def
/// or use: an outer loop around exactly one inner loop, one latch that
/// branches straight back, and a header that leaves on a compare it
/// defines.
pub(super) fn outer_shape(func: &Function, la: &LoopAnalysis, l: &NaturalLoop) -> bool {
    let h = l.header;
    let [latch] = *l.back_edge_sources.as_slice() else {
        return false;
    };
    if latch == h || !matches!(blk(func, latch).term, Terminator::Br(t) if t == h) {
        return false;
    }
    let Terminator::CondBr {
        cond: Operand::Value(c),
        then_blk,
        else_blk,
    } = blk(func, h).term
    else {
        return false;
    };
    if l.contains(&then_blk) == l.contains(&else_blk) {
        return false;
    }
    let compares = blk(func, h)
        .insts
        .iter()
        .any(|i| i.result == Some(c) && matches!(i.kind, InstKind::ICmp(..)));
    let inner = la
        .loops()
        .iter()
        .filter(|o| o.header != h && l.contains(&o.header))
        .count();
    compares && inner == 1
}
