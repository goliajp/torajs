//! The per-cell tests of an inline object drop
//! (`ssa_lower_emit_drop_value::obj`), the drop of a sid without a
//! release fn, settled the way a release fn's are.
//!
//! The inline drop leaves no record of its tests: each is found by the
//! leg it guards, a block that makes one call on the cell and rejoins,
//! or the deferral of a buffered cell's free. The cell's type names the
//! sid. A test is fixed to its untaken side when what it asks about can
//! never hold for a cell of the sid:
//!
//! - an expando bag (released on death, or buffered on a shared release
//!   of a cell whose fields reach no object) or a WeakRef observer: the
//!   sid is sealed, so no cell of it reaches the runtime as a value;
//! - the buffer's flag on a dying cell: the sid is also sealed, and
//!   every cell a slot of it holds was made by the factory of its
//!   layout or of a wider one no field of which reaches an object.
//!   Such a cell wears a row the link marks as a leaf (or, unstamped,
//!   no row), the cycle buffer refuses a leaf cell with no bag, and
//!   the cell never has one. Without the seal the cell may have a bag,
//!   and only a cell with one may be buffered: the bag test's bagless
//!   side skips the buffer-flag test;
//! - the buffer call a class instance of a leaf layout makes on a
//!   shared release, under the same two conditions: the buffer refuses
//!   a cell of a leaf row with no bag, so the call does nothing.

use crate::ssa::{
    BinOp, BlockId, FuncId, Function, IPred, InstKind, Module, Operand, Terminator, Type,
};
use crate::ssa_lower_emit_drop_value::field_reaches_no_object;

/// What an inline test asks of the cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Ask {
    /// It carries an expando bag, or something observes it.
    Runtime,
    /// The cycle buffer holds it.
    Buffered,
    /// The cycle buffer takes it (a call, not a test).
    Taken,
}

/// One inline test: the function, the block whose branch it feeds, the
/// sid of the cell and what is asked.
pub(crate) struct Site {
    fid: FuncId,
    blk: BlockId,
    pub(super) sid: u32,
    pub(super) ask: Ask,
}

/// Seams an inline drop calls on the cell behind a runtime-state test.
const RUNTIME_LEGS: &[&str] = &[
    "__torajs_obj_props_drop_slow",
    "__torajs_obj_buffer_slow",
    "__torajs_weakref_target_dying",
];

/// The buffer call a class instance's shared release makes.
const CYCLE_BUFFER: &str = "__torajs_cycle_buffer";

/// No field of layout `sid` leads to an object: the link marks its row
/// a leaf.
pub(super) fn leaf_layout(module: &Module, sid: u32) -> bool {
    (module.struct_layouts[sid as usize].iter()).all(|(_, t)| field_reaches_no_object(*t))
}

/// Every inline drop test in the functions that are not release fns.
pub(crate) fn sites(module: &Module) -> Vec<Site> {
    let seams: Vec<FuncId> = (module.funcs.iter().enumerate())
        .filter(|(_, f)| f.blocks.is_empty() && RUNTIME_LEGS.contains(&f.name.as_str()))
        .map(|(i, _)| FuncId(i as u32))
        .collect();
    let buffer = (module.funcs.iter())
        .position(|f| f.blocks.is_empty() && f.name == CYCLE_BUFFER)
        .map(|i| FuncId(i as u32));
    let black = !((torajs_abi::COLOR_MASK as u32) << 16) as i32;
    let mut out = Vec::new();
    for (i, f) in module.funcs.iter().enumerate() {
        let fid = FuncId(i as u32);
        if f.blocks.is_empty() || module.class_drop_fns.contains(&fid) {
            continue;
        }
        let sid_of = |o: &Operand| match o {
            Operand::Value(v) => match f.value_type(*v) {
                Type::Obj(s) => Some(s.0),
                _ => None,
            },
            _ => None,
        };
        for (b, blk) in f.blocks.iter().enumerate() {
            if let [call] = blk.insts.as_slice()
                && let InstKind::Call(c, args) = &call.kind
                && Some(c.fid()) == buffer
                && let [cell] = args.as_slice()
                && let Some(sid) = sid_of(cell)
                && leaf_layout(module, sid)
            {
                out.push(Site {
                    fid,
                    blk: BlockId(b as u32),
                    sid,
                    ask: Ask::Taken,
                });
                continue;
            }
            let Terminator::CondBr {
                then_blk, else_blk, ..
            } = &blk.term
            else {
                continue;
            };
            let leg = &f.blocks[then_blk.0 as usize];
            let found = match leg.insts.as_slice() {
                [call] if leg.term == Terminator::Br(*else_blk) => match &call.kind {
                    InstKind::Call(c, args) if seams.contains(c) && args.len() == 1 => {
                        sid_of(&args[0]).map(|s| (s, Ask::Runtime))
                    }
                    _ => None,
                },
                [and, store] => match (&and.kind, &store.kind) {
                    (
                        InstKind::BinOp(BinOp::And, _, Operand::ConstI32(m)),
                        InstKind::Store(Operand::Value(w), cell, 4),
                    ) if *m == black && and.result == Some(*w) => {
                        sid_of(cell).map(|s| (s, Ask::Buffered))
                    }
                    _ => None,
                },
                _ => None,
            };
            if let Some((sid, ask)) = found {
                out.push(Site {
                    fid,
                    blk: BlockId(b as u32),
                    sid,
                    ask,
                });
            }
        }
    }
    out
}

/// Fix the branch of every site `proven` answers for to its untaken
/// side, and drop the buffer call of every such `Ask::Taken` site;
/// answers how many were fixed.
pub(super) fn settle(module: &mut Module, sites: &[Site], proven: impl Fn(&Site) -> bool) -> usize {
    let mut n = 0;
    for s in sites.iter().filter(|s| proven(s)) {
        let blk = &mut module.funcs[s.fid.0 as usize].blocks[s.blk.0 as usize];
        if s.ask == Ask::Taken {
            blk.insts.clear();
            n += 1;
        } else if let Terminator::CondBr { cond, .. } = &mut blk.term {
            *cond = Operand::ConstBool(false);
            n += 1;
        }
    }
    n
}

/// Route the bagless side of a dying cell's bag test straight to the
/// free, past the buffer-flag test of every `Ask::Buffered` site
/// `leaf` answers for: every cell a slot of the sid holds wears a leaf
/// row (or none), the cycle buffer takes such a cell only while it has
/// a bag, and a live cell never loses its bag, so a dying one with none
/// was never buffered. Answers how many were routed.
pub(super) fn skip_unbagged(
    module: &mut Module,
    sites: &[Site],
    leaf: impl Fn(&Site) -> bool,
) -> usize {
    let Some(seam) = (module.funcs.iter())
        .position(|f| f.blocks.is_empty() && f.name == RUNTIME_LEGS[0])
        .map(|i| FuncId(i as u32))
    else {
        return 0;
    };
    let mut n = 0;
    for s in sites.iter().filter(|s| s.ask == Ask::Buffered && leaf(s)) {
        let f = &mut module.funcs[s.fid.0 as usize];
        let Terminator::CondBr { else_blk: free, .. } = f.blocks[s.blk.0 as usize].term else {
            continue;
        };
        if !flag_test_only(f, s.blk) {
            continue;
        }
        let bag_test = (0..f.blocks.len()).find(|b| match &f.blocks[*b].term {
            Terminator::CondBr {
                then_blk, else_blk, ..
            } if *else_blk == s.blk => {
                let leg = &f.blocks[then_blk.0 as usize];
                leg.term == Terminator::Br(s.blk)
                    && matches!(leg.insts.as_slice(),
                        [call] if matches!(&call.kind, InstKind::Call(c, _) if c.fid() == seam))
            }
            _ => false,
        });
        if let Some(b) = bag_test
            && let Terminator::CondBr { else_blk, .. } = &mut f.blocks[b].term
        {
            *else_blk = free;
            n += 1;
        }
    }
    n
}

/// Block `blk` does nothing but test the cell its deferral writes for
/// the buffer's flag: routing past it skips no other work.
fn flag_test_only(f: &Function, blk: BlockId) -> bool {
    let b = &f.blocks[blk.0 as usize];
    let Terminator::CondBr { cond, then_blk, .. } = &b.term else {
        return false;
    };
    let flag = Operand::ConstI32(((torajs_abi::FLAG_BUFFERED as u32) << 16) as i32);
    let defer = &f.blocks[then_blk.0 as usize].insts;
    match (b.insts.as_slice(), defer.as_slice()) {
        ([word, and, test], [_, store]) => match (&word.kind, &and.kind, &test.kind, &store.kind) {
            (
                InstKind::Load(Type::I32, cell, 4),
                InstKind::BinOp(BinOp::And, Operand::Value(w), m),
                InstKind::ICmp(IPred::Ne, Operand::Value(a), Operand::ConstI32(0)),
                InstKind::Store(_, stored, 4),
            ) => {
                word.result == Some(*w)
                    && *m == flag
                    && and.result == Some(*a)
                    && test.result.map(Operand::Value) == Some(*cond)
                    && cell == stored
            }
            _ => false,
        },
        _ => false,
    }
}
