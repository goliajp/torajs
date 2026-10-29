//! The branches of a loop either family could decide.

use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::{BlockId, Function, Operand, Terminator, ValueId};

use super::defs::Defs;
use super::flag_cell::{FlagTest, flag_test};
use super::width::is_width_test;

/// The loop's flag tests (one per cell, all deciding the same way on a
/// zero cell) and its distinct width tests. Both arms of a branch must
/// lie inside the loop: an exit test is not a switch over the body.
/// A width test is decided outside the loop; a flag test reads the
/// cell inside it, so a test computed before the loop could stand for
/// a cell value the loop never sees.
pub(super) fn candidates(
    func: &Function,
    dom: &DominatorTree,
    defs: &Defs,
    body: &[BlockId],
    in_region: &[bool],
    flags_on: bool,
) -> (Vec<FlagTest>, Vec<ValueId>) {
    let mut flags: Vec<FlagTest> = Vec::new();
    let mut widths: Vec<ValueId> = Vec::new();
    for b in body {
        let Terminator::CondBr {
            cond: Operand::Value(c),
            then_blk,
            else_blk,
        } = func.blocks[b.0 as usize].term
        else {
            continue;
        };
        let both_inside = in_region[then_blk.0 as usize] && in_region[else_blk.0 as usize];
        if !both_inside || then_blk == else_blk {
            continue;
        }
        let inside = defs.block(c).is_some_and(|d| in_region[d.0 as usize]);
        if !inside {
            if is_width_test(func, defs, c) && !widths.contains(&c) {
                widths.push(c);
            }
        } else if flags_on
            && let Some(t) = flag_test(func, dom, in_region, defs, *b)
            && flags.iter().all(|f| f.cell != t.cell)
            && flags
                .first()
                .is_none_or(|f| f.fast_on_zero() == t.fast_on_zero())
        {
            flags.push(t);
        }
    }
    (flags, widths)
}
