//! Settles the tag test in front of every inline object drop
//! (`ssa_lower_emit_drop_value::tag_gate`) once every layout is known.
//!
//! The inline drop walks the fields of the slot's own layout. What a
//! slot of a sid can hold besides cells of that layout ([`Holds`]):
//!
//! - a cell of a wider layout that adds a field holding a reference,
//!   or types a shared field otherwise, along the prefix paths
//!   `cell_slot_flow` records (a cell changes static type only along
//!   one): the walk would leave that field held, and the shared
//!   release of a leaf layout would never offer the cell, which may
//!   sit on a cycle through it, to the cycle buffer. A wider layout
//!   whose added fields are all scalars changes neither: its size is
//!   settled by `cell_size`, and its row is a leaf exactly when the
//!   slot's is;
//! - anything at all, where the sid is open: a cell of an unrelated
//!   layout, or one that is no struct (a literal
//!   `Object.defineProperty` promoted keeps its address and wears
//!   another header, with a count where a struct has its class tag).
//!
//! Where the slots hold only their own, the test goes and the drop is
//! what lowering wrote. Elsewhere the test compares the cell's class
//! tag with the sid's own tags, behind the header's type tag where the
//! sid is open, and the miss leg releases the cell by its own row
//! (`__torajs_obj_drop_rc`) or, open, by what its header says. A kept
//! test outside a loop then leaves its site with the whole drop, for
//! one release fn per sid (`outline`). The release kernel of an array
//! of leaf cells (`leaf_arr`) walks the same way, so where its element
//! sid keeps the test the array is released by the runtime's element
//! walk instead (`__torajs_arr_drop_heap`, each element by its own
//! header).

use std::collections::HashMap;

use crate::ast::PropKey;
use crate::ssa::{
    BlockId, FuncId, Function, IPred, InstKind, Module, Operand, StructId, Terminator, Type,
};
use crate::ssa_lower::OBJ_CLASS_TAG_OFF;
use crate::ssa_lower_emit_drop_value::class_drop_cells::emit_tag_in_set;
use crate::ssa_lower_emit_drop_value::tag_gate::UNSETTLED_TAG;

use super::drop_proofs::reach;

mod any_cell;
mod arrays;
pub(super) mod outline;

use any_cell::{emit_own_struct, harden, retest};
pub(super) use arrays::settle_arrays;

const BY_HEADER: &str = "__torajs_value_drop_heap";
const BY_ROW: &str = "__torajs_obj_drop_rc";

/// What the slots of a sid can hold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Holds {
    /// Cells the walk of the sid's own layout releases whole.
    Own,
    /// Struct cells of wider layouts the walk would not.
    Wider,
    /// Any heap cell.
    Any,
}

/// [`Holds`] per sid. `widens` holds the prefix paths `(wide,
/// narrow)`, `open` the sids `cell_slot_flow` found open.
pub(super) fn holds(
    layouts: &[Vec<(PropKey, Type)>],
    widens: &[(StructId, StructId)],
    open: &[bool],
) -> Vec<Holds> {
    let mut out: Vec<Holds> = (open.iter())
        .map(|o| if *o { Holds::Any } else { Holds::Own })
        .collect();
    let mut done = open.to_vec();
    for &(_, narrow) in widens {
        let sid = narrow.0 as usize;
        if std::mem::replace(&mut done[sid], true) {
            continue;
        }
        let base = &layouts[sid];
        let foreign = |w: &u32| {
            let wide = &layouts[*w as usize];
            (wide.iter().skip(base.len())).any(|(_, t)| !t.is_copy())
                || (wide.iter().zip(base)).any(|((_, a), (_, b))| a != b)
        };
        if reach(widens, narrow.0, false).iter().skip(1).any(foreign) {
            out[sid] = Holds::Wider;
        }
    }
    out
}

/// Settle every test in the functions `only` admits by what `holds`
/// says of its sid. A sid's own tags come from `tags`, an anonymous
/// sid the pool never stamped wearing 0. Answers the tests that
/// stayed, each function's in block order.
pub(super) fn settle(
    module: &mut Module,
    holds: impl Fn(u32) -> Holds,
    tags: &HashMap<u32, Vec<u32>>,
    only: impl Fn(usize) -> bool,
) -> Vec<Gate> {
    let find = |name: &str| module.funcs.iter().position(|f| f.name == name);
    let (Some(by_header), Some(by_row)) = (find(BY_HEADER), find(BY_ROW)) else {
        return Vec::new();
    };
    let mut kept = Vec::new();
    for (i, f) in module.funcs.iter_mut().enumerate() {
        if f.blocks.is_empty() || !only(i) {
            continue;
        }
        let mut gone = Vec::new();
        for g in gates(f, i, by_header) {
            let holds = holds(g.sid);
            if holds == Holds::Own {
                gone.push(g);
                continue;
            }
            let own = tags.get(&g.sid).map_or(&[0][..], Vec::as_slice);
            f.blocks[g.blk.0 as usize].insts.clear();
            if holds == Holds::Any {
                retest(f, g.blk, |f| emit_own_struct(f, g.blk, g.cell, own));
            } else {
                if let InstKind::Call(fid, _) = &mut f.blocks[g.heap.0 as usize].insts[0].kind {
                    *fid = FuncId(by_row as u32);
                }
                retest(f, g.blk, |f| emit_tag_in_set(f, g.blk, g.cell, own));
            }
            kept.push(g);
        }
        drop_gates(f, &gone);
    }
    kept
}

/// A unit's bodies, which no scan read: their slots may hold anything.
pub(super) fn settle_unit(module: &mut Module, tags: &HashMap<u32, Vec<u32>>) {
    let unit: Vec<usize> = module.unit_code.iter().map(|f| f.0 as usize).collect();
    settle(module, |_| Holds::Any, tags, |i| unit.contains(&i));
    settle_arrays(module, |_| true, |i| unit.contains(&i));
}

/// Follow the tests that stayed through the blocks `call_holds`
/// removed (`moved`: each function's old block number to its new one,
/// `u32::MAX` for a block removed or merged into another). A test
/// that lost one of its blocks, as one inside a removed piece, leaves
/// the list: it is gone, or stays inline in the block it merged into.
pub(super) fn renumber(kept: &mut Vec<Gate>, moved: &HashMap<FuncId, Vec<u32>>) {
    kept.retain_mut(|g| {
        let Some(to) = moved.get(&FuncId(g.func as u32)) else {
            return true;
        };
        let mut live = true;
        for b in [&mut g.blk, &mut g.dec, &mut g.heap] {
            *b = BlockId(to[b.0 as usize]);
            live &= b.0 != u32::MAX;
        }
        live
    });
}

/// One test: the function and block it sits in, the cell and its
/// slot's sid, the drop lowering wrote (`dec`) and the miss leg.
pub(super) struct Gate {
    func: usize,
    blk: BlockId,
    cell: Operand,
    sid: u32,
    dec: BlockId,
    heap: BlockId,
}

/// The unsettled tests of `f`: a block that loads the cell's tag,
/// compares it with [`UNSETTLED_TAG`] and branches on that, its miss
/// leg one call of `__torajs_value_drop_heap` on the cell. Nothing
/// between lowering and here rewrites one, and one that did not match
/// would stay unsettled, every cell released by the runtime.
fn gates(f: &Function, func: usize, by_header: usize) -> Vec<Gate> {
    let mut out = Vec::new();
    let unsettled = Operand::ConstI32(UNSETTLED_TAG);
    for (b, blk) in f.blocks.iter().enumerate() {
        let [load, cmp] = blk.insts.as_slice() else {
            continue;
        };
        let (InstKind::Load(Type::I32, cell, OBJ_CLASS_TAG_OFF), Some(t)) =
            (&load.kind, load.result)
        else {
            continue;
        };
        if cmp.kind != InstKind::ICmp(IPred::Eq, Operand::Value(t), unsettled) {
            continue;
        }
        let gate = match (&blk.term, cell) {
            (
                Terminator::CondBr {
                    cond: Operand::Value(c),
                    then_blk,
                    else_blk,
                },
                Operand::Value(v),
            ) if cmp.result == Some(*c) => match f.value_type(*v) {
                Type::Obj(sid) => Some(Gate {
                    func,
                    blk: BlockId(b as u32),
                    cell: *cell,
                    sid: sid.0,
                    dec: *then_blk,
                    heap: *else_blk,
                }),
                _ => None,
            },
            _ => None,
        };
        let releases = |g: &Gate| {
            matches!(f.blocks[g.heap.0 as usize].insts.as_slice(), [call]
                if matches!(&call.kind, InstKind::Call(fid, args)
                    if fid.0 as usize == by_header && args.as_slice() == [*cell]))
        };
        match gate {
            Some(g) if releases(&g) => out.push(g),
            _ => panic!("{}: a tag test left lowering in another shape", f.name),
        }
    }
    out
}

/// Take the tests out: every branch to one goes straight to the drop,
/// and the test and its miss leg are left empty and unreached.
fn drop_gates(f: &mut Function, gone: &[Gate]) {
    if gone.is_empty() {
        return;
    }
    let mut to: Vec<Option<BlockId>> = vec![None; f.blocks.len()];
    for g in gone {
        to[g.blk.0 as usize] = Some(g.dec);
        f.blocks[g.blk.0 as usize].insts.clear();
        f.blocks[g.blk.0 as usize].term = Terminator::Br(g.dec);
        f.blocks[g.heap.0 as usize].insts.clear();
    }
    let past = |t: &mut BlockId| {
        if let Some(dec) = to[t.0 as usize] {
            *t = dec;
        }
    };
    for blk in &mut f.blocks {
        match &mut blk.term {
            Terminator::Br(t) => past(t),
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => {
                past(then_blk);
                past(else_blk);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
