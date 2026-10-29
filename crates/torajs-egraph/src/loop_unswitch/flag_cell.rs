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
//! A loop testing several cells this way has one copy, entered when
//! every one of them takes the copy's arm at entry.
//!
//! Only this shape is taken: `%c` is `icmp eq|ne %f, 0`, every
//! definition of `%f` in the function is a copy of a flags-only mask
//! (no bit below the flags half, the same test `load_reread` caches)
//! of a header word read at offset 0, and at least one definition is
//! in the loop.

use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::{
    BinOp, BlockId, Function, IPred, InstKind, Operand, Terminator, Type, ValueId,
};

use super::defs::Defs;
use crate::float_demote::cfg::successors;

/// The decision a copy is entered on: `%cond = icmp <pred> %cell, 0`,
/// and whether its `then` outcome is the arm the copy keeps.
#[derive(Debug, Clone, Copy)]
pub(super) struct FlagTest {
    pub cond: ValueId,
    pub pred: IPred,
    pub cell: ValueId,
    pub fast_then: bool,
}

impl FlagTest {
    /// The copy runs when the cell is zero at entry (else when it is not).
    pub(super) fn fast_on_zero(&self) -> bool {
        (self.pred == IPred::Eq) == self.fast_then
    }
}

fn flags_only(k: i64) -> bool {
    k != 0 && (k as u64) & 0xffff_ffff_ffff == 0
}

const MASKED: u8 = 1;
const FLAG_WORD: u8 = 2;
const WIDTH_MASK: u8 = 4;
const FLAG_TEST: u8 = 8;
const WIDTH_TEST: u8 = 16;

/// Whether some branch of the function is on a test of either family:
/// `icmp eq|ne %x, 0` of a copy of a flags-only mask, and of a width
/// mask (`is_width`). A function with neither is not analysed. Marks go
/// in a vector by value id, made only once a mask is seen: every pass
/// over a module walks every instruction of it here.
pub(super) fn has_tests(func: &Function, is_width: impl Fn(&InstKind) -> bool) -> (bool, bool) {
    let mut marks: Vec<u8> = Vec::new();
    // a mask a test could read: a copy of a flags mask or a width mask
    let mut testable = false;
    for block in &func.blocks {
        for inst in &block.insts {
            let (mark, r) = match (&inst.kind, inst.result) {
                (InstKind::BinOp(BinOp::And, _, Operand::ConstI64(k)), Some(r)) => {
                    // the Latin-1 bit is a flags-only mask as well
                    let width = if is_width(&inst.kind) { WIDTH_MASK } else { 0 };
                    (width | if flags_only(*k) { MASKED } else { 0 }, r)
                }
                (InstKind::Copy(Type::I64, Operand::Value(m)), Some(r))
                    if !marks.is_empty() && marks[m.0 as usize] & MASKED != 0 =>
                {
                    (FLAG_WORD, r)
                }
                _ => continue,
            };
            if mark != 0 {
                if marks.is_empty() {
                    marks = vec![0; func.values.len()];
                }
                marks[r.0 as usize] |= mark;
                testable |= mark & (FLAG_WORD | WIDTH_MASK) != 0;
            }
        }
    }
    if !testable {
        return (false, false);
    }
    for block in &func.blocks {
        for inst in &block.insts {
            if let (
                InstKind::ICmp(IPred::Eq | IPred::Ne, Operand::Value(x), Operand::ConstI64(0)),
                Some(r),
            ) = (&inst.kind, inst.result)
            {
                let k = marks[x.0 as usize];
                let test = if k & FLAG_WORD != 0 { FLAG_TEST } else { 0 }
                    | if k & WIDTH_MASK != 0 { WIDTH_TEST } else { 0 };
                marks[r.0 as usize] |= test;
            }
        }
    }
    let mut found = (false, false);
    for block in &func.blocks {
        if let Terminator::CondBr {
            cond: Operand::Value(c),
            ..
        } = block.term
        {
            found.0 |= marks[c.0 as usize] & FLAG_TEST != 0;
            found.1 |= marks[c.0 as usize] & WIDTH_TEST != 0;
        }
    }
    found
}

/// The test at the end of `b`, when it is this family and one of its
/// arms holds every write of the cell the loop makes.
pub(super) fn flag_test(
    func: &Function,
    dom: &DominatorTree,
    in_region: &[bool],
    defs: &Defs,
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
    )) = defs.kind(func, c)
    else {
        return None;
    };
    let mut inside = Vec::new();
    for block in &func.blocks {
        for inst in block.insts.iter().filter(|i| i.result == Some(*cell)) {
            if !is_masked_word_copy(func, &inst.kind, defs) {
                return None;
            }
            if in_region[block.id.0 as usize] {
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
        cond: c,
        pred: *pred,
        cell: *cell,
        fast_then,
    })
}

/// `copy i64 (and (load i64 %a + 0), MASK)` with a flags-only mask.
fn is_masked_word_copy(func: &Function, kind: &InstKind, defs: &Defs) -> bool {
    let InstKind::Copy(Type::I64, Operand::Value(m)) = kind else {
        return false;
    };
    let Some(InstKind::BinOp(BinOp::And, Operand::Value(w), Operand::ConstI64(k))) =
        defs.kind(func, *m)
    else {
        return false;
    };
    flags_only(*k) && matches!(defs.kind(func, *w), Some(InstKind::Load(Type::I64, _, 0)))
}

#[cfg(test)]
mod tests;
