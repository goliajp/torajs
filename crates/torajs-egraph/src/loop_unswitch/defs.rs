//! Where each value of a function is defined, from one scan into a
//! vector indexed by value id. Planning reads a definition for every
//! branch it looks at; a hash table over every instruction of the
//! function cost more than the dominator tree and the loops did.

use torajs_core::ssa::{BlockId, Function, InstKind, ValueId, visit_value_operands};

use crate::float_demote::cfg::term_operand_value;

const NONE: u32 = u32::MAX;
const MULTI: u32 = u32::MAX - 1;

pub(super) struct Defs {
    /// (block, index in it) of a value's only definition, or `NONE` /
    /// `MULTI` in the block slot
    at: Vec<(u32, u32)>,
}

impl Defs {
    pub(super) fn of(func: &Function) -> Self {
        let mut at = vec![(NONE, 0); func.values.len()];
        for (bi, block) in func.blocks.iter().enumerate() {
            for (ii, inst) in block.insts.iter().enumerate() {
                if let Some(r) = inst.result {
                    let slot = &mut at[r.0 as usize];
                    *slot = if slot.0 == NONE {
                        (bi as u32, ii as u32)
                    } else {
                        (MULTI, 0)
                    };
                }
            }
        }
        Defs { at }
    }

    fn slot(&self, v: ValueId) -> (u32, u32) {
        self.at.get(v.0 as usize).copied().unwrap_or((NONE, 0))
    }

    /// A value defined more than once: a cell φ destruction left. A
    /// value made after the scan is a fresh single def.
    pub(super) fn is_cell(&self, v: ValueId) -> bool {
        self.slot(v).0 == MULTI
    }

    /// The block of a single-def value's definition.
    pub(super) fn block(&self, v: ValueId) -> Option<BlockId> {
        let (b, _) = self.slot(v);
        (b < MULTI).then_some(BlockId(b))
    }

    /// The instruction defining a single-def value.
    pub(super) fn kind<'f>(&self, func: &'f Function, v: ValueId) -> Option<&'f InstKind> {
        let (b, i) = self.slot(v);
        (b < MULTI).then(|| &func.blocks[b as usize].insts[i as usize].kind)
    }
}

/// A single-def value the region defines and something outside it
/// reads: only one of the two loops would define it under that id.
pub(super) fn escapes(func: &Function, defs: &Defs, in_region: &[bool]) -> bool {
    let mut own = vec![false; func.values.len()];
    for block in func.blocks.iter().filter(|b| in_region[b.id.0 as usize]) {
        for r in block.insts.iter().filter_map(|i| i.result) {
            own[r.0 as usize] = !defs.is_cell(r);
        }
    }
    for block in func.blocks.iter().filter(|b| !in_region[b.id.0 as usize]) {
        let mut read = term_operand_value(&block.term).is_some_and(|v| own[v.0 as usize]);
        for inst in &block.insts {
            visit_value_operands(&inst.kind, |v| read |= own[v.0 as usize]);
        }
        if read {
            return true;
        }
    }
    false
}
