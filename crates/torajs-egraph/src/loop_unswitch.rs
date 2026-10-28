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
//! After `offset_base`, the last pass that reads a string's loop uses
//! through the string itself, and before `block_layout`, which lays
//! the two loops out. `TORAJS_LOOP_UNSWITCH_OFF=1` skips,
//! `TORAJS_LOOP_UNSWITCH_STATS=1` counts.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::loop_analysis::LoopAnalysis;
use torajs_core::ssa::{
    BinOp, Block, BlockId, Function, IPred, InstKind, Module, Operand, Terminator, Type, ValueId,
    rewrite_value_operands,
};

use crate::branch_fold::sweep_unreachable_blocks;
use crate::float_demote::cfg::{multi_def_values, remap_term_operand, retarget_edge};
use crate::int_entry::region::{clone_blocks, escapes};
use crate::null_check_fold::str_reads::STR_IS_LATIN1;

/// Largest loop body copied, in instructions.
const BODY_INST_BUDGET: usize = 64;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LoopUnswitchStats {
    pub loops_unswitched: u32,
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
}

pub fn unswitch_loops(module: &mut Module) -> LoopUnswitchStats {
    let mut stats = LoopUnswitchStats::default();
    let mut unswitched = 0;
    for func in module.funcs.iter_mut() {
        let dense = func
            .blocks
            .iter()
            .enumerate()
            .all(|(i, b)| b.id.0 as usize == i);
        if func.is_declaration() || !dense || !has_width_test(func) {
            continue;
        }
        // every transform changes the loops, so each is planned on the
        // function as the one before left it; the loops passed over
        // are counted once, on the first look
        let mut skips = Some(&mut stats);
        while let Some(plan) = plan_one(func, skips.take()) {
            apply(func, &plan);
            unswitched += 1;
        }
    }
    stats.loops_unswitched = unswitched;
    stats
}

/// Some compare of the function is a string's Latin-1 bit test.
fn has_width_test(func: &Function) -> bool {
    func.blocks.iter().any(|b| {
        b.insts.iter().any(|i| {
            matches!(
                i.kind,
                InstKind::BinOp(BinOp::And, _, Operand::ConstI64(STR_IS_LATIN1))
            )
        })
    })
}

/// `%c = icmp eq|ne %m, 0; %m = and %h, IS_LATIN1; %h = load i64 %s`
fn is_width_test(c: ValueId, defs: &HashMap<ValueId, &InstKind>) -> bool {
    let Some(InstKind::ICmp(IPred::Eq | IPred::Ne, Operand::Value(m), Operand::ConstI64(0))) =
        defs.get(&c)
    else {
        return false;
    };
    let Some(InstKind::BinOp(BinOp::And, Operand::Value(h), Operand::ConstI64(STR_IS_LATIN1))) =
        defs.get(m)
    else {
        return false;
    };
    matches!(defs.get(h), Some(InstKind::Load(Type::I64, _, 0)))
}

/// The largest loop with a branch on a width test defined outside it:
/// the one decision then covers every loop inside it that tests the
/// same bit, and an inner loop entered many times for a few steps each
/// pays no decision of its own at every entry.
fn plan_one(func: &Function, mut skips: Option<&mut LoopUnswitchStats>) -> Option<Plan> {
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
        for b in &l.body {
            let Terminator::CondBr {
                cond: Operand::Value(c),
                then_blk,
                else_blk,
            } = func.blocks[b.0 as usize].term
            else {
                continue;
            };
            if !region.contains(&then_blk)
                || !region.contains(&else_blk)
                || then_blk == else_blk
                || def_block.get(&c).is_none_or(|d| region.contains(d))
                || !is_width_test(c, &defs)
            {
                continue;
            }
            let size: usize = l
                .body
                .iter()
                .map(|b| func.blocks[b.0 as usize].insts.len())
                .sum();
            if nested {
                if let Some(s) = skips.as_deref_mut() {
                    s.skipped_nested += 1;
                }
                break;
            }
            if size > BODY_INST_BUDGET {
                if let Some(s) = skips.as_deref_mut() {
                    s.skipped_budget += 1;
                }
                continue;
            }
            if escapes(func, &region, &cells) {
                if let Some(s) = skips.as_deref_mut() {
                    s.skipped_escaping += 1;
                }
                continue;
            }
            return Some(Plan {
                header: l.header,
                region: l.body.clone(),
                cond: c,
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
    // the copy takes the then arm, the loop as it was the else arm, at
    // every branch on the condition either holds
    for b in &plan.region {
        for (block, taken) in [(*b, false), (copy.blocks[b], true)] {
            let block = &mut func.blocks[block.0 as usize];
            if let Terminator::CondBr {
                cond: Operand::Value(c),
                then_blk,
                else_blk,
            } = block.term
                && c == plan.cond
            {
                block.term = Terminator::Br(if taken { then_blk } else { else_blk });
            }
        }
    }
    // one decision on every way in; the back edges stay where they are
    let pre = BlockId(func.blocks.len() as u32);
    func.blocks.push(Block {
        id: pre,
        insts: Vec::new(),
        term: Terminator::CondBr {
            cond: Operand::Value(plan.cond),
            then_blk: copy.blocks[&plan.header],
            else_blk: plan.header,
        },
    });
    let region: HashSet<BlockId> = plan.region.iter().copied().collect();
    for bi in 0..outside {
        if !region.contains(&BlockId(bi as u32)) {
            retarget_edge(&mut func.blocks[bi].term, plan.header, pre);
        }
    }
    // the arm each loop no longer takes
    sweep_unreachable_blocks(func);
}

#[cfg(test)]
mod tests;
