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
//! throws them away. A loop whose header has more than one way in from
//! outside gets a preheader block of its own.
//!
//! An array the alias model drops but the function owns throughout
//! (`owned`) gets the same cells on weaker terms: every call in the
//! loop but the few that run no script code and write no header is a
//! kernel, and the loop may store through no pointer that could be it.
//!
//! `TORAJS_LOAD_REREAD_OFF=1` skips, `TORAJS_LOAD_REREAD_STATS=1` counts.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{
    BinOp, BlockId, Function, Inst, InstKind, Module, Operand, Terminator, Type, ValueId, ValueInfo,
};

use crate::interval::elem::ArrayClasses;
use crate::interval::elem_header::HeaderClasses;
use crate::slot_forward::{resolve, rewrite_operands};
use callees::Callees;
use owned::{Owned, OwnedArrays, apart_bases, owned_arrays, released_before};
use plan::{ARR_WORD_OFF, Mode, Word, flag_masks, plan, word_load};
use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::loop_analysis::LoopAnalysis;

mod callees;
mod cfg;
mod owned;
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
    known: Option<&[String]>,
    classes: &mut HeaderClasses,
) -> LoadRereadStats {
    let names = crate::interval::module_names(known, module);
    let callees = Callees::new(&names);
    let no_skip = HashSet::default();
    let mut stats = LoadRereadStats::default();
    for (i, func) in module.funcs.iter_mut().enumerate() {
        if func.is_declaration() {
            continue;
        }
        let classes = classes.of(i, func, &names);
        let owned = owned_arrays(func, &callees, classes.map_or(&no_skip, |c| &c.live));
        let tracked = classes.filter(|c| !c.live.is_empty());
        if tracked.is_some() || !owned.arrays.is_empty() {
            promote_fn(func, tracked, &owned, &callees, &mut stats);
        }
    }
    stats
}

/// An owned array as the planner sees it: its copies form its class.
fn owned_classes(o: &Owned) -> ArrayClasses {
    ArrayClasses {
        class: o.ptrs.iter().map(|&p| (p, o.root)).collect(),
        base: HashMap::default(),
        live: [o.root].into_iter().collect(),
    }
}

/// The analyses a function's loops share, each built the first time a
/// loop asks: before any loop is rewritten, but for `apart` and `uses`,
/// which no rewrite of another loop changes.
#[derive(Default)]
struct Lazy {
    masks: Option<HashMap<ValueId, Vec<(BlockId, i64)>>>,
    owned_cls: Vec<Option<ArrayClasses>>,
    apart: Option<HashSet<ValueId>>,
    uses: Option<cfg::ReadUses>,
}

fn promote_fn(
    func: &mut Function,
    tracked: Option<&ArrayClasses>,
    owned: &OwnedArrays,
    callees: &Callees,
    stats: &mut LoadRereadStats,
) {
    let dom = DominatorTree::compute(func);
    let la = LoopAnalysis::compute(func, &dom);
    // outer first; a loop inside one promoted for A was rewritten with it
    let mut order: Vec<usize> = (0..la.loops().len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(la.loops()[i].body.len()));
    let mut roots: Vec<(ValueId, Option<usize>)> = tracked
        .map(|c| c.live.iter().map(|&v| (v, None)).collect())
        .unwrap_or_default();
    roots.sort_by_key(|v| v.0.0);
    roots.extend(
        owned
            .arrays
            .iter()
            .enumerate()
            .map(|(i, o)| (o.root, Some(i))),
    );
    let mut def_block: HashMap<ValueId, BlockId> = HashMap::default();
    if let Some(c) = tracked {
        for (bi, block) in func.blocks.iter().enumerate() {
            for r in block.insts.iter().filter_map(|i| i.result) {
                if c.live.contains(&r) {
                    def_block.insert(r, BlockId(bi as u32));
                }
            }
        }
    }
    let mut lazy = Lazy {
        owned_cls: owned.arrays.iter().map(|_| None).collect(),
        ..Lazy::default()
    };
    let mut done: HashMap<ValueId, HashSet<BlockId>> = HashMap::default();
    for &li in &order {
        let lp = &la.loops()[li];
        if dom.immediate_dominator(lp.header).is_none() {
            continue;
        }
        let mut sets: Option<(HashSet<BlockId>, Vec<BlockId>)> = None;
        for &(a, oi) in &roots {
            if done.get(&a).is_some_and(|d| d.contains(&lp.header)) {
                continue;
            }
            let root_blk = match oi {
                Some(i) => owned.arrays[i].root_blk,
                None => match def_block.get(&a) {
                    Some(&b) => b,
                    None => continue,
                },
            };
            if !dom.dominates(root_blk, lp.header) {
                continue;
            }
            let (body, blocks) = sets.get_or_insert_with(|| {
                let mut blocks = lp.body.clone();
                blocks.sort_by_key(|b| b.0);
                (blocks.iter().copied().collect(), blocks)
            });
            if body.contains(&root_blk) {
                continue;
            }
            let (cls, mode) = match (oi, tracked) {
                (None, Some(c)) => (c, Mode::Tracked),
                (None, None) => continue,
                (Some(i), _) => {
                    let o = &owned.arrays[i];
                    if released_before(func, o, root_blk, lp.header) {
                        continue;
                    }
                    let apart = lazy.apart.get_or_insert_with(|| apart_bases(func, owned));
                    let cls = lazy.owned_cls[i].get_or_insert_with(|| owned_classes(o));
                    (&*cls, Mode::Owned { o, apart })
                }
            };
            let masks = lazy.masks.get_or_insert_with(|| flag_masks(func));
            let Some(p) = plan(func, blocks, a, cls, callees, masks, mode) else {
                continue;
            };
            // an owned array's kernel on every trip re-reads each word
            // as often as the loop read it: nothing to gain
            if oi.is_some() && on_every_trip(func, &dom, blocks, lp.header, &p.kernels) {
                continue;
            }
            let uses = lazy.uses.get_or_insert_with(|| cfg::ReadUses::new(func));
            let site = Site {
                blocks,
                body,
                header: lp.header,
                pre: cfg::preheader(func, lp.header, body, stats),
                uses,
            };
            promote(func, &site, a, &p.cells, cls, &p.kernels, stats);
            done.entry(a).or_default().extend(blocks.iter().copied());
        }
    }
}

/// Whether one of `kernels` runs on every trip round the loop: its
/// block dominates each block that jumps back to `header`.
fn on_every_trip(
    func: &Function,
    dom: &DominatorTree,
    blocks: &[BlockId],
    header: BlockId,
    kernels: &[(BlockId, usize)],
) -> bool {
    if kernels.is_empty() {
        return false;
    }
    let latches: Vec<BlockId> = (blocks.iter().copied())
        .filter(|l| cfg::jumps_to(&func.blocks[l.0 as usize].term, header))
        .collect();
    kernels
        .iter()
        .any(|(k, _)| latches.iter().all(|l| dom.dominates(*k, *l)))
}

fn inst(result: Option<ValueId>, kind: InstKind) -> Inst {
    Inst {
        result,
        kind,
        origin: None,
    }
}

/// One promoted loop: the blocks of its body (in order and as a set),
/// its header, the preheader the first reads go to, and the uses of
/// the function's reads.
struct Site<'b> {
    blocks: &'b [BlockId],
    body: &'b HashSet<BlockId>,
    header: BlockId,
    pre: BlockId,
    uses: &'b cfg::ReadUses,
}

/// `kernels`: the (block, index) of each call after which the words
/// are read again.
fn promote(
    func: &mut Function,
    site: &Site,
    a: ValueId,
    words: &[Word],
    classes: &ArrayClasses,
    kernels: &[(BlockId, usize)],
    stats: &mut LoadRereadStats,
) {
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
    let mut reads: Vec<(ValueId, BlockId, usize)> = Vec::new();
    let mut rereads: HashMap<BlockId, Vec<usize>> = HashMap::default();
    let mut next = kernels.iter().peekable();
    for &b in site.blocks {
        for (i, x) in func.blocks[b.0 as usize].insts.iter().enumerate() {
            let kernel = next.next_if_eq(&&(b, i)).is_some();
            if let (Some(r), Some(_)) = (x.result, cell_of(&x.kind)) {
                reads.push((r, b, i));
            } else if kernel {
                rereads.entry(b).or_default().push(i);
            }
        }
    }
    let direct = cfg::direct_reads(func, site.header, site.body, &reads, &rereads, site.uses);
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
                    m
                }
            };
            out.push(inst(Some(c), InstKind::Copy(w.ty, Operand::Value(t))));
        }
    };
    let mut head = Vec::new();
    read_into(func, &mut head);
    func.blocks[site.pre.0 as usize].insts.extend(head);
    let mut replace: HashMap<ValueId, Operand> = HashMap::default();
    let mut next = kernels.iter().peekable();
    for &b in site.blocks {
        let old = std::mem::take(&mut func.blocks[b.0 as usize].insts);
        let mut out = Vec::with_capacity(old.len());
        for (ix, i) in old.into_iter().enumerate() {
            let kernel = next.next_if_eq(&&(b, ix)).is_some();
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
            if kernel {
                read_into(func, &mut out);
                stats.rereads_placed += 1;
            }
        }
        func.blocks[b.0 as usize].insts = out;
    }
    // only the blocks that use a replaced read change
    let mut touched: Vec<BlockId> = (replace.keys())
        .flat_map(|r| site.uses.of(*r).into_iter().flatten().copied())
        .collect();
    touched.sort_by_key(|b| b.0);
    touched.dedup();
    if !replace.is_empty() {
        for &b in &touched {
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
