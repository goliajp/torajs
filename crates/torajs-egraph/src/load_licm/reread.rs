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

use torajs_core::ssa::{
    BinOp, BlockId, Function, Inst, InstKind, Module, Operand, Terminator, Type, ValueId, ValueInfo,
};

use super::call_kinds::CallKinds;
use crate::interval::elem::ArrayClasses;
use crate::interval::elem_header::{HeaderClasses, LoopShape};
use crate::slot_forward::{resolve, rewrite_operands};
use plan::{ARR_WORD_OFF, Word, flag_masks, header_kernel, plan, word_load};
use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::loop_analysis::LoopAnalysis;

mod cfg;
mod plan;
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
        let body: HashSet<BlockId> = lp.body.iter().copied().collect();
        // sorted by id, as the loop analysis keeps it
        let blocks = &lp.body;
        for &a in &roots {
            if done.get(&a).is_some_and(|d| d.contains(&lp.header)) {
                continue;
            }
            let Some(&root_blk) = def_block.get(&a) else {
                continue;
            };
            if body.contains(&root_blk) || !dom.dominates(root_blk, lp.header) {
                continue;
            }
            let (uses, masks) = facts.get_or_insert_with(|| read_facts(func, &roots, classes));
            let Some(cells) = plan(func, blocks, &body, a, classes, kinds, masks) else {
                continue;
            };
            let preds = preds.get_or_insert_with(|| cfg::preds(func));
            let pre = cfg::preheader(func, lp.header, &body, preds, stats);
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
    let reads = header_reads(func, roots, classes);
    let uses = cfg::use_blocks(func, &reads);
    for block in &mut func.blocks {
        (block.insts).retain(|i| {
            i.result
                .is_none_or(|r| !reads.contains(&r) || uses.contains_key(&r))
        });
    }
    (uses, flag_masks(func, classes))
}

/// The header-word loads of the `roots` and the masks of their flags
/// words: every read a promotion may take.
fn header_reads(func: &Function, roots: &[ValueId], classes: &ArrayClasses) -> HashSet<ValueId> {
    let mut out = HashSet::default();
    let mut flags = HashSet::default();
    // masks, by the value they mask: a block may come before the load
    let mut ands = Vec::new();
    for inst in func.blocks.iter().flat_map(|b| &b.insts) {
        let Some(r) = inst.result else {
            continue;
        };
        match &inst.kind {
            InstKind::BinOp(BinOp::And, Operand::Value(t), Operand::ConstI64(_)) => {
                ands.push((*t, r));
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
                out.insert(r);
            }
        }
    }
    let masked: HashSet<ValueId> = (ands.iter())
        .filter(|(t, _)| flags.contains(t))
        .map(|(_, r)| *r)
        .collect();
    // and the narrower masks of those, whose uses `flag_tests` reads
    out.extend(
        ands.into_iter()
            .filter(|(t, _)| masked.contains(t))
            .map(|(_, r)| r),
    );
    out.extend(masked);
    out
}

fn inst(result: Option<ValueId>, kind: InstKind) -> Inst {
    Inst {
        result,
        kind,
        origin: None,
    }
}

/// One promoted loop: the blocks of its body, its header and the
/// preheader the first reads go to; and where the function uses each
/// header-word read.
struct Site<'b> {
    blocks: &'b [BlockId],
    header: BlockId,
    pre: BlockId,
    uses: &'b HashMap<ValueId, Vec<BlockId>>,
}

fn promote(
    func: &mut Function,
    site: &Site,
    a: ValueId,
    words: &[Word],
    classes: &ArrayClasses,
    kinds: &CallKinds,
    stats: &mut LoadRereadStats,
) {
    let uses = site.uses;
    let fresh = |func: &mut Function, ty: Type| {
        let v = ValueId(func.values.len() as u32);
        func.values.push(ValueInfo { ty, name: None });
        v
    };
    let root = Operand::Value(a);
    let cells: Vec<(Word, ValueId)> = words.iter().map(|&w| (w, fresh(func, w.ty))).collect();
    // flags-word loads: each use is one of the masked tests that become
    // cells, so the load itself goes
    let flag_loads: HashSet<ValueId> = site
        .blocks
        .iter()
        .flat_map(|b| &func.blocks[b.0 as usize].insts)
        .filter(|i| word_load(&i.kind, a, classes).is_some_and(|(off, _)| off == ARR_WORD_OFF))
        .filter_map(|i| i.result)
        .collect();
    let flags_cached = cells.iter().any(|(w, _)| w.mask.is_some());
    let cell_of = |kind: &InstKind| {
        let w = match kind {
            InstKind::BinOp(BinOp::And, Operand::Value(r), Operand::ConstI64(k))
                if flags_cached && flag_loads.contains(r) =>
            {
                Word {
                    off: ARR_WORD_OFF,
                    ty: Type::I64,
                    mask: Some(*k),
                }
            }
            k => {
                let (off, ty) = word_load(k, a, classes).filter(|(o, _)| *o != ARR_WORD_OFF)?;
                Word {
                    off,
                    ty,
                    mask: None,
                }
            }
        };
        cells.iter().find(|(x, _)| *x == w).map(|(x, c)| (x.ty, *c))
    };
    let mut reads: HashMap<ValueId, (BlockId, usize)> = HashMap::default();
    let mut rereads: HashMap<BlockId, Vec<usize>> = HashMap::default();
    // the blocks the rewrite below changes
    let mut touched: HashSet<BlockId> = HashSet::default();
    for &b in site.blocks {
        for (i, x) in func.blocks[b.0 as usize].insts.iter().enumerate() {
            if cell_of(&x.kind).is_some() {
                reads.extend(x.result.map(|r| (r, (b, i))));
            } else if header_kernel(&x.kind, a, classes, kinds) {
                rereads.entry(b).or_default().push(i);
            } else if !(flags_cached && x.result.is_some_and(|r| flag_loads.contains(&r))) {
                continue;
            }
            touched.insert(b);
        }
    }
    // the masked flag reads, by the mask of each
    let masked: HashMap<ValueId, i64> = (reads.iter())
        .filter_map(
            |(r, &(b, i))| match &func.blocks[b.0 as usize].insts[i].kind {
                InstKind::BinOp(BinOp::And, _, Operand::ConstI64(k)) => Some((*r, *k)),
                _ => None,
            },
        )
        .collect();
    let plan::FlagTests {
        consts: tests,
        narrowed,
    } = plan::flag_tests(func, &masked, uses);
    let direct = cfg::direct_reads(func, site.header, &reads, &rereads, uses);
    let read_into = |func: &mut Function, out: &mut Vec<Inst>| {
        let mut word: Option<ValueId> = None;
        for &(w, c) in &cells {
            let t = match w.mask {
                None => {
                    let t = fresh(func, w.ty);
                    out.push(inst(Some(t), InstKind::Load(w.ty, root, w.off)));
                    t
                }
                Some(k) => {
                    let t = *word.get_or_insert_with(|| {
                        let t = fresh(func, Type::I64);
                        out.push(inst(Some(t), InstKind::Load(Type::I64, root, w.off)));
                        t
                    });
                    let m = fresh(func, Type::I64);
                    let and = InstKind::BinOp(BinOp::And, Operand::Value(t), Operand::ConstI64(k));
                    out.push(inst(Some(m), and));
                    match tests.get(&k) {
                        Some(&c) => {
                            let x = fresh(func, Type::I64);
                            let xor = InstKind::BinOp(
                                BinOp::Xor,
                                Operand::Value(m),
                                Operand::ConstI64(c),
                            );
                            out.push(inst(Some(x), xor));
                            x
                        }
                        None => m,
                    }
                }
            };
            out.push(inst(Some(c), InstKind::Copy(w.ty, Operand::Value(t))));
        }
    };
    let mut head = Vec::new();
    read_into(func, &mut head);
    func.blocks[site.pre.0 as usize].insts.extend(head);
    if !tests.is_empty() {
        let folded: HashMap<ValueId, i64> = (masked.iter())
            .filter_map(|(r, k)| Some((*r, *tests.get(k)?)))
            .collect();
        plan::test_against_folded(func, &folded, uses);
        let adjust: HashMap<ValueId, i64> = (narrowed.iter())
            .map(|(t, (k, n))| (*t, tests[k] & n))
            .collect();
        if !adjust.is_empty() {
            plan::narrowed_against_folded(func, &adjust, uses);
        }
    }
    let mut replace: HashMap<ValueId, Operand> = HashMap::default();
    for &b in site.blocks.iter().filter(|b| touched.contains(b)) {
        let old = std::mem::take(&mut func.blocks[b.0 as usize].insts);
        let kernels = rereads.get(&b).map_or(&[][..], Vec::as_slice);
        let mut out = Vec::with_capacity(old.len());
        for (at, i) in old.into_iter().enumerate() {
            if flags_cached && i.result.is_some_and(|r| flag_loads.contains(&r)) {
                continue;
            }
            if let Some((ty, c)) = cell_of(&i.kind) {
                match i.result {
                    Some(r) if direct.contains(&r) => {
                        replace.insert(r, Operand::Value(c));
                    }
                    _ => out.push(Inst {
                        kind: InstKind::Copy(ty, Operand::Value(c)),
                        ..i
                    }),
                }
                continue;
            }
            out.push(i);
            // a kernel right behind this one reads the words again for both
            if kernels.contains(&at) && !kernels.contains(&(at + 1)) {
                read_into(func, &mut out);
                stats.rereads_placed += 1;
            }
        }
        func.blocks[b.0 as usize].insts = out;
    }
    if !replace.is_empty() {
        let mut at: Vec<BlockId> = (replace.keys())
            .filter_map(|r| uses.get(r))
            .flatten()
            .copied()
            .collect();
        at.sort_unstable_by_key(|b| b.0);
        at.dedup();
        for b in at {
            let block = &mut func.blocks[b.0 as usize];
            for inst in block.insts.iter_mut() {
                rewrite_operands(&mut inst.kind, &replace);
            }
            match &mut block.term {
                Terminator::Ret(Some(op)) => *op = resolve(op, &replace),
                Terminator::CondBr { cond, .. } => *cond = resolve(cond, &replace),
                _ => {}
            }
        }
    }
    stats.cells_promoted += cells.len() as u32;
    stats.reads_direct += replace.len() as u32;
}
