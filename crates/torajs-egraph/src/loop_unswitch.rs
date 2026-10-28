//! Loop unswitching on a string's encoding bit — the textbook
//! transform (Muchnick §14.1 "unswitching"; LLVM `SimpleLoopUnswitch`)
//! narrowed to one family of conditions.
//!
//! An inline `charCodeAt` reads the string's header once, tests its
//! Latin-1 bit and takes the byte or the halfword arm. When the string
//! is the same across the loop, the header passes `loop_guard` or
//! `concat_licm` hoist the read and the test into the preheader, and
//! what stays in the loop is a conditional branch on a value the loop
//! never changes: one more branch per iteration, two arms the layout
//! has to join, and a body that a byte-wide fetch window could have
//! held in one piece.
//!
//! ```text
//! P:  %c = icmp ne (and (load i64 %s), IS_LATIN1), 0     P:  ...
//!     br H                                                   cond_br %c, H', H
//! H:  ...                                               H': ... (copy)
//! B:  cond_br %c, T, E                                  B': br T'
//! T:  load_u8_dyn ...   E: load_u16_dyn ...             T': load_u8_dyn ...
//!     br J                 br J                              br J'
//! J:  ...                                               H:  ... (as it was)
//!                                                       B:  br E
//! ```
//!
//! The loop is copied whole; in the copy every branch on the bit takes
//! its `then` arm without the branch, in the loop as it was its `else`
//! arm, and a new preheader block on every entry edge decides once.
//! Loops are taken outermost first, so a loop inside the copied one
//! that tests the same bit is decided by the same block and pays no
//! decision of its own at each of its entries.
//!
//! Only a loop that sits in no other loop is taken. A loop inside
//! another is entered once per iteration of the outer one, and each
//! entry pays the decision and the jumps into and out of a copy laid
//! out elsewhere: what one to three iterations save. The tokenizer's
//! digit loop, entered once per number for a digit or two, read 80
//! more instructions per expression that way, against the 7% the
//! escaping-concat loop saves once its million iterations run behind
//! one decision. The loop's cells
//! (the multi-def values φ destruction left) stay shared: only one of
//! the two loops runs, so what the code after the loop reads from a
//! cell is what that one left, and no out cell is needed. A loop that
//! defines a single-def value the code after it reads is left alone,
//! as is one past the size budget: the body doubles.
//!
//! Only this family is taken: the branch's condition must be a
//! single-def value defined outside the loop whose definition is the
//! header-bit test above, and both arms must lie inside the loop (an
//! exit test is not a switch over the body). Nothing else about the
//! loop is read or assumed.
//!
//! A second family, a branch on an array's flag bits that the loop
//! caches in a cell, is decided the same way for one of its outcomes
//! only: see `flag_cell`.
//!
//! After `offset_base`, the last pass that reads a string's loop uses
//! through the string itself, and before `block_layout`, which lays
//! the two loops out. `TORAJS_LOOP_UNSWITCH_OFF=1` skips,
//! `TORAJS_LOOP_UNSWITCH_STATS=1` counts.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::loop_analysis::LoopAnalysis;
use torajs_core::ssa::{
    BlockId, Function, InstKind, Module, Operand, Terminator, ValueId, rewrite_value_operands,
};

use crate::branch_fold::sweep_unreachable_blocks;
use crate::float_demote::cfg::{multi_def_values, remap_term_operand};
use crate::int_entry::region::clone_blocks;
use flag_cell::{FlagTest, drop_if_unread, flag_test, has_flag_test};
use skip::{Skip, count, skip_reason};
use width::{has_width_test, is_width_test};

mod entry;
mod flag_cell;
mod skip;
mod width;

/// Largest loop body copied, in instructions.
const BODY_INST_BUDGET: usize = 64;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LoopUnswitchStats {
    pub loops_unswitched: u32,
    /// of those, loops copied for a run that enters with an array's
    /// cached flag bits on the cold side's other outcome
    pub flag_loops: u32,
    /// loops left alone: a single-def value of theirs is read after them
    pub skipped_escaping: u32,
    /// loops left alone: too large to copy
    pub skipped_budget: u32,
    /// loops left alone: inside another loop
    pub skipped_nested: u32,
}

struct Plan {
    header: BlockId,
    region: Vec<BlockId>,
    cond: ValueId,
    /// `None` for the width test, decided both ways
    flag: Option<FlagTest>,
}

pub fn unswitch_loops(module: &mut Module) -> LoopUnswitchStats {
    let mut stats = LoopUnswitchStats::default();
    let mut unswitched = 0;
    let mut flag_loops = 0;
    for func in module.funcs.iter_mut() {
        let dense = func
            .blocks
            .iter()
            .enumerate()
            .all(|(i, b)| b.id.0 as usize == i);
        if func.is_declaration() || !dense {
            continue;
        }
        // every transform changes the loops, so each is planned on the
        // function as the one before left it; the loops passed over
        // are counted once, on the first look
        // flag tests first: a flag test stays in the loop as it was,
        // which runs only when the bits are set at entry, so that loop
        // is not planned again on the same test nor copied for its
        // width test; only the copy is. a second cell's test in the
        // same loop is planned on its own, within the body budget
        let mut skips = Some(&mut stats);
        let mut decided: HashSet<ValueId> = HashSet::default();
        let flags = has_flag_test(func);
        while flags && let Some(plan) = plan_one(func, skips.take(), true, &decided) {
            apply(func, &plan);
            unswitched += 1;
            flag_loops += 1;
            decided.insert(plan.cond);
        }
        let mut skips = Some(&mut stats);
        let width = has_width_test(func);
        while width && let Some(plan) = plan_one(func, skips.take(), false, &decided) {
            apply(func, &plan);
            unswitched += 1;
        }
    }
    stats.loops_unswitched = unswitched;
    stats.flag_loops = flag_loops;
    stats
}

fn branches_on_one_of(func: &Function, b: BlockId, conds: &HashSet<ValueId>) -> bool {
    matches!(func.blocks[b.0 as usize].term,
        Terminator::CondBr { cond: Operand::Value(c), .. } if conds.contains(&c))
}

/// The largest loop with a branch on a width test defined outside it:
/// the one decision then covers every loop inside it that tests the
/// same bit, and an inner loop entered many times for a few steps each
/// pays no decision of its own at every entry.
fn plan_one(
    func: &Function,
    mut skips: Option<&mut LoopUnswitchStats>,
    flag_phase: bool,
    decided: &HashSet<ValueId>,
) -> Option<Plan> {
    let dom = DominatorTree::compute(func);
    let loops = LoopAnalysis::compute(func, &dom);
    let cells = multi_def_values(func);
    let mut defs: HashMap<ValueId, &InstKind> = HashMap::default();
    let mut def_block: HashMap<ValueId, BlockId> = HashMap::default();
    for block in &func.blocks {
        for inst in &block.insts {
            if let Some(r) = inst.result.filter(|r| !cells.contains(r)) {
                defs.insert(r, &inst.kind);
                def_block.insert(r, block.id);
            }
        }
    }
    let mut outermost_first: Vec<_> = loops.loops().iter().collect();
    outermost_first.sort_by_key(|l| (std::cmp::Reverse(l.body.len()), l.header.0));
    for l in outermost_first {
        if l.header.0 == 0 {
            continue;
        }
        let nested = loops.nest_depth(l.header) > 1;
        let region: HashSet<BlockId> = l.body.iter().copied().collect();
        if !flag_phase && l.body.iter().any(|b| branches_on_one_of(func, *b, decided)) {
            continue;
        }
        for b in &l.body {
            let Terminator::CondBr {
                cond: Operand::Value(c),
                then_blk,
                else_blk,
            } = func.blocks[b.0 as usize].term
            else {
                continue;
            };
            if !region.contains(&then_blk) || !region.contains(&else_blk) || then_blk == else_blk {
                continue;
            }
            // a width test is decided outside the loop; a flag test reads
            // the cell inside it, so a test computed before the loop
            // could stand for a cell value the loop never sees
            let inside = def_block.get(&c).is_some_and(|d| region.contains(d));
            let flag = match (flag_phase, inside) {
                (false, false) if is_width_test(c, &defs) => None,
                (true, true) if !decided.contains(&c) => {
                    match flag_test(func, &dom, &region, &defs, *b) {
                        Some(t) => Some(t),
                        None => continue,
                    }
                }
                _ => continue,
            };
            match skip_reason(func, &l.body, &region, &cells, nested) {
                Some(Skip::Nested) => {
                    count(skips.as_deref_mut(), Skip::Nested);
                    break;
                }
                Some(why) => {
                    count(skips.as_deref_mut(), why);
                    continue;
                }
                None => {}
            }
            return Some(Plan {
                header: l.header,
                region: l.body.clone(),
                cond: c,
                flag,
            });
        }
    }
    None
}

fn apply(func: &mut Function, plan: &Plan) {
    let outside = func.blocks.len();
    let cells = multi_def_values(func);
    let copy = clone_blocks(func, &plan.region);
    // the copy's cells are the loop's own
    let back: HashMap<ValueId, Operand> = copy
        .values
        .iter()
        .filter(|(orig, _)| cells.contains(orig))
        .map(|(orig, fresh)| (*fresh, Operand::Value(*orig)))
        .collect();
    let back_id = |v: ValueId| match back.get(&v) {
        Some(Operand::Value(o)) => *o,
        _ => v,
    };
    for b in &plan.region {
        let block = &mut func.blocks[copy.blocks[b].0 as usize];
        for inst in &mut block.insts {
            inst.result = inst.result.map(back_id);
            rewrite_value_operands(&mut inst.kind, back_id);
        }
        block.term = remap_term_operand(block.term.clone(), &back);
    }
    // width: the copy takes the then arm, the loop as it was the else
    // arm, at every branch on the condition either holds. flag: the
    // copy takes the arm that writes no cell, the loop as it was stays
    for b in &plan.region {
        match plan.flag {
            None => {
                entry::fold(func, *b, plan.cond, false);
                entry::fold(func, copy.blocks[b], plan.cond, true);
            }
            Some(t) => entry::fold(func, copy.blocks[b], copy.values[&plan.cond], t.fast_then),
        }
    }
    if plan.flag.is_some() {
        drop_if_unread(func, copy.values[&plan.cond]);
    }
    entry::decide_on_entry(func, plan, copy.blocks[&plan.header], outside);
    // the arm each loop no longer takes
    sweep_unreachable_blocks(func);
}

#[cfg(test)]
mod tests;
