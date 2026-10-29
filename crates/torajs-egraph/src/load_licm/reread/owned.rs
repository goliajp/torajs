//! Arrays the header passes' escape discipline drops but the function
//! still owns, and which loops may keep their header words in cells.
//!
//! `const xs: any[] = []` filled by `push` and read by index is not a
//! tracked array: its element reads have cold arms that hand it to
//! the kernels and to the keyed `[[Get]]`, which may run a getter with
//! the array as `this`. Script code then holds it and may write its
//! header from inside any call, so "only instructions naming A touch
//! A's header" does not hold. Two weaker facts do:
//!
//! - ownership never leaves the function: A is born by an allocation
//!   kernel (never null), and every use of A, of a copy of it, or of
//!   an any box of it is a read, a header store, or a call that only
//!   borrows it (`BORROW_CALLS`), but for releases. Script code that
//!   reached A takes its own stake, so A outlives every call until a
//!   release this function emits.
//! - inside a loop with no release of A, a header word changes only
//!   through a store through A or inside a call. A call that runs no
//!   script code and writes no array's header (`INERT_CALLS`) leaves
//!   every word as it was; every other call is a kernel after which
//!   the words are read again.
//!
//! The loop must also store through no pointer that may be A: only
//! through A itself (the stored word leaves the cells), a frame slot
//! or a global. A suspension or a vector instruction refuses the loop.
//!
//! Only arrays of numbers are taken: every element this function
//! appends is a number (`push_any` with an int or double tag). The
//! loop then pays its re-reads on arms a number never takes (the
//! read's slow kernels, the generic arithmetic past the number test);
//! around strings or objects the coercion and member kernels run on
//! every trip and would re-read every word each time.

use crate::id_hash::HashSet;

use torajs_core::ssa::{BlockId, Function, InstKind, Operand, Terminator, ValueId};

use super::callees::{ALLOC, BORROW, Callees, IDENTITY, PUSH, RELEASE};
use super::cfg::succs;

/// Allocation kernels: a fresh array cell, never null, whose one
/// stake the caller owns.
pub(super) const ALLOC_CALLS: &[&str] = &[
    "__torajs_arr_alloc",
    "__torajs_arr_alloc_pooled",
    "__torajs_arr_alloc_any",
];

/// Calls that only borrow the array (or an any box of it) handed to
/// them: they keep no stake and release none.
/// - `push_any` appends (it may grow the data buffer and writes the
///   length) and answers the same cell, an alias of it;
/// - `get_any_tag` / `get_any_value` read slot `i`; the tag read may
///   run an index getter or a prototype getter with the array as
///   `this`, and caches the getter's product into the slot;
/// - the keyed `[[Get]]` may run any getter on the prototype chain
///   with the array as receiver.
pub(super) const BORROW_CALLS: &[&str] = &[
    "__torajs_arr_push_any",
    "__torajs_arr_get_any_tag",
    "__torajs_arr_get_any_value",
    "__torajs_any_index_get_keyed",
];

/// `push_any` tags of a number element.
const ANY_I64: i64 = 2;
const ANY_F64: i64 = 3;

/// The borrow call whose result is its first argument.
pub(super) const IDENTITY_CALLS: &[&str] = &[PUSH_CALL];

/// The append whose elements `numbers` reads.
pub(super) const PUSH_CALL: &str = "__torajs_arr_push_any";

/// Calls that hand the array's stake back.
pub(super) const RELEASE_CALLS: &[&str] = &["__torajs_arr_drop", "__torajs_arr_drop_any"];

/// Calls that run no script code and write no array's header word:
/// - the any-value codec (`box_from_pair`, `unbox_tag`, `unbox_value`,
///   `unbox_settle`) at most materializes or frees a string;
/// - `get_any_value` reads the length, the flags and slot `i`, and at
///   most rewrites that slot (a short string normalized into a heap
///   one); it calls no getter;
/// - `uncaught_exit` never returns.
pub(super) const INERT_CALLS: &[&str] = &[
    "__torajs_anyv_box_from_pair",
    "__torajs_anyv_unbox_tag",
    "__torajs_anyv_unbox_value",
    "__torajs_anyv_unbox_settle",
    "__torajs_arr_get_any_value",
    "__torajs_uncaught_exit",
];

/// One owned array: the pointers equal to it (itself and its copies),
/// its any boxes, the block that defines it and the blocks that
/// release it.
pub(super) struct Owned {
    pub(super) root: ValueId,
    pub(super) root_blk: BlockId,
    pub(super) ptrs: HashSet<ValueId>,
    pub(super) boxes: HashSet<ValueId>,
    releases: Vec<BlockId>,
}

impl Owned {
    pub(super) fn names(&self, op: &Operand) -> bool {
        matches!(op, Operand::Value(v) if self.ptrs.contains(v) || self.boxes.contains(v))
    }
}

/// The arrays a function owns, and how many instructions define each
/// of its values.
pub(super) struct OwnedArrays {
    pub(super) arrays: Vec<Owned>,
    defs: Vec<u32>,
}

/// The arrays `func` owns throughout (see the module doc), but for
/// those in `skip` (the header passes' tracked arrays).
pub(super) fn owned_arrays(
    func: &Function,
    callees: &Callees,
    skip: &HashSet<ValueId>,
) -> OwnedArrays {
    let none = || OwnedArrays {
        arrays: Vec::new(),
        defs: Vec::new(),
    };
    // an array of numbers is appended to at least once (`numbers`)
    let (mut roots, mut pushes) = (Vec::new(), false);
    for (bi, block) in func.blocks.iter().enumerate() {
        for i in &block.insts {
            let InstKind::Call(f, _) = &i.kind else {
                continue;
            };
            let k = callees.of(f.0);
            pushes |= k & PUSH != 0;
            if let Some(r) = i.result
                && k & ALLOC != 0
                && !skip.contains(&r)
            {
                roots.push((r, BlockId(bi as u32)));
            }
        }
    }
    if roots.is_empty() || !pushes {
        return none();
    }
    let defs = def_counts(func);
    roots.retain(|r| defs[r.0.0 as usize] == 1);
    roots.sort_by_key(|v| v.0.0);
    let arrays = roots
        .into_iter()
        .filter_map(|(root, blk)| owned(func, callees, &defs, root, blk))
        .collect();
    OwnedArrays { arrays, defs }
}

/// How many instructions define each value of `func`.
fn def_counts(func: &Function) -> Vec<u32> {
    let mut n = vec![0u32; func.values.len()];
    for r in func
        .blocks
        .iter()
        .flat_map(|b| &b.insts)
        .filter_map(|i| i.result)
    {
        n[r.0 as usize] += 1;
    }
    n
}

fn owned(
    func: &Function,
    callees: &Callees,
    defs: &[u32],
    root: ValueId,
    root_blk: BlockId,
) -> Option<Owned> {
    let single = |r: Option<ValueId>| r.filter(|r| defs[r.0 as usize] == 1);
    let mut o = Owned {
        root,
        root_blk,
        ptrs: [root].into_iter().collect(),
        boxes: HashSet::default(),
        releases: Vec::new(),
    };
    // grow the alias sets to a fixpoint, then check every use
    loop {
        let before = o.ptrs.len() + o.boxes.len();
        for inst in func.blocks.iter().flat_map(|b| &b.insts) {
            let Some(r) = single(inst.result) else {
                continue;
            };
            match &inst.kind {
                InstKind::Copy(_, p) | InstKind::Identity(p) if o.names(p) => {
                    if matches!(p, Operand::Value(v) if o.boxes.contains(v)) {
                        o.boxes.insert(r);
                    } else {
                        o.ptrs.insert(r);
                    }
                }
                InstKind::BoxAny(_, p) if o.names(p) => {
                    o.boxes.insert(r);
                }
                InstKind::Call(f, args)
                    if callees.is(f.0, IDENTITY) && args.first().is_some_and(|a| o.names(a)) =>
                {
                    o.ptrs.insert(r);
                }
                _ => {}
            }
        }
        if o.ptrs.len() + o.boxes.len() == before {
            break;
        }
    }
    // every element appended is a number, and there is one
    let mut appends = 0u32;
    for (bi, block) in func.blocks.iter().enumerate() {
        for inst in &block.insts {
            if !use_ok(&inst.kind, inst.result, &o, callees, defs) {
                return None;
            }
            let release = match &inst.kind {
                InstKind::RcDecAny(v) => o.names(v),
                InstKind::Call(f, args) => {
                    let k = callees.of(f.0);
                    if k & PUSH != 0 && args.first().is_some_and(|a| o.names(a)) {
                        if !matches!(args.get(1), Some(Operand::ConstI64(ANY_I64 | ANY_F64))) {
                            return None;
                        }
                        appends += 1;
                    }
                    k & RELEASE != 0 && args.iter().any(|a| o.names(a))
                }
                _ => false,
            };
            if release {
                o.releases.push(BlockId(bi as u32));
            }
        }
        match &block.term {
            Terminator::Ret(Some(op)) | Terminator::CondBr { cond: op, .. } if o.names(op) => {
                return None;
            }
            _ => {}
        }
    }
    (appends > 0).then_some(o)
}

/// Whether `kind` uses A only in a way the module doc admits.
fn use_ok(
    kind: &InstKind,
    result: Option<ValueId>,
    o: &Owned,
    callees: &Callees,
    defs: &[u32],
) -> bool {
    let aliased = |r: Option<ValueId>| {
        r.is_some_and(|r| (o.ptrs.contains(&r) || o.boxes.contains(&r)) && defs[r.0 as usize] == 1)
    };
    match kind {
        InstKind::Load(..)
        | InstKind::LoadDyn(..)
        | InstKind::LoadDynScaled8(..)
        | InstKind::ICmp(..)
        | InstKind::RcInc(_)
        | InstKind::RcIncAny(_)
        | InstKind::RcDecAny(_) => true,
        InstKind::Store(v, ..) | InstKind::StoreDyn(v, ..) | InstKind::StoreDynScaled8(v, ..) => {
            !o.names(v)
        }
        InstKind::Copy(_, p) | InstKind::Identity(p) | InstKind::BoxAny(_, p) => {
            !o.names(p) || aliased(result)
        }
        InstKind::Call(f, args) => {
            callees.is(f.0, BORROW | RELEASE) || !args.iter().any(|a| o.names(a))
        }
        k => {
            let mut named = false;
            torajs_core::ssa::visit_value_operands(k, |v| {
                named |= o.ptrs.contains(&v) || o.boxes.contains(&v);
            });
            !named
        }
    }
}

/// Whether a release of A can reach `header` without passing through
/// A's birth again (a release in an outer loop that also re-allocates
/// A first does not count).
pub(super) fn released_before(
    func: &Function,
    o: &Owned,
    root_blk: BlockId,
    header: BlockId,
) -> bool {
    let mut seen = vec![false; func.blocks.len()];
    let mut work: Vec<BlockId> = o
        .releases
        .iter()
        .flat_map(|b| succs(&func.blocks[b.0 as usize].term))
        .collect();
    while let Some(b) = work.pop() {
        if b == header {
            return true;
        }
        if b == root_blk || std::mem::replace(&mut seen[b.0 as usize], true) {
            continue;
        }
        work.extend(succs(&func.blocks[b.0 as usize].term));
    }
    false
}

/// The frame slots and globals of `func`: a store through one never
/// lands in an array header.
pub(super) fn apart_bases(func: &Function, owned: &OwnedArrays) -> HashSet<ValueId> {
    (func.blocks.iter().flat_map(|b| &b.insts))
        .filter(|i| {
            matches!(
                i.kind,
                InstKind::Alloca(_) | InstKind::AllocaBytes(_) | InstKind::GlobalRef(_)
            )
        })
        .filter_map(|i| i.result)
        .filter(|r| owned.defs[r.0 as usize] == 1)
        .collect()
}
