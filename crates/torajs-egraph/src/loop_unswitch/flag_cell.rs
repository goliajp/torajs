//! The second family: a branch on an array's cached flag bits.
//!
//! `load_reread` keeps a masked test of an array's flags word in a
//! cell across a loop that stores into the array, and reads the word
//! again right after each header kernel the cold arm calls:
//!
//! ```text
//! P:  %w = load i64 %a ; %m = and %w, MASK ; %f = copy i64 %m
//! B:  %c = icmp ne %f, 0
//!     cond_br %c, K, S          ; K: kernel(%a) ; re-read into %f ...
//! ```
//!
//! The cell is not loop-invariant, so the textbook condition does not
//! hold as such, but every write of it in the loop sits under the arm
//! `K` that only `B` enters. A run of the loop that enters with the
//! test taking `S` never reaches `K`, so the cell keeps its entry value
//! and the test takes `S` on every iteration (induction on the
//! iterations). That run is the copy: there `B` jumps to `S`, `K` and
//! what only it reaches go away. The loop as it was stays whole for a
//! run that enters with the bits set, and a block on every entry edge
//! evaluates the test once on the entry value. Flag tests are decided
//! before width tests, and the loop as it was is not copied for its
//! width test: only the copy is, so the cold arms are compiled once.
//!
//! Only this shape is taken: `%c` is `icmp eq|ne %f, 0`, every
//! definition of `%f` in the function is a copy of a flags-only mask
//! (no bit below the flags half, the same test `load_reread` caches)
//! of a header word read at offset 0, and at least one definition is
//! in the loop.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::{
    BinOp, BlockId, Function, IPred, InstKind, Operand, Terminator, Type, ValueId,
    visit_value_operands,
};

use crate::float_demote::cfg::{successors, term_operand_value};

/// The decision a copy is entered on: `icmp <pred> %cell, 0`, and
/// whether its `then` outcome is the arm the copy keeps.
#[derive(Debug, Clone, Copy)]
pub(super) struct FlagTest {
    pub pred: IPred,
    pub cell: ValueId,
    pub fast_then: bool,
}

fn flags_only(k: i64) -> bool {
    k != 0 && (k as u64) & 0xffff_ffff_ffff == 0
}

/// Some compare of the function tests a copy of a masked header word.
pub(super) fn has_flag_test(func: &Function) -> bool {
    let mut masked: HashSet<ValueId> = HashSet::default();
    let mut copies: HashSet<ValueId> = HashSet::default();
    for inst in func.blocks.iter().flat_map(|b| &b.insts) {
        match (&inst.kind, inst.result) {
            (InstKind::BinOp(BinOp::And, _, Operand::ConstI64(k)), Some(r)) if flags_only(*k) => {
                masked.insert(r);
            }
            (InstKind::Copy(Type::I64, Operand::Value(m)), Some(r)) if masked.contains(m) => {
                copies.insert(r);
            }
            _ => {}
        }
    }
    func.blocks.iter().flat_map(|b| &b.insts).any(|i| {
        matches!(
            i.kind,
            InstKind::ICmp(IPred::Eq | IPred::Ne, Operand::Value(f), Operand::ConstI64(0))
                if copies.contains(&f)
        )
    })
}

/// The test at the end of `b`, when it is this family and one of its
/// arms holds every write of the cell the loop makes.
pub(super) fn flag_test(
    func: &Function,
    dom: &DominatorTree,
    region: &HashSet<BlockId>,
    defs: &HashMap<ValueId, &InstKind>,
    b: BlockId,
) -> Option<FlagTest> {
    let Terminator::CondBr {
        cond: Operand::Value(c),
        then_blk,
        else_blk,
    } = func.blocks[b.0 as usize].term
    else {
        return None;
    };
    let Some(InstKind::ICmp(
        pred @ (IPred::Eq | IPred::Ne),
        Operand::Value(cell),
        Operand::ConstI64(0),
    )) = defs.get(&c)
    else {
        return None;
    };
    let mut inside = Vec::new();
    for block in &func.blocks {
        for inst in block.insts.iter().filter(|i| i.result == Some(*cell)) {
            if !is_masked_word_copy(&inst.kind, defs) {
                return None;
            }
            if region.contains(&block.id) {
                inside.push(block.id);
            }
        }
    }
    if inside.is_empty() {
        return None;
    }
    let only_from_b = |arm: BlockId| {
        func.blocks
            .iter()
            .flat_map(|blk| successors(&blk.term).map(move |s| (blk.id, s)))
            .filter(|(_, s)| *s == arm)
            .all(|(p, _)| p == b)
    };
    let holds_writes =
        |arm: BlockId| only_from_b(arm) && inside.iter().all(|d| dom.dominates(arm, *d));
    let fast_then = if holds_writes(else_blk) {
        true
    } else if holds_writes(then_blk) {
        false
    } else {
        return None;
    };
    Some(FlagTest {
        pred: *pred,
        cell: *cell,
        fast_then,
    })
}

/// `copy i64 (and (load i64 %a + 0), MASK)` with a flags-only mask.
fn is_masked_word_copy(kind: &InstKind, defs: &HashMap<ValueId, &InstKind>) -> bool {
    let InstKind::Copy(Type::I64, Operand::Value(m)) = kind else {
        return false;
    };
    let Some(InstKind::BinOp(BinOp::And, Operand::Value(w), Operand::ConstI64(k))) = defs.get(m)
    else {
        return false;
    };
    flags_only(*k) && matches!(defs.get(w), Some(InstKind::Load(Type::I64, _, 0)))
}

/// Removes the definition of `v` when nothing reads it: the copy's
/// test once its branch is folded.
pub(super) fn drop_if_unread(func: &mut Function, v: ValueId) {
    let mut read = false;
    for block in &func.blocks {
        for inst in &block.insts {
            visit_value_operands(&inst.kind, |u| read |= u == v);
        }
        read |= term_operand_value(&block.term) == Some(v);
    }
    if !read {
        for block in &mut func.blocks {
            block.insts.retain(|i| i.result != Some(v));
        }
    }
}

#[cfg(test)]
mod tests;
