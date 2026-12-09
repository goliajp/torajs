//! Settles the stand-in tag test in front of every inline object drop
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
//! Where the slots hold only their own, the stand-in goes and the drop
//! is what lowering wrote. Elsewhere it becomes a test of the cell's
//! class tag against the sid's own tags, behind the header's type tag
//! where the sid is open, whose miss leg releases the cell by its row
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
    BlockId, FuncId, Function, InstKind, Module, Operand, StructId, Terminator, Type,
};
use crate::ssa_lower_emit_drop_value::class_drop_cells::emit_tag_in_set;

use super::drop_proofs::reach;

mod any_cell;
mod arrays;
mod class_drops;
pub(super) mod outline;
mod trim;

use any_cell::{emit_own_struct, harden, retest};
pub(super) use arrays::settle_arrays;
pub(super) use class_drops::{harden_class_drops, print as print_class_drops};
use outline::{Frees, Late};
pub(super) use trim::trim;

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

/// Settle every stand-in test in the functions `only` admits by what
/// `holds` says of its sid. A sid's own tags come from `tags`, an
/// anonymous sid the pool never stamped wearing 0. Answers the tests
/// that stayed, each function's in block order, how many there were
/// in all, and the functions a test went from, each left with the
/// empty block it sat in.
pub(super) fn settle(
    module: &mut Module,
    frees: &Frees,
    holds: impl Fn(u32) -> Holds,
    tags: &HashMap<u32, Vec<u32>>,
    only: impl Fn(usize) -> bool,
) -> (Vec<Gate>, usize, Vec<usize>) {
    let (mut kept, mut found, mut emptied) = (Vec::new(), 0, Vec::new());
    for (i, f) in module.funcs.iter_mut().enumerate() {
        if f.blocks.is_empty() || !only(i) {
            continue;
        }
        let mut gone = Vec::new();
        for mut g in gates(f, i, frees.mark) {
            found += 1;
            let holds = holds(g.sid);
            if holds == Holds::Own {
                gone.push(g);
                continue;
            }
            // the miss leg releases the cell and rejoins past the drop
            let release = if holds == Holds::Any {
                frees.by_header
            } else {
                frees.by_row
            };
            let heap = f.add_block();
            f.append_void(heap, InstKind::call(release, vec![g.cell]));
            f.set_term(heap, Terminator::Br(g.heap));
            g.heap = heap;
            let test = &mut f.blocks[g.blk.0 as usize];
            test.insts.clear();
            if let Terminator::CondBr { else_blk, .. } = &mut test.term {
                *else_blk = heap;
            }
            let own = tags.get(&g.sid).map_or(&[0][..], Vec::as_slice);
            if holds == Holds::Any {
                retest(f, g.blk, |f| emit_own_struct(f, g.blk, g.cell, own));
            } else {
                retest(f, g.blk, |f| emit_tag_in_set(f, g.blk, g.cell, own));
            }
            kept.push(g);
        }
        if !gone.is_empty() {
            emptied.push(i);
        }
        drop_gates(f, &gone);
    }
    (kept, found, emptied)
}

/// A unit's bodies, which no scan read: their slots may hold anything.
/// That settles the last of the `marks` stand-ins lowering left. One
/// left in another shape is never defined and would fail the link, so
/// fewer found than lowered refuses the module.
pub(super) fn settle_unit(
    module: &mut Module,
    tags: &HashMap<u32, Vec<u32>>,
    late: &Late,
    marks: usize,
) {
    let (frees, mut found) = (&late.frees, late.found);
    if !module.unit_code.is_empty() {
        let unit: Vec<usize> = module.unit_code.iter().map(|f| f.0 as usize).collect();
        found += settle(module, frees, |_| Holds::Any, tags, |i| unit.contains(&i)).1;
        settle_arrays(module, frees, |_| true, |i| unit.contains(&i));
    }
    assert!(
        found >= marks,
        "{found} of {marks} stand-in tag tests found"
    );
    debug_assert_eq!(marks_left(module, frees.mark), 0);
}

/// The stand-in tests left anywhere in the module.
pub(super) fn marks_left(module: &Module, mark: crate::ssa::Kernel) -> usize {
    let insts = (module.funcs.iter())
        .flat_map(|f| &f.blocks)
        .flat_map(|b| &b.insts);
    insts
        .filter(|i| matches!(&i.kind, InstKind::Call(fid, _) if *fid == mark.into()))
        .count()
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
/// slot's sid, the drop lowering wrote (`dec`) and the miss leg (the
/// block past the drop until the test is settled).
pub(super) struct Gate {
    func: usize,
    blk: BlockId,
    cell: Operand,
    sid: u32,
    dec: BlockId,
    heap: BlockId,
}

/// The stand-in tests of `f`: a block whose one instruction calls
/// `mark` on the cell and branches on the answer. Nothing between
/// lowering and here rewrites one; a call of `mark` in any other block
/// is left for the count the caller holds it to.
fn gates(f: &Function, func: usize, mark: crate::ssa::Kernel) -> Vec<Gate> {
    let mut out = Vec::new();
    for (b, blk) in f.blocks.iter().enumerate() {
        let [call] = blk.insts.as_slice() else {
            continue;
        };
        let InstKind::Call(fid, args) = &call.kind else {
            continue;
        };
        if fid.fid() != mark {
            continue;
        }
        let gate = match (args.as_slice(), &blk.term) {
            (
                [Operand::Value(v)],
                Terminator::CondBr {
                    cond: Operand::Value(c),
                    then_blk,
                    else_blk,
                },
            ) if call.result == Some(*c) => match f.value_type(*v) {
                Type::Obj(sid) => Some(Gate {
                    func,
                    blk: BlockId(b as u32),
                    cell: Operand::Value(*v),
                    sid: sid.0,
                    dec: *then_blk,
                    heap: *else_blk,
                }),
                _ => None,
            },
            _ => None,
        };
        match gate {
            Some(g) => out.push(g),
            None => panic!("{}: a tag test left lowering in another shape", f.name),
        }
    }
    out
}

/// Take the tests out: every branch to one goes straight to the drop,
/// and the test is left empty and unreached.
fn drop_gates(f: &mut Function, gone: &[Gate]) {
    if gone.is_empty() {
        return;
    }
    let mut to: Vec<Option<BlockId>> = vec![None; f.blocks.len()];
    for g in gone {
        to[g.blk.0 as usize] = Some(g.dec);
        f.blocks[g.blk.0 as usize].insts.clear();
        f.blocks[g.blk.0 as usize].term = Terminator::Br(g.dec);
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
