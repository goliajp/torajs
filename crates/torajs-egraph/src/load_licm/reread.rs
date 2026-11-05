//! Header words in registers across a loop whose only writers of them
//! are the typed element store's cold-arm kernels.
//!
//! `stack[sp] = v` in a loop reads the array's length, its flags word
//! and its data pointer on every store, because the out-of-range arm
//! calls `__torajs_arr_typed_set_grow` and the guarded arm calls the
//! refusal and revive kernels: each call names the array, so
//! `load_licm` leaves every header load of it in place. The calls sit
//! on arms the loop almost never takes.
//!
//! This is the same scalar promotion `len_promote` does (LLVM LICM's
//! `promoteLoopAccessesToScalars`; Lu & Cooper, PLDI 97) for words the
//! loop only reads, on the same allocation-site alias model: for a
//! live tracked array A, only instructions naming A can touch its
//! header. Inside the loop each read word lives in a register cell
//! `c` (a multi-def Copy value, the IR's φ form):
//!
//! - the preheader reads it once: `c = copy (load A + off)`;
//! - a load of it becomes `r = copy c`, or hands its uses `c` itself
//!   when no re-read lies between it and them;
//! - right after each header kernel handed A, the word is read again
//!   into `c`, so whatever the kernel wrote is what the next read sees.
//!
//! Memory is never written here, so no write-back is needed. A loop is
//! taken only if it calls one of the kernels on A, every other call
//! naming A only reads its header (`HEADER_READ_ONLY_CALLS`), nothing
//! in it releases A or stores through A at a promoted offset. The flags
//! word (+0) is cached only as its masked tests, one cell per mask, and
//! only when every read of it in the loop is masked to flag bits the
//! cycle collector never flips: those move only inside a call handed
//! A, while the refcount and collector bits may not, and the mask
//! throws them away. A mask every use of which is an equality test
//! against a nonzero constant is cached as `masked ^ C`, `C` the
//! constant tested first, and each test against `c` compares against
//! `c ^ C`: the test against `C` is one `cbz` in the loop, with no
//! register holding `C` across it, and a mask tested against several
//! states still keeps one cell. A narrower mask `r & n` of such a read,
//! itself only tested against constants, stays a mask of the cell, its
//! tests moved by `C & n`. A loop whose header has more than one way in from
//! outside gets a preheader block of its own. A header-word read of a
//! root nothing uses is dropped before any loop is planned.
//!
//! `TORAJS_LOAD_REREAD_OFF=1` skips, `TORAJS_LOAD_REREAD_STATS=1` counts.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{BinOp, BlockId, Function, InstKind, Module, Operand, ValueId};

use super::call_kinds::CallKinds;
use crate::interval::elem::ArrayClasses;
use crate::interval::elem_header::{HeaderClasses, LoopShape};
use plan::{ARR_WORD_OFF, flag_masks, header_kernel, plan, word_load};
use promote::{Site, promote};
use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::loop_analysis::LoopAnalysis;

mod cfg;
mod plan;
mod promote;
#[cfg(test)]
mod tests;

#[derive(Debug, Default)]
pub struct LoadRereadStats {
    /// (loop, array, word) cells promoted.
    pub cells_promoted: u32,
    /// Re-reads placed after header kernels.
    pub rereads_placed: u32,
    /// Preheader blocks made for loops entered from several blocks.
    pub preheaders_made: u32,
    /// Reads whose uses now name the cell itself.
    pub reads_direct: u32,
}

pub(crate) fn reread_header_words(
    module: &mut Module,
    names: &[String],
    kinds: &CallKinds,
    classes: &mut HeaderClasses,
) -> LoadRereadStats {
    let mut stats = LoadRereadStats::default();
    for (i, func) in module.funcs.iter_mut().enumerate() {
        if func.is_declaration() {
            continue;
        }
        let shape = classes.take_shape(i);
        if let Some(classes) = classes.of(i, func, names)
            && !classes.live.is_empty()
        {
            promote_fn(func, classes, kinds, shape, &mut stats);
        }
    }
    stats
}

fn promote_fn(
    func: &mut Function,
    classes: &ArrayClasses,
    kinds: &CallKinds,
    shape: Option<LoopShape>,
    stats: &mut LoadRereadStats,
) {
    let mut roots: Vec<ValueId> = classes.live.iter().copied().collect();
    roots.sort_by_key(|v| v.0);
    // a loop is taken only when it calls a kernel that may write a
    // root's header: a function calling none has nothing to promote
    let mut def_block: HashMap<ValueId, BlockId> = HashMap::default();
    let mut kernels = false;
    for (bi, block) in func.blocks.iter().enumerate() {
        for inst in &block.insts {
            kernels = kernels
                || matches!(inst.kind, InstKind::Call(..) | InstKind::CallIndirect(..))
                    && roots
                        .iter()
                        .any(|&a| header_kernel(&inst.kind, a, classes, kinds));
            if let Some(r) = inst.result.filter(|r| roots.contains(r)) {
                def_block.insert(r, BlockId(bi as u32));
            }
        }
    }
    if !kernels {
        return;
    }
    let (dom, mut loops) = shape.unwrap_or_else(|| {
        let dom = DominatorTree::compute(func);
        let loops = LoopAnalysis::compute(func, &dom).loops().to_vec();
        (dom, loops)
    });
    // outer first; a loop inside one promoted for A was rewritten with it
    loops.sort_by_key(|l| std::cmp::Reverse(l.body.len()));
    // made when the first loop is planned: a promotion rewrites uses
    // only of its own reads, and the reads of a loop taken later are
    // none of them
    let mut facts: Option<ReadFacts> = None;
    let mut done: HashMap<ValueId, HashSet<BlockId>> = HashMap::default();
    let mut preds: Option<Vec<Vec<BlockId>>> = None;
    for lp in &loops {
        if dom.immediate_dominator(lp.header).is_none() {
            continue;
        }
        // sorted by id, as the loop analysis keeps it
        let blocks = &lp.body;
        for &a in &roots {
            if done.get(&a).is_some_and(|d| d.contains(&lp.header)) {
                continue;
            }
            let Some(&root_blk) = def_block.get(&a) else {
                continue;
            };
            if lp.contains(&root_blk) || !dom.dominates(root_blk, lp.header) {
                continue;
            }
            let (uses, masks) = facts.get_or_insert_with(|| read_facts(func, &roots, classes));
            let Some(cells) = plan(func, blocks, a, classes, kinds, masks) else {
                continue;
            };
            let preds = preds.get_or_insert_with(|| cfg::preds(func));
            let pre = cfg::preheader(func, lp.header, blocks, preds, stats);
            let site = Site {
                blocks,
                header: lp.header,
                pre,
                uses,
            };
            promote(func, &site, a, &cells, classes, kinds, stats);
            done.entry(a).or_default().extend(blocks.iter().copied());
        }
    }
}

/// Where each header-word read of the roots is used, and the flag masks
/// of their flags-word loads.
type ReadFacts = (
    HashMap<ValueId, Vec<BlockId>>,
    HashMap<ValueId, Vec<(BlockId, i64)>>,
);

/// The [`ReadFacts`] of `func`, once each read nothing uses is gone:
/// given a cell, it would only be read again after every kernel call.
fn read_facts(func: &mut Function, roots: &[ValueId], classes: &ArrayClasses) -> ReadFacts {
    let HeaderReads { reads, flags } = header_reads(func, roots, classes);
    let uses = cfg::use_blocks(func, &reads);
    // the blocks of the reads nothing uses
    let mut unused: Vec<BlockId> = (reads.iter())
        .filter(|(r, _)| !uses.contains_key(r))
        .map(|(_, b)| *b)
        .collect();
    unused.sort_unstable_by_key(|b| b.0);
    unused.dedup();
    for b in unused {
        (func.blocks[b.0 as usize].insts).retain(|i| {
            i.result
                .is_none_or(|r| !reads.contains_key(&r) || uses.contains_key(&r))
        });
    }
    let masks = flag_masks(func, &flags, &uses);
    (uses, masks)
}

/// The header-word loads of the roots and the masks of their flags
/// words, each with its block; and of those, the flags-word loads.
struct HeaderReads {
    reads: HashMap<ValueId, BlockId>,
    flags: HashSet<ValueId>,
}

/// Every read a promotion may take (see [`HeaderReads`]).
fn header_reads(func: &Function, roots: &[ValueId], classes: &ArrayClasses) -> HeaderReads {
    let mut out = HashMap::default();
    let mut flags = HashSet::default();
    // masks, by the value they mask: a block may come before the load
    let mut ands = Vec::new();
    for (bi, block) in func.blocks.iter().enumerate() {
        let b = BlockId(bi as u32);
        for inst in &block.insts {
            let Some(r) = inst.result else {
                continue;
            };
            match &inst.kind {
                InstKind::BinOp(BinOp::And, Operand::Value(t), Operand::ConstI64(_)) => {
                    ands.push((*t, r, b));
                }
                k => {
                    let Some(off) = roots
                        .iter()
                        .find_map(|&a| word_load(k, a, classes).map(|(off, _)| off))
                    else {
                        continue;
                    };
                    if off == ARR_WORD_OFF {
                        flags.insert(r);
                    }
                    out.insert(r, b);
                }
            }
        }
    }
    let masked: HashMap<ValueId, BlockId> = (ands.iter())
        .filter(|(t, _, _)| flags.contains(t))
        .map(|(_, r, b)| (*r, *b))
        .collect();
    // and the narrower masks of those, whose uses `flag_tests` reads
    out.extend(
        ands.into_iter()
            .filter(|(t, _, _)| masked.contains_key(t))
            .map(|(_, r, b)| (r, b)),
    );
    out.extend(masked);
    HeaderReads { reads: out, flags }
}
