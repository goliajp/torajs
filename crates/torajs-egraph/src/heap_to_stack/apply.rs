//! The rewrite of the candidates [`super`] kept: each allocation
//! becomes a frame cell, the calls on it go, and the comparisons of
//! the cell with anything else fold. Moved out whole.

use crate::id_hash::HashMap;

use torajs_core::ssa::{Function, IPred, InstKind, Operand, Terminator, ValueId};

use crate::slot_forward::{resolve, rewrite_operands};

use super::{Fids, HeapToStackStats};

pub(super) fn apply(
    func: &mut Function,
    cands: &HashMap<ValueId, i64>,
    owner: &HashMap<ValueId, ValueId>,
    fids: &Fids,
    stats: &mut HeapToStackStats,
) {
    let own = |op: &Operand| match op {
        Operand::Value(v) => owner.get(v).copied(),
        _ => None,
    };
    let is_cand = |op: &Operand| matches!(op, Operand::Value(v) if cands.contains_key(v));
    // the candidate itself against anything that does not name it: a
    // fresh frame cell equals no other pointer; an alias may be null
    let folds = |a: &Operand, b: &Operand| is_cand(a) && own(b) != own(a);
    let mut replace: HashMap<ValueId, Operand> = HashMap::default();
    for block in func.blocks.iter_mut() {
        block.insts.retain_mut(|inst| match &inst.kind {
            InstKind::Call(f, args) if f.fid() == fids.alloc => {
                if let (Some(r), [Operand::ConstI64(n)]) = (inst.result, args.as_slice())
                    && cands.contains_key(&r)
                {
                    inst.kind = InstKind::AllocaBytes(*n as u64);
                    stats.promoted += 1;
                }
                true
            }
            InstKind::Call(_, args) if args.first().is_some_and(|a| own(a).is_some()) => {
                if let Some(r) = inst.result {
                    replace.insert(r, Operand::ConstI64(1));
                }
                stats.calls_removed += 1;
                false
            }
            InstKind::ICmp(pred, a, b) if folds(a, b) || folds(b, a) => {
                if let Some(r) = inst.result {
                    replace.insert(r, Operand::ConstBool(*pred == IPred::Ne));
                }
                stats.cmps_folded += 1;
                false
            }
            _ => true,
        });
    }
    if replace.is_empty() {
        return;
    }
    for block in func.blocks.iter_mut() {
        for inst in block.insts.iter_mut() {
            rewrite_operands(&mut inst.kind, &replace);
        }
        match &mut block.term {
            Terminator::Ret(Some(op)) => *op = resolve(op, &replace),
            Terminator::CondBr { cond, .. } => *cond = resolve(cond, &replace),
            _ => {}
        }
    }
}
