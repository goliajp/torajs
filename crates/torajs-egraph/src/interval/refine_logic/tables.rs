//! The per-block tables `Logic` reads, each block's part a slice of
//! one vector: its predecessors, and the multi-def values it writes
//! with the last def of each.

use torajs_core::ssa::{BlockId, Function, InstKind, Operand, Terminator, ValueId};

pub(super) struct BlockTables {
    /// block `b`'s predecessors are `preds[pred_start[b]..pred_start[b + 1]]`,
    /// one per edge, in block order
    pred_start: Vec<u32>,
    preds: Vec<BlockId>,
    /// block `b`'s writes are `writes[write_start[b]..write_start[b + 1]]`,
    /// sorted by value, the defs of one value in layout order; `Some(op)`
    /// when the def is a copy of `op`
    write_start: Vec<u32>,
    writes: Vec<(ValueId, Option<Operand>)>,
}

impl BlockTables {
    /// `single` tells the single-def values, which are no block's writes.
    pub(super) fn new(func: &Function, single: impl Fn(ValueId) -> bool) -> Self {
        let n = func.blocks.len();
        let mut pred_start = vec![0u32; n + 1];
        let mut write_start = vec![0u32; n + 1];
        for block in &func.blocks {
            for s in targets(&block.term) {
                pred_start[s.0 as usize + 1] += 1;
            }
            let written = block
                .insts
                .iter()
                .filter(|i| i.result.is_some_and(|r| !single(r)))
                .count();
            write_start[block.id.0 as usize + 1] += written as u32;
        }
        for b in 0..n {
            pred_start[b + 1] += pred_start[b];
            write_start[b + 1] += write_start[b];
        }
        let mut preds = vec![BlockId(0); pred_start[n] as usize];
        let mut writes = Vec::with_capacity(write_start[n] as usize);
        let mut fill = pred_start.clone();
        for block in &func.blocks {
            for s in targets(&block.term) {
                let at = &mut fill[s.0 as usize];
                preds[*at as usize] = block.id;
                *at += 1;
            }
        }
        // blocks are dense positions, so layout order fills the writes
        // block by block
        for block in &func.blocks {
            let from = writes.len();
            for inst in &block.insts {
                let Some(r) = inst.result.filter(|r| !single(*r)) else {
                    continue;
                };
                let copied = match &inst.kind {
                    InstKind::Copy(_, op) | InstKind::Identity(op) => Some(*op),
                    _ => None,
                };
                writes.push((r, copied));
            }
            writes[from..].sort_by_key(|(v, _)| v.0);
        }
        Self {
            pred_start,
            preds,
            write_start,
            writes,
        }
    }

    /// The blocks `b` is entered from, one per edge.
    pub(super) fn preds(&self, b: usize) -> &[BlockId] {
        &self.preds[self.pred_start[b] as usize..self.pred_start[b + 1] as usize]
    }

    /// Whether block `b` writes the multi-def value `v`.
    pub(super) fn writes(&self, b: usize, v: ValueId) -> bool {
        self.last_def(b, v).is_some()
    }

    /// Block `b`'s last def of `v`, `Some(op)` when it copies `op`;
    /// `None` when `b` does not write `v`.
    pub(super) fn last_def(&self, b: usize, v: ValueId) -> Option<Option<Operand>> {
        let ws = &self.writes[self.write_start[b] as usize..self.write_start[b + 1] as usize];
        let end = ws.partition_point(|(w, _)| w.0 <= v.0);
        ws[..end].last().filter(|(w, _)| *w == v).map(|(_, op)| *op)
    }
}

/// The blocks a terminator branches to, one per edge.
fn targets(term: &Terminator) -> impl Iterator<Item = BlockId> {
    let (a, b) = match term {
        Terminator::Br(t) => (Some(*t), None),
        Terminator::CondBr {
            then_blk, else_blk, ..
        } => (Some(*then_blk), Some(*else_blk)),
        _ => (None, None),
    };
    a.into_iter().chain(b)
}
