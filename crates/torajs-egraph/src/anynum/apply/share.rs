//! Web cells that can run on one set of lanes.
//!
//! `total = total + x` lowers to a result cell the `+` arms store and a
//! copy of it into `total` at the end of the trip. Given lanes of their
//! own, the copy moves three registers every trip; the int lane, which
//! a double def leaves as it was, even keeps the two cells' int lanes
//! live across the whole loop together, so no allocator can give them
//! one register. When the two never hold different values where both
//! are read, they are one set of lanes and the copy moves nothing.
//!
//! The source `src` and the destination `dst` of `dst = copy src`
//! share when, in the fast part:
//! - the copy is `dst`'s one def, and `src`'s one read;
//! - `src` enters the loop with no value (no store before the loop,
//!   not live into the header), so its lanes hold `dst` until its
//!   first def in a trip;
//! - no path from a def of `src` reads `dst` before `dst` is written
//!   again: the def overwrites what `dst` held.
//!
//! A count operation is no read here: a web cell holds a number, and
//! the fast part drops its retains and releases.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{BlockId, Function, Inst, InstKind, Operand, Type, ValueId};

use super::super::live::LiveIn;
use super::super::web::Plan;
use crate::float_demote::cfg::{successors, term_operand_value};
use crate::rc_peephole::visit_value_operands;

/// `src → dst` for every pair that shares `dst`'s lanes.
pub(super) fn shared_lanes(
    func: &Function,
    plan: &Plan,
    web: &HashSet<ValueId>,
    stored_outside: &HashSet<ValueId>,
    live: &LiveIn,
) -> HashMap<ValueId, ValueId> {
    let mut defs: HashMap<ValueId, Vec<(BlockId, usize)>> = HashMap::default();
    let mut reads: HashMap<ValueId, u32> = HashMap::default();
    let mut copy_of: HashMap<ValueId, ValueId> = HashMap::default();
    for &b in &plan.fast {
        let block = &func.blocks[b.0 as usize];
        for (k, inst) in block.insts.iter().enumerate() {
            if !counts_only(inst) {
                visit_value_operands(&inst.kind, |v| {
                    if web.contains(&v) {
                        *reads.entry(v).or_insert(0) += 1;
                    }
                });
            }
            let Some(r) = inst.result.filter(|r| web.contains(r)) else {
                continue;
            };
            defs.entry(r).or_default().push((b, k));
            if let InstKind::Copy(Type::Any, Operand::Value(s)) = inst.kind
                && web.contains(&s)
            {
                copy_of.insert(r, s);
            }
        }
        if let Some(v) = term_operand_value(&block.term).filter(|v| web.contains(v)) {
            *reads.entry(v).or_insert(0) += 1;
        }
    }
    let at_header: HashSet<ValueId> = live.of(plan.header).into_iter().collect();
    let mut taken: HashSet<ValueId> = HashSet::default();
    let mut out: HashMap<ValueId, ValueId> = HashMap::default();
    let mut pairs: Vec<(ValueId, ValueId)> = copy_of.into_iter().collect();
    pairs.sort_unstable_by_key(|(d, s)| (d.0, s.0));
    for (dst, src) in pairs {
        let one_def = defs.get(&dst).is_some_and(|d| d.len() == 1);
        let one_read = reads.get(&src) == Some(&1);
        if dst == src
            || !one_def
            || !one_read
            || stored_outside.contains(&src)
            || at_header.contains(&src)
            || taken.contains(&dst)
            || taken.contains(&src)
        {
            continue;
        }
        let src_defs = defs.get(&src).map_or(&[][..], |d| d.as_slice());
        if src_defs
            .iter()
            .all(|&(b, k)| !read_after(func, b, k + 1, dst))
        {
            taken.extend([dst, src]);
            out.insert(src, dst);
        }
    }
    out
}

/// A retain or a release: of a web cell, nothing the lanes answer.
fn counts_only(inst: &Inst) -> bool {
    matches!(inst.kind, InstKind::RcIncAny(_) | InstKind::RcDecAny(_))
}

/// Whether some path from instruction `from` of `b` reads `dst` before
/// a def of it.
fn read_after(func: &Function, b: BlockId, from: usize, dst: ValueId) -> bool {
    let mut seen: HashSet<BlockId> = HashSet::default();
    let mut work: Vec<(BlockId, usize)> = vec![(b, from)];
    while let Some((b, from)) = work.pop() {
        let block = &func.blocks[b.0 as usize];
        let mut written = false;
        for inst in &block.insts[from..] {
            let mut read = false;
            if !counts_only(inst) {
                visit_value_operands(&inst.kind, |v| read |= v == dst);
            }
            if read {
                return true;
            }
            if inst.result == Some(dst) {
                written = true;
                break;
            }
        }
        if written {
            continue;
        }
        if term_operand_value(&block.term) == Some(dst) {
            return true;
        }
        for s in successors(&block.term) {
            if seen.insert(s) {
                work.push((s, 0));
            }
        }
    }
    false
}
