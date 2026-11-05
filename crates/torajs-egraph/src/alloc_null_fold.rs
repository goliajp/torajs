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
    // one walk of the module: the holey allocators are a subset
    let mut allocs: HashSet<FuncId> = HashSet::default();
    let mut holey: HashSet<FuncId> = HashSet::default();
    for (i, f) in module.funcs.iter().enumerate() {
        let n = f.name.as_str();
        if NON_NULL_ALLOCS.contains(&n) {
            allocs.insert(FuncId(i as u32));
            if HOLEY_ALLOCS.contains(&n) {
                holey.insert(FuncId(i as u32));
            }
        }
    }
    if allocs.is_empty() {
        return stats;
    }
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
    let Fresh {
        fresh,
        born: born_holey,
        ptr_bits,
        null_tests,
    } = fresh_values(func, allocs, holey, &multi);
    if fresh.is_empty() {
        return;
    }
    let bits: HashSet<ValueId> = (ptr_bits.iter())
        .filter(|(_, v)| fresh.contains(v))
        .map(|(r, _)| *r)
        .collect();
    let (mut answers, unread) = slot_hole::dense_tests(func, &born_holey, single);
    let dense = answers.len() as u32;
    for (r, ne, x) in null_tests {
        if bits.contains(&x) {
            answers.insert(r, Operand::ConstBool(ne));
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

/// What one walk of a function finds: the single-def answers of a call
/// of an allocator in `allocs` and the single-def copies of them
/// (`fresh`), those of them that answer a call of an allocator in
/// `holey`, a subset of `allocs` (`born`); and, in layout order, the
/// single-def `ptrtoint`s (result, operand) and the single-def
/// `icmp eq|ne v, 0` (result, is `ne`, `v`), either operand order.
struct Fresh {
    fresh: HashSet<ValueId>,
    born: HashSet<ValueId>,
    ptr_bits: Vec<(ValueId, ValueId)>,
    null_tests: Vec<(ValueId, bool, ValueId)>,
}

fn fresh_values(
    func: &Function,
    allocs: &HashSet<FuncId>,
    holey: &HashSet<FuncId>,
    multi: &HashSet<ValueId>,
) -> Fresh {
    let mut fresh: HashSet<ValueId> = HashSet::default();
    let mut born: HashSet<ValueId> = HashSet::default();
    let mut copies: Vec<(ValueId, ValueId)> = Vec::new();
    let mut ptr_bits = Vec::new();
    let mut null_tests = Vec::new();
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
            InstKind::PtrToInt(Operand::Value(v)) => ptr_bits.push((r, *v)),
            InstKind::ICmp(p @ (IPred::Eq | IPred::Ne), a, b) => {
                let ne = *p == IPred::Ne;
                match (a, b) {
                    (Operand::Value(x), Operand::ConstI64(0)) => null_tests.push((r, ne, *x)),
                    (Operand::ConstI64(0), Operand::Value(x)) => null_tests.push((r, ne, *x)),
                    _ => {}
                }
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
    Fresh {
        fresh,
        born,
        ptr_bits,
        null_tests,
    }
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
