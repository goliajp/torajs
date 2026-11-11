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
//! In the copy every branch on the bit takes its `then` arm without the
//! branch, and only the blocks still reachable that way are copied; in
//! the loop as it was the branch takes its `else` arm, and a new
//! preheader block on every entry edge decides once.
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
//! only: see `flag_cell`. The width test's shape on a closure cell's
//! receiver-first bit (a higher-order lane's callback, read once ahead
//! of the loop) is decided like the width, in any loop and at any size:
//! see `width`.
//!
//! After `offset_base`, the last pass that reads a string's loop uses
//! through the string itself, and before `block_layout`, which lays
//! the two loops out. `TORAJS_LOOP_UNSWITCH_OFF=1` skips,
//! `TORAJS_LOOP_UNSWITCH_STATS=1` counts.

use crate::id_hash::HashSet;

use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::loop_analysis::LoopAnalysis;
use torajs_core::ssa::{BlockId, Function, Module, Operand, Terminator, ValueId};

use crate::branch_fold::sweep_unreachable_blocks;
use candidates::candidates;
use copy::{Fold, clone_folded, reach, unread_folds};
use defs::Defs;
use flag_cell::{FlagTest, has_tests};
use skip::{Skip, count, size, skip_reason};
use width::{is_recv_test, is_width_mask};

mod candidates;
mod copy;
mod defs;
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
    in_region: Vec<bool>,
    /// the flag tests the copy enters on, one per cell
    flags: Vec<FlagTest>,
    /// the width test, decided both ways: on the loop itself when there
    /// is no flag test, else on the copy
    width: Option<ValueId>,
}

pub fn unswitch_loops(module: &mut Module) -> LoopUnswitchStats {
    let mut stats = LoopUnswitchStats::default();
    let mut done = (0, 0);
    for func in module.funcs.iter_mut() {
        let dense = func
            .blocks
            .iter()
            .enumerate()
            .all(|(i, b)| b.id.0 as usize == i);
        if func.is_declaration() || !dense {
            continue;
        }
        let (flags, width) = has_tests(func, is_width_mask);
        if !flags && !width {
            continue;
        }
        // the loops taken are disjoint, so one look at the function
        // plans them all; it looks again only when a loop tests a
        // second string's width, which both its copies still test. the
        // loops passed over are counted once, on the first look. the
        // loop kept for set flag bits is not copied for its width test:
        // it runs only when they are set at entry
        let mut decided: HashSet<ValueId> = HashSet::default();
        let mut skips = Some(&mut stats);
        let mut flags_on = flags;
        loop {
            let (plans, defs, more) = plan_function(func, skips.take(), flags_on, &decided);
            for plan in &plans {
                done.0 += apply(func, &defs, plan);
                done.1 += u32::from(!plan.flags.is_empty());
                decided.extend(plan.flags.iter().map(|t| t.cond));
            }
            if !plans.is_empty() {
                // the arms the loops as they were no longer take
                sweep_unreachable_blocks(func);
            }
            if !more {
                break;
            }
            flags_on = false;
        }
    }
    (stats.loops_unswitched, stats.flag_loops) = done;
    stats
}

fn branches_on_one_of(func: &Function, b: BlockId, conds: &HashSet<ValueId>) -> bool {
    matches!(func.blocks[b.0 as usize].term,
        Terminator::CondBr { cond: Operand::Value(c), .. } if conds.contains(&c))
}

/// Every loop sitting in no other loop with a branch of either family,
/// and whether one of them tests a second width it will still test
/// once copied. Largest first, so a loop inside one already planned is
/// covered by that decision and not looked at.
fn plan_function(
    func: &Function,
    mut skips: Option<&mut LoopUnswitchStats>,
    flags_on: bool,
    decided: &HashSet<ValueId>,
) -> (Vec<Plan>, Defs, bool) {
    let dom = DominatorTree::compute(func);
    let loops = LoopAnalysis::compute(func, &dom);
    let defs = Defs::of(func);
    let n = func.blocks.len();
    let mut planned = vec![false; n];
    let mut plans = Vec::new();
    let mut more = false;
    let mut outermost_first: Vec<_> = loops.loops().iter().collect();
    outermost_first.sort_by_key(|l| (std::cmp::Reverse(l.body.len()), l.header.0));
    for l in outermost_first {
        if l.header.0 == 0 || planned[l.header.0 as usize] {
            continue;
        }
        if !flags_on && l.body.iter().any(|b| branches_on_one_of(func, *b, decided)) {
            continue;
        }
        let mut in_region = vec![false; n];
        for b in &l.body {
            in_region[b.0 as usize] = true;
        }
        // a loop inside another is not taken: its flag tests, the
        // costlier family to recognise, are not looked for
        let nested = loops.nest_depth(l.header) > 1;
        let flags_here = flags_on && !nested;
        let (flags, widths) = candidates(func, &dom, &defs, &l.body, &in_region, flags_here);
        if flags.is_empty() && widths.is_empty() {
            continue;
        }
        // one receiver test only: each further one would copy the loop
        // again, 2^K copies of a body no budget looked at
        let recv_only =
            flags.is_empty() && widths.len() == 1 && is_recv_test(func, &defs, widths[0]);
        if let Some(why) = skip_reason(func, &defs, &l.body, &in_region, nested, recv_only) {
            count(skips.as_deref_mut(), why);
            continue;
        }
        let mut width = widths.first().copied();
        if width.is_some() && !flags.is_empty() {
            // what is split for the width test is the copy, within the
            // budget on its own size
            let folds: Vec<Fold> = flags.iter().map(|t| (t.cond, t.fast_then)).collect();
            let kept = reach(func, &in_region, &l.body, l.header, &folds);
            if size(func, &kept) - unread_folds(func, &kept, &folds).len() > BODY_INST_BUDGET {
                count(skips.as_deref_mut(), Skip::Budget);
                width = None;
            }
        }
        more |= width.is_some() && widths.len() > 1;
        for b in &l.body {
            planned[b.0 as usize] = true;
        }
        plans.push(Plan {
            header: l.header,
            region: l.body.clone(),
            in_region,
            flags,
            width,
        });
    }
    (plans, defs, more)
}

/// Copies the planned loop and puts the decision on every way into it;
/// returns how many decisions it made (a flag test and the width test
/// of its copy count as two).
fn apply(func: &mut Function, defs: &Defs, plan: &Plan) -> u32 {
    let outside = func.blocks.len();
    let copy = |func: &mut Function, folds: &[Fold]| {
        let kept = reach(func, &plan.in_region, &plan.region, plan.header, folds);
        clone_folded(func, defs, &kept, plan.header, folds)
    };
    let mut folds: Vec<Fold> = plan.flags.iter().map(|t| (t.cond, t.fast_then)).collect();
    let (width, fast) = match plan.width {
        None => (None, copy(func, &folds)),
        Some(w) if plan.flags.is_empty() => {
            // the loop as it was takes the else arm, in place
            let then = copy(func, &[(w, true)]);
            for b in &plan.region {
                entry::fold(func, *b, w, false);
            }
            (Some((w, then, plan.header)), then)
        }
        Some(w) => {
            folds.push((w, true));
            let then = copy(func, &folds);
            folds.pop();
            folds.push((w, false));
            let other = copy(func, &folds);
            (Some((w, then, other)), then)
        }
    };
    entry::decide_on_entry(
        func,
        plan.header,
        &plan.in_region,
        outside,
        &plan.flags,
        width,
        fast,
    );
    u32::from(!plan.flags.is_empty()) + u32::from(plan.width.is_some())
}

#[cfg(test)]
mod recv_tests;
#[cfg(test)]
mod tests;
