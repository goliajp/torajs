//! One release fn per sid for the drops that kept their tag test.
//!
//! A kept test stands in front of the whole inline expansion of the
//! drop, at every site. Outside a loop the site calls one fn for the
//! sid instead, built the way a class's `__drop_<C>` is
//! (`class_drop::emit_release`: the nullish tests, the tag test, the
//! walk); the expansion it replaces is left empty and unreached. A site
//! on a cycle of its function's blocks keeps the expansion and pays the
//! test alone.
//!
//! This runs last, once every scan of the pass has read the module: the
//! fn does what the expansions it replaces did, and nothing indexed by
//! function is read after it. So the tests of its own that the proofs
//! would settle are settled here, from the verdicts they left
//! ([`Late::seals`]), and its frees by `cell_size::settle_frees`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::ssa::{BlockId, FnTable, Function, InstKind, Module, Operand, Terminator, Type};
use crate::ssa_lower::Intrinsics;
use crate::ssa_lower_emit_drop_value::class_drop::{Cx, emit_release};
use crate::ssa_lower_emit_drop_value::class_drop_fill::{DropHooks, Test, sweep};
use crate::ssa_lower_emit_drop_value::leaf_arr::{LEAF_OBJS, LEAF_OBJS_BY_CELL};
use crate::ssa_lower_intrinsics_obj_capture::OBJ_FREE_CELL_SYM;
use crate::ssa_lower_intrinsics_obj_capture::TAG_GATE_MARK_SYM as MARK;

use super::super::drop_proofs::Seal;
use super::arrays::ARR_DROP_HEAP;
use super::{Gate, Holds, harden};

/// What building a release fn reads besides the module: the release
/// fns' tests and tags, the intrinsics, and the `__drop_<C>` fns
/// lowering registered, by sid.
pub(crate) type Built<'a> = (
    &'a DropHooks,
    &'a Intrinsics,
    &'a HashMap<u32, crate::ssa::RtBody>,
);

/// The runtime releases the settling sends a drop to, by id: each is
/// declared once, ahead of every function a scan reads.
#[derive(Clone, Copy)]
pub(in crate::ssa_lower_pass_2_5) struct Frees {
    /// by what the cell's header says
    pub by_header: crate::ssa::Kernel,
    /// by the cell's class tag's row
    pub by_row: crate::ssa::Kernel,
    /// the sized free of one cell, and its by-cell twin
    pub sized: crate::ssa::Kernel,
    pub by_cell: crate::ssa::Kernel,
    /// the leaf array kernel, its by-cell twin, and the runtime's
    /// element walk
    pub leaf: crate::ssa::Kernel,
    pub leaf_by_cell: crate::ssa::Kernel,
    pub arr_heap: crate::ssa::Kernel,
    /// the stand-in tag test lowering leaves
    pub mark: crate::ssa::Kernel,
}

impl Frees {
    pub(in crate::ssa_lower_pass_2_5) fn of(intr: &Intrinsics, fn_table: &FnTable) -> Self {
        let by_name =
            |name: &str| (fn_table.kernel(name)).unwrap_or_else(|| panic!("{name} missing"));
        Frees {
            by_header: intr.value_drop_heap,
            by_row: intr.obj_drop_rc,
            sized: intr.obj_drop_sized,
            by_cell: by_name(OBJ_FREE_CELL_SYM),
            leaf: by_name(LEAF_OBJS),
            leaf_by_cell: by_name(LEAF_OBJS_BY_CELL),
            arr_heap: by_name(ARR_DROP_HEAP),
            mark: by_name(MARK),
        }
    }
}

/// What the pass leaves for this step as it goes.
pub(in crate::ssa_lower_pass_2_5) struct Late {
    /// the tests that stayed (`super::settle`)
    pub kept: Vec<Gate>,
    pub holds: Vec<Holds>,
    pub open: Vec<bool>,
    /// the sids whose allocation size moved (`cell_size`)
    pub unsettled: HashSet<usize>,
    /// what the proofs said of each sid they were asked about, when
    /// they settled anything
    pub seals: Option<HashMap<u32, Seal>>,
    pub frees: Frees,
    /// how many stand-in tests `super::settle` found
    pub found: usize,
    /// the functions left with blocks nothing enters (`super::trim`)
    pub emptied: Vec<usize>,
}

impl Late {
    pub(in crate::ssa_lower_pass_2_5) fn new(frees: Frees) -> Self {
        Late {
            kept: Vec::new(),
            holds: Vec::new(),
            open: Vec::new(),
            unsettled: HashSet::new(),
            seals: None,
            frees,
            found: 0,
            emptied: Vec::new(),
        }
    }
}

/// Answers the functions an expansion left, its blocks emptied.
pub(in crate::ssa_lower_pass_2_5) fn run(
    module: &mut Module,
    late: &Late,
    built: Built<'_>,
) -> Vec<usize> {
    let mut emptied = Vec::new();
    if late.kept.is_empty() {
        return emptied;
    }
    let first = module.funcs.len();
    let mut fns: HashMap<u32, crate::ssa::RtBody> = HashMap::new();
    let mut at = 0;
    while at < late.kept.len() {
        let func = late.kept[at].func;
        let n = (late.kept[at..].iter())
            .take_while(|g| g.func == func)
            .count();
        // the blocks of the expansions already replaced: a test inside
        // one is gone with it
        let mut gone = vec![false; module.funcs[func].blocks.len()];
        for g in &late.kept[at..at + n] {
            let f = &module.funcs[func];
            if gone[g.blk.0 as usize] || !intact(f, g) || on_cycle(f, g.blk) {
                continue;
            }
            let rt = match fns.get(&g.sid) {
                Some(rt) => *rt,
                None => {
                    let f = release_fn(module, late, built, g.sid);
                    let rt = crate::ssa::RtBody::push(module, f);
                    module.class_drop_fns.push(rt.fid());
                    fns.insert(g.sid, rt);
                    rt
                }
            };
            call_instead(&mut module.funcs[func], g, rt.into(), &mut gone);
        }
        if gone.contains(&true) {
            emptied.push(func);
        }
        at += n;
    }
    super::super::cell_size::settle_frees(module, first, late, false);
    emptied
}

pub(super) fn successors(t: &Terminator) -> [Option<usize>; 2] {
    match t {
        Terminator::Br(x) => [Some(x.0 as usize), None],
        Terminator::CondBr {
            then_blk, else_blk, ..
        } => [Some(then_blk.0 as usize), Some(else_blk.0 as usize)],
        Terminator::Ret(_) | Terminator::Unreachable => [None, None],
    }
}

/// The test of `g` still branches to the expansion and to a miss leg
/// that makes one call on the cell and rejoins, as `settle` left it.
pub(super) fn intact(f: &Function, g: &Gate) -> bool {
    let miss = &f.blocks[g.heap.0 as usize];
    matches!(&f.blocks[g.blk.0 as usize].term, Terminator::CondBr { then_blk, else_blk, .. }
        if *then_blk == g.dec && *else_blk == g.heap)
        && matches!(miss.term, Terminator::Br(_))
        && matches!(miss.insts.as_slice(), [call]
            if matches!(&call.kind, InstKind::Call(_, args) if args.as_slice() == [g.cell]))
}

/// `blk` can be reached again once left.
pub(super) fn on_cycle(f: &Function, blk: BlockId) -> bool {
    let mut seen = vec![false; f.blocks.len()];
    let mut work = vec![blk.0 as usize];
    while let Some(b) = work.pop() {
        for s in successors(&f.blocks[b].term).into_iter().flatten() {
            if s == blk.0 as usize {
                return true;
            }
            if !std::mem::replace(&mut seen[s], true) {
                work.push(s);
            }
        }
    }
    false
}

/// Send the cell of `g` to `fid` and empty the expansion behind the
/// test: every block from its first up to where its legs rejoin.
pub(super) fn call_instead(
    f: &mut Function,
    g: &Gate,
    callee: crate::ssa::CallTarget,
    gone: &mut [bool],
) {
    let Terminator::Br(after) = f.blocks[g.heap.0 as usize].term else {
        unreachable!("a test's miss leg rejoins");
    };
    f.blocks[g.heap.0 as usize].insts[0].kind = InstKind::call(callee, vec![g.cell]);
    let test = &mut f.blocks[g.blk.0 as usize];
    test.insts.clear();
    test.term = Terminator::Br(g.heap);
    let mut work = vec![g.dec.0 as usize];
    while let Some(b) = work.pop() {
        if b == after.0 as usize || std::mem::replace(&mut gone[b], true) {
            continue;
        }
        work.extend(successors(&f.blocks[b].term).into_iter().flatten());
        f.blocks[b].insts.clear();
        f.blocks[b].term = Terminator::Unreachable;
    }
}

/// The release fn of `sid`. Each tag test in it, its own and those of
/// the fields it releases in place, is settled as a site's would be:
/// behind the type tag where the slots hold anything, gone where they
/// hold only their own (but a class's, whose free is sized past the
/// test), kept elsewhere. The bag and observer tests go where the
/// proofs sealed the sid.
fn release_fn(
    module: &Module,
    late: &Late,
    (hooks, intr, drop_fids): Built<'_>,
    sid: u32,
) -> Function {
    let mut f = Function::new(format!("__drop_sid{sid}"), Type::Void);
    let p = Operand::Value(f.add_param(Type::Ptr, "p"));
    let prelude = f.add_block();
    let entry = f.add_block();
    let cx = Cx {
        layouts: &module.struct_layouts,
        arr_layouts: &module.arr_layouts,
        class_sids: &hooks.class_sids,
        tags: &hooks.tags,
        drop_fids,
        intr,
        prelude,
        cold: RefCell::new(Vec::new()),
        worklist: None,
        hooks: RefCell::new(Vec::new()),
    };
    let after = emit_release(&mut f, &cx, entry, p, sid, &mut Vec::new(), None);
    f.set_term(after, Terminator::Ret(None));
    for leg in cx.cold.take() {
        leg(&mut f);
    }
    f.set_term(prelude, Terminator::Br(entry));
    let by_header = late.frees.by_header;
    let sealed =
        |s: u32| (late.seals.as_ref()).is_some_and(|m| m.get(&s).is_some_and(|v| v.sealed));
    for (s, test, blk) in cx.hooks.take() {
        let fixed = match (test, late.holds[s as usize]) {
            (Test::Tag, Holds::Any) => {
                harden(&mut f, blk, by_header);
                continue;
            }
            (Test::Tag, Holds::Own) if !hooks.class_sids.contains(&s) => true,
            (Test::WeakRef | Test::Props, _) if sealed(s) => false,
            _ => continue,
        };
        if let Terminator::CondBr { cond, .. } = &mut f.blocks[blk.0 as usize].term {
            *cond = Operand::ConstBool(fixed);
        }
    }
    sweep(&mut f);
    f
}
