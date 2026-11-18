//! A measured concat whose two lengths the literals already state.

use crate::id_hash::{HashMap, HashSet};
use crate::slot_forward::{resolve, rewrite_operands};

use torajs_core::ssa::{Function, InstKind, Operand, Terminator, Type, ValueId};

/// Each of `cells` that one `copy` of a constant defines, directly or
/// through other such copies, is read as the constant, and its def
/// goes; a widening of one to f64 is a constant too, and so are its
/// readers. The interval analysis and the loop sums after this pass
/// then see `total + 17`, not a cell.
pub(super) fn forward_constants(func: &mut Function, cells: &[ValueId]) {
    let mut watched: HashSet<ValueId> = cells.iter().copied().collect();
    loop {
        let replace = constant_cells(func, &watched);
        if replace.is_empty() {
            return;
        }
        for block in func.blocks.iter_mut() {
            block
                .insts
                .retain(|inst| !inst.result.is_some_and(|r| replace.contains_key(&r)));
            for inst in block.insts.iter_mut() {
                rewrite_operands(&mut inst.kind, &replace);
                if let (Some(r), InstKind::SiToFp(Operand::ConstI64(k))) = (inst.result, &inst.kind)
                    && k.unsigned_abs() <= 1 << 53
                {
                    let k = *k as f64;
                    inst.kind = InstKind::Copy(Type::F64, Operand::ConstF64(k));
                    watched.insert(r);
                }
            }
            if let Terminator::CondBr { cond: op, .. } | Terminator::Ret(Some(op)) = &mut block.term
            {
                *op = resolve(op, &replace);
            }
        }
        watched.retain(|v| !replace.contains_key(v));
    }
}

/// The watched cells one copy of a constant defines, through copies.
fn constant_cells(func: &Function, watched: &HashSet<ValueId>) -> HashMap<ValueId, Operand> {
    let mut count: HashMap<ValueId, u32> = HashMap::default();
    let mut source: HashMap<ValueId, Operand> = HashMap::default();
    for inst in func.blocks.iter().flat_map(|b| &b.insts) {
        let Some(r) = inst.result.filter(|r| watched.contains(r)) else {
            continue;
        };
        *count.entry(r).or_default() += 1;
        if let InstKind::Copy(Type::I64 | Type::F64, op) = inst.kind {
            source.insert(r, op);
        }
    }
    source.retain(|r, _| count[r] == 1);
    source
        .keys()
        .filter_map(|&r| constant_of(r, &source).map(|k| (r, k)))
        .collect()
}

/// The constant a chain of copies from `r` ends in; a chain longer
/// than the map is a cycle of copies, which ends in nothing.
fn constant_of(r: ValueId, source: &HashMap<ValueId, Operand>) -> Option<Operand> {
    let mut cur = Operand::Value(r);
    for _ in 0..=source.len() {
        match cur {
            Operand::Value(v) => cur = *source.get(&v)?,
            k @ (Operand::ConstI64(_) | Operand::ConstF64(_)) => return Some(k),
            _ => return None,
        }
    }
    None
}
