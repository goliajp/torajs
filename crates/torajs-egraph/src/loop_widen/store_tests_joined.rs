//! A fill loop whose header tests `i < K` in front of an f64 test,
//! `o = or (icmp slt i, K), (fcmp olt x, n)`: the widened path runs up
//! to `K`, the scalar loop takes the rest, the f64 test included. And
//! one whose header tests `sitofp i < n` alone: the widened path runs
//! up to `n` rounded up.

use torajs_core::ssa::{
    BinOp, FPred, Function, IPred, InstKind, Operand, Terminator, Type, ValueId,
};

use super::store_interp::run;
use super::store_tests::{D, Slot, c, def, fill, steps, v, widened};

/// `fill(slot)` with the header's test made `or (i < K), (x < n)`,
/// `n = sitofp (K + 3)`: the f64 half keeps the loop going three slots
/// past `K`. `x` is the header's own `sitofp i` (%4) when `shared`,
/// else one for the test alone (%14).
fn joined(slot: Slot, shared: bool, f64_left: Operand) -> Function {
    let mut f = fill(slot);
    for (n, ty) in [(10, Type::Bool), (11, Type::Bool), (12, Type::F64)] {
        f.values[n].ty = ty;
    }
    f.values[14].ty = Type::F64;
    f.blocks[0].insts.extend([
        def(13, InstKind::BinOp(BinOp::Add, v(1), c(3))),
        def(12, InstKind::SiToFp(v(13))),
    ]);
    let head = &mut f.blocks[1].insts;
    if !shared {
        head.push(def(14, InstKind::SiToFp(v(3))));
    }
    head.extend([
        def(10, InstKind::FCmp(FPred::Olt, f64_left, v(12))),
        def(11, InstKind::BinOp(BinOp::Or, v(5), v(10))),
    ]);
    if let Terminator::CondBr { cond, .. } = &mut f.blocks[1].term {
        *cond = v(11);
    }
    f
}

#[test]
fn the_integer_half_of_a_joined_test_bounds_the_widened_path() {
    let forms = [
        joined(Slot::Int, false, v(14)),
        joined(Slot::HeaderF64, true, v(4)),
        joined(Slot::HeaderF64, false, v(14)),
        joined(Slot::BodyF64, false, v(14)),
    ];
    let runs = [
        (0, 0),
        (7, 0),
        (8, 0),
        (9, 0),
        (17, 3),
        (40, 0),
        (12, -1),
        (5, 9),
    ];
    for f in forms {
        let (n, wide) = widened(f.clone());
        assert_eq!(n, 1);
        for (k, i0) in runs {
            let (a, b) = (run(&f, [D, k, i0]), run(&wide, [D, k, i0]));
            assert_eq!(a.mem, b.mem, "K {k} i0 {i0}");
            assert_eq!(a.ret, b.ret, "K {k} i0 {i0}");
            assert_eq!(b.vector_stores, 4 * steps(k, i0), "K {k} i0 {i0}");
        }
    }
}

#[test]
fn a_bound_no_counter_is_below_leaves_the_f64_half_every_slot() {
    // `int_entry` gives the integer half `i64::MIN` when the f64 bound
    // has no exact integer rounding; the K + 3 of `joined` then wraps
    let f = joined(Slot::Int, false, v(14));
    let (_, wide) = widened(f.clone());
    for i0 in [0, 5, -3] {
        let (a, b) = (run(&f, [D, i64::MIN, i0]), run(&wide, [D, i64::MIN, i0]));
        assert_eq!(a.mem, b.mem, "i0 {i0}");
        assert_eq!(b.vector_stores, 0);
    }
}

#[test]
fn a_joined_test_off_the_shape_is_left_alone() {
    // the f64 half reads a value the body computes
    let body_read = joined(Slot::BodyF64, false, v(6));
    // both halves integer compares
    let mut two_ints = joined(Slot::Int, false, v(14));
    two_ints.blocks[1].insts[2] = def(10, InstKind::ICmp(IPred::Slt, v(3), v(13)));
    // the integer half is not `i < K`
    let mut sle = joined(Slot::Int, false, v(14));
    sle.blocks[1].insts[0] = def(5, InstKind::ICmp(IPred::Sle, v(3), v(1)));
    // the or is not what the branch reads
    let mut other = joined(Slot::Int, false, v(14));
    if let Terminator::CondBr { cond, .. } = &mut other.blocks[1].term {
        *cond = v(5);
    }
    for f in [body_read, two_ints, sle, other] {
        assert_eq!(widened(f).0, 0);
    }
}

/// `fill(slot)` with the header's test made `sitofp i < n` for the
/// constant `n`: the loop as `int_entry` leaves it when its copy bought
/// nothing, the conversion read by the body as well.
fn f64_test(slot: Slot, n: f64) -> Function {
    let mut f = fill(slot);
    f.values[10].ty = Type::Bool;
    f.values[12].ty = Type::F64;
    f.blocks[0]
        .insts
        .push(def(12, InstKind::Copy(Type::F64, Operand::ConstF64(n))));
    let head = &mut f.blocks[1].insts;
    head.retain(|i| i.result != Some(ValueId(5)));
    if slot != Slot::HeaderF64 {
        head.push(def(4, InstKind::SiToFp(v(3))));
    }
    head.push(def(10, InstKind::FCmp(FPred::Olt, v(4), v(12))));
    if let Terminator::CondBr { cond, .. } = &mut f.blocks[1].term {
        *cond = v(10);
    }
    f
}

#[test]
fn an_f64_test_bounds_the_widened_path_by_its_rounded_bound() {
    let ns = [
        0.0,
        0.5,
        7.0,
        7.5,
        8.0,
        9.0,
        17.25,
        40.0,
        -3.0,
        f64::NAN,
        f64::NEG_INFINITY,
    ];
    for slot in [Slot::Int, Slot::HeaderF64, Slot::BodyF64] {
        for n in ns {
            let f = f64_test(slot, n);
            let (count, wide) = widened(f.clone());
            assert_eq!(count, 1);
            let nb = if n.is_finite() {
                n.ceil() as i64
            } else {
                i64::MIN
            };
            for i0 in [0, 3, -1, 9] {
                let (a, b) = (run(&f, [D, 0, i0]), run(&wide, [D, 0, i0]));
                assert_eq!(a.mem, b.mem, "n {n} i0 {i0}");
                assert_eq!(a.ret, b.ret, "n {n} i0 {i0}");
                assert_eq!(b.vector_stores, 4 * steps(nb, i0), "n {n} i0 {i0}");
            }
        }
    }
}

#[test]
fn an_f64_test_off_the_shape_is_left_alone() {
    // `n < x`, `x <= n`, and an image of something other than the counter
    let mut flipped = f64_test(Slot::Int, 9.0);
    flipped.blocks[1].insts[1] = def(10, InstKind::FCmp(FPred::Olt, v(12), v(4)));
    let mut ole = f64_test(Slot::Int, 9.0);
    ole.blocks[1].insts[1] = def(10, InstKind::FCmp(FPred::Ole, v(4), v(12)));
    let mut other = f64_test(Slot::Int, 9.0);
    other.blocks[1].insts[0] = def(4, InstKind::SiToFp(v(1)));
    for f in [flipped, ole, other] {
        assert_eq!(widened(f).0, 0);
    }
}
