//! Null tests of a fresh allocation, answered.
//!
//! The inline read of an `Array<Any>` element tests the array pointer
//! against null before it reads the header (`arr_get_any_inline`): the
//! receiver may be anything the binding holds. When the receiver is the
//! answer of an allocator that never answers null, the test is decided,
//! and inside a loop it costs a compare and a branch on every
//! iteration. `__torajs_arr_alloc_any` writes the whole header through
//! the pointer `malloc` gave it before it returns it, so a return at
//! all means the pointer is not null. The `new Array(n)` entries
//! answer null only for a length out of range, with a RangeError
//! armed: the throw check lowering puts right behind the call leaves
//! before anything reads the answer.
//!
//! A value qualifies when it has a single def that is a call of such
//! an allocator, or a copy (`copy`, `id`) of a qualifying value with a
//! single def of its own. `icmp eq|ne (ptrtoint v), 0` of it answers
//! as a constant to its readers (`const_bool_fold`, which folds what
//! they become and drops the arm nothing reaches); the compare goes,
//! and the `ptrtoint` with it when nothing else reads it.
//!
//! The element reads of a `new Array(n)` array also take their
//! slot-hole arm without the dense test (`slot_hole`).
//!
//! Runs after φ promotion, before the number lanes copy loops.
//! `TORAJS_ALLOC_NULL_FOLD_OFF=1` skips, `TORAJS_ALLOC_NULL_FOLD_STATS=1`
//! counts.

use crate::id_hash::HashSet;

use torajs_core::ssa::{
    FuncId, Function, IPred, InstKind, Module, Operand, ValueId, visit_value_operands,
};

use crate::const_bool_fold::{ConstBoolFold, fold_constant_bools};
use crate::float_demote::cfg::multi_def_values;

/// Allocators whose every return read is a live, non-null pointer.
const NON_NULL_ALLOCS: &[&str] = &[
    "__torajs_arr_alloc_any",
    "__torajs_arr_alloc_any_holes",
    "__torajs_arr_alloc_any_filled_f64",
];
/// The [`NON_NULL_ALLOCS`] of `new Array(n)`, whose array starts with
/// slot holes.
const HOLEY_ALLOCS: &[&str] = &[
    "__torajs_arr_alloc_any_holes",
    "__torajs_arr_alloc_any_filled_f64",
];

#[derive(Debug, Default)]
pub struct AllocNullFoldStats {
    /// Null tests answered.
    pub tests: u32,
    /// Dense tests of a `new Array(n)` array's reads answered.
    pub dense_tests: u32,
    pub folded: ConstBoolFold,
}

pub fn fold(module: &mut Module) -> AllocNullFoldStats {
    let mut stats = AllocNullFoldStats::default();
    let named = |names: &[&str]| -> HashSet<FuncId> {
        (module.funcs.iter().enumerate())
            .filter(|(_, f)| names.contains(&f.name.as_str()))
            .map(|(i, _)| FuncId(i as u32))
            .collect()
    };
    let allocs = named(NON_NULL_ALLOCS);
    if allocs.is_empty() {
        return stats;
    }
    let holey = named(HOLEY_ALLOCS);
    for func in module.funcs.iter_mut() {
        if !func.is_declaration() {
            fold_in_function(func, &allocs, &holey, &mut stats);
        }
    }
    stats
}

fn fold_in_function(
    func: &mut Function,
    allocs: &HashSet<FuncId>,
    holey: &HashSet<FuncId>,
    stats: &mut AllocNullFoldStats,
) {
    let calls_alloc = func
        .blocks
        .iter()
        .flat_map(|b| &b.insts)
        .any(|i| matches!(&i.kind, InstKind::Call(f, _) if allocs.contains(f)));
    if !calls_alloc {
        return;
    }
    let multi = multi_def_values(func);
    let single = |r: &ValueId| !multi.contains(r);
    let (fresh, born_holey) = fresh_values(func, allocs, holey, &multi);
    if fresh.is_empty() {
        return;
    }
    let bits: HashSet<ValueId> = func
        .blocks
        .iter()
        .flat_map(|b| &b.insts)
        .filter_map(|i| match (i.result, &i.kind) {
            (Some(r), InstKind::PtrToInt(Operand::Value(v))) if single(&r) && fresh.contains(v) => {
                Some(r)
            }
            _ => None,
        })
        .collect();
    let (mut answers, unread) = slot_hole::dense_tests(func, &born_holey, single);
    let dense = answers.len() as u32;
    for inst in func.blocks.iter().flat_map(|b| &b.insts) {
        let (Some(r), InstKind::ICmp(p @ (IPred::Eq | IPred::Ne), a, b)) =
            (inst.result, &inst.kind)
        else {
            continue;
        };
        let tested = |x: &Operand, z: &Operand| {
            matches!(x, Operand::Value(v) if bits.contains(v)) && matches!(z, Operand::ConstI64(0))
        };
        if single(&r) && (tested(a, b) || tested(b, a)) {
            answers.insert(r, Operand::ConstBool(*p == IPred::Ne));
        }
    }
    if answers.is_empty() {
        return;
    }
    stats.dense_tests += dense;
    stats.tests += answers.len() as u32 - dense;
    for block in func.blocks.iter_mut() {
        block
            .insts
            .retain(|i| !i.result.is_some_and(|r| answers.contains_key(&r)));
    }
    let folded = fold_constant_bools(func, answers);
    stats.folded.ops += folded.ops;
    stats.folded.branches += folded.branches;
    stats.folded.blocks += folded.blocks;
    // the two sets read nothing of each other: one walk drops both
    let mut dead = bits;
    dead.extend(unread);
    drop_unread(func, &dead);
}

/// The single-def answers of a call of an allocator in `allocs`, and
/// the single-def copies of them; and those of them that answer a call
/// of an allocator in `holey` (a subset of `allocs`).
fn fresh_values(
    func: &Function,
    allocs: &HashSet<FuncId>,
    holey: &HashSet<FuncId>,
    multi: &HashSet<ValueId>,
) -> (HashSet<ValueId>, HashSet<ValueId>) {
    let mut fresh: HashSet<ValueId> = HashSet::default();
    let mut born: HashSet<ValueId> = HashSet::default();
    let mut copies: Vec<(ValueId, ValueId)> = Vec::new();
    for inst in func.blocks.iter().flat_map(|b| &b.insts) {
        let Some(r) = inst.result.filter(|r| !multi.contains(r)) else {
            continue;
        };
        match &inst.kind {
            InstKind::Call(f, _) if allocs.contains(f) => {
                fresh.insert(r);
                if holey.contains(f) {
                    born.insert(r);
                }
            }
            InstKind::Copy(_, Operand::Value(s)) | InstKind::Identity(Operand::Value(s)) => {
                copies.push((r, *s));
            }
            _ => {}
        }
    }
    let mut grew = !fresh.is_empty();
    while grew {
        grew = false;
        for (r, s) in &copies {
            if fresh.contains(s) && fresh.insert(*r) {
                grew = true;
            }
            if born.contains(s) && born.insert(*r) {
                grew = true;
            }
        }
    }
    (fresh, born)
}

/// The defs of `dead` nothing reads any more.
fn drop_unread(func: &mut Function, dead: &HashSet<ValueId>) {
    let mut read: HashSet<ValueId> = HashSet::default();
    for block in &func.blocks {
        for inst in &block.insts {
            visit_value_operands(&inst.kind, |v| {
                read.insert(v);
            });
        }
        if let Some(v) = crate::float_demote::cfg::term_operand_value(&block.term) {
            read.insert(v);
        }
    }
    for block in func.blocks.iter_mut() {
        block.insts.retain(|i| {
            !i.result
                .is_some_and(|r| dead.contains(&r) && !read.contains(&r))
        });
    }
}

mod slot_hole;
#[cfg(test)]
mod tests;
