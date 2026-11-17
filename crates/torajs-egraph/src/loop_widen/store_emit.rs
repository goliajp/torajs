//! The widened path in front of a matched fill loop.
//!
//! ```text
//! entry --> E: [K = the integer bound of an f64 test]
//!              i < 0 or i >= K -----------------------------------> H
//!           rem = K - i ; rem < 8 --------------------------------> H
//!        S: n = rem & -8 ; end = i + n ; w = D + 8*i ; stop = w + 8*n
//!           lane vectors {i, i+1} + 0, 2, 4, 6 ; stride = splat 8
//!        L: per 8 slots: each lane vector (as f64 for an f64 slot)
//!           stored at w + 0, 16, 32, 48 in address order ;
//!           lanes += stride ; w += 64 ; w != stop --> L
//!        C: i = end ; br H
//! ```
//!
//! H is the scalar loop's header; it writes the remaining `K - end`
//! slots, and every case E or the size check turns away, unchanged.
//! The vector path writes exactly the slots the first `n` scalar
//! iterations would, with the same bits: a lane holds the counter's
//! value for that slot, and `vec.sitofp` rounds each lane as the
//! scalar conversion does. `0 <= i < K` keeps `K - i` from wrapping,
//! and `w` meets `stop` exactly, in 64-byte steps, however the
//! addresses wrap. For an f64 test `sitofp i < n`, K is `n` rounded up
//! when that is exact and `i64::MIN` otherwise, so `i < K` holds only
//! where the f64 test does.

use torajs_core::ssa::{
    BinOp, BlockId, Function, IPred, Inst, InstKind, Operand, Terminator, Type, ValueId, VecInst,
    VecOp, VecShape,
};

use super::builder::{Emit, VEC};
use super::emit::retarget;
use super::store_shape::{Bound, Lane, StorePlan};
use crate::int_entry::exit_test::lt_bound;

/// Vector registers each step of the inner loop writes.
const UNROLL: usize = 4;
const LANES: i64 = 2;
const STEP: i64 = UNROLL as i64 * LANES;

/// Install the widened path for `p`; the scalar loop is left as is.
pub(super) fn widen_store(func: &mut Function, p: &StorePlan) {
    let mut e = Emit {
        func,
        block: BlockId(0),
    };
    let entry = e.new_block();
    for &b in &p.entries {
        retarget(&mut e.func.blocks[b.0 as usize].term, p.header, entry);
    }
    e.at(entry);
    let bound = match p.bound {
        Bound::Int(k) => k,
        Bound::F64(n) => lt_bound(e.func, entry, n),
    };
    let i = Operand::Value(p.counter);
    let below = e.icmp(IPred::Slt, i, Operand::ConstI64(0));
    let done = e.icmp(IPred::Sle, bound, i);
    let bad = e.any(vec![below, done]);
    let sized = e.new_block();
    e.cond_br(bad, p.header, sized);
    e.at(sized);
    let rem = e.bin(BinOp::Sub, bound, i);
    let few = e.icmp(IPred::Slt, rem, Operand::ConstI64(STEP));
    let setup = e.new_block();
    e.cond_br(few, p.header, setup);
    e.at(setup);
    let n = e.bin(BinOp::And, rem, Operand::ConstI64(-STEP));
    let end = e.bin(BinOp::Add, i, n);
    let off = e.bin(BinOp::Shl, i, Operand::ConstI64(3));
    let start = e.bin(BinOp::Add, p.dst, off);
    let span = e.bin(BinOp::Shl, n, Operand::ConstI64(3));
    let stop = e.bin(BinOp::Add, start, span);
    let lanes = lane_cells(&mut e, i);
    let stride = e.vec(VecInst::Splat(VecShape::I64x2, Operand::ConstI64(STEP)));
    let cursor = e.value(Type::I64);
    e.copy(cursor, Type::I64, start);
    let body = e.new_block();
    e.term(Terminator::Br(body));
    e.at(body);
    let at = Operand::Value(cursor);
    for (k, &cell) in lanes.iter().enumerate() {
        let val = match p.lane {
            Lane::I64 => Operand::Value(cell),
            Lane::F64 => e.push(
                InstKind::Vec(VecInst::SiToFp(Operand::Value(cell))),
                Type::Vec(VecShape::F64x2),
            ),
        };
        store(&mut e, val, at, 16 * k as u64);
    }
    for &cell in &lanes {
        let next = e.vbin(VecOp::Add, Operand::Value(cell), stride);
        e.copy(cell, VEC, next);
    }
    let next = e.bin(BinOp::Add, at, Operand::ConstI64(16 * UNROLL as i64));
    e.copy(cursor, Type::I64, next);
    let more = e.icmp(IPred::Ne, at, stop);
    let commit = e.new_block();
    e.cond_br(more, body, commit);
    e.at(commit);
    e.copy(p.counter, Type::I64, end);
    e.term(Terminator::Br(p.header));
}

/// The step's lane cells, holding `{i, i+1}`, `{i+2, i+3}`, ... on entry.
fn lane_cells(e: &mut Emit<'_>, i: Operand) -> Vec<ValueId> {
    let succ = e.bin(BinOp::Add, i, Operand::ConstI64(1));
    let pair = e.vec(VecInst::Pair(VecShape::I64x2, i, succ));
    let mut cells = Vec::new();
    for k in 0..UNROLL as i64 {
        let start = if k == 0 {
            pair
        } else {
            let d = e.vec(VecInst::Splat(
                VecShape::I64x2,
                Operand::ConstI64(LANES * k),
            ));
            e.vbin(VecOp::Add, pair, d)
        };
        let cell = e.value(VEC);
        e.copy(cell, VEC, start);
        cells.push(cell);
    }
    cells
}

fn store(e: &mut Emit<'_>, val: Operand, ptr: Operand, offset: u64) {
    e.func.blocks[e.block.0 as usize].insts.push(Inst {
        result: None,
        kind: InstKind::Store(val, ptr, offset),
        origin: None,
    });
}
