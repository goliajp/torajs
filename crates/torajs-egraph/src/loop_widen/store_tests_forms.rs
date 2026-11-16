//! Accepted fill-loop forms beyond the plain one: slot values through
//! copies, two widened loops in one function, a header reached from
//! more than one block, and a header conversion read after the loop.

use torajs_core::ssa::{BinOp, BlockId, IPred, InstKind, Terminator, Type};

use super::store_interp::run;
use super::store_tests::{D, Slot, block, c, def, eff, fill, steps, v, widened};

#[test]
fn slot_values_through_copies_are_widened() {
    // %8 = copy i ; xs[i] = %8
    let mut int = fill(Slot::Int);
    int.blocks[2].insts = vec![
        def(8, InstKind::Copy(Type::I64, v(3))),
        eff(InstKind::StoreDynScaled8(v(8), v(0), v(3))),
    ];
    // %8 = copy i ; %6 = sitofp %8 ; %9 = copy %6 ; xs[i] = %9
    let mut float = fill(Slot::Int);
    float.values[9].ty = Type::F64;
    float.blocks[2].insts = vec![
        def(8, InstKind::Copy(Type::I64, v(3))),
        def(6, InstKind::SiToFp(v(8))),
        def(9, InstKind::Copy(Type::F64, v(6))),
        eff(InstKind::StoreDynScaled8(v(9), v(0), v(3))),
    ];
    for f in [int, float] {
        let (n, wide) = widened(f.clone());
        assert_eq!(n, 1);
        for trip in [0, 7, 8, 9, 17, 40] {
            let (a, b) = (run(&f, [D, trip, 0]), run(&wide, [D, trip, 0]));
            assert_eq!(a.mem, b.mem, "trip {trip}");
            assert_eq!(a.ret, b.ret);
            assert_eq!(b.vector_stores, 4 * steps(trip, 0));
        }
    }
}

#[test]
fn a_second_loop_headed_at_the_first_ones_exit_is_widened_too() {
    // loop 1: for (i = i0; i < K; i++) D[i] = i, exiting to block 4;
    // loop 2: for (j = 0; j < K; j++) E[j] = sitofp j, headed at block 4
    let mut f = fill(Slot::Int);
    f.values[10].ty = Type::F64;
    f.values[11].ty = Type::Bool;
    f.blocks[0].insts.extend([
        def(13, InstKind::BinOp(BinOp::Add, v(0), c(0x8000))),
        def(8, InstKind::Copy(Type::I64, c(0))),
    ]);
    f.blocks[4] = block(
        4,
        vec![
            def(10, InstKind::SiToFp(v(8))),
            def(11, InstKind::ICmp(IPred::Slt, v(8), v(1))),
        ],
        Terminator::CondBr {
            cond: v(11),
            then_blk: BlockId(5),
            else_blk: BlockId(7),
        },
    );
    f.blocks.extend([
        block(
            5,
            vec![eff(InstKind::StoreDynScaled8(v(10), v(13), v(8)))],
            Terminator::Br(BlockId(6)),
        ),
        block(
            6,
            vec![
                def(12, InstKind::BinOp(BinOp::Add, v(8), c(1))),
                def(8, InstKind::Copy(Type::I64, v(12))),
            ],
            Terminator::Br(BlockId(4)),
        ),
        block(7, vec![], Terminator::Ret(Some(v(3)))),
    ]);
    let (n, wide) = widened(f.clone());
    assert_eq!(n, 2);
    for (k, i0) in [(0, 0), (9, 0), (17, 3), (40, 0), (24, 30), (12, -1)] {
        let (a, b) = (run(&f, [D, k, i0]), run(&wide, [D, k, i0]));
        assert_eq!(a.mem, b.mem, "K {k} i0 {i0}");
        assert_eq!(a.ret, b.ret);
        assert_eq!(b.vector_stores, 4 * (steps(k, i0) + steps(k, 0)));
    }
}

#[test]
fn every_way_into_the_header_goes_through_the_widened_path() {
    // block 0 branches on K < 20 to blocks 5 and 6, both jump to the header
    let mut f = fill(Slot::Int);
    f.values[10].ty = Type::Bool;
    f.blocks[0]
        .insts
        .push(def(10, InstKind::ICmp(IPred::Slt, v(1), c(20))));
    f.blocks[0].term = Terminator::CondBr {
        cond: v(10),
        then_blk: BlockId(5),
        else_blk: BlockId(6),
    };
    f.blocks.extend([
        block(5, vec![], Terminator::Br(BlockId(1))),
        block(6, vec![], Terminator::Br(BlockId(1))),
    ]);
    let (n, wide) = widened(f.clone());
    assert_eq!(n, 1);
    for (k, i0) in [(0, 0), (8, 0), (19, 2), (20, 0), (37, 1), (64, 0)] {
        let (a, b) = (run(&f, [D, k, i0]), run(&wide, [D, k, i0]));
        assert_eq!(a.mem, b.mem, "K {k} i0 {i0}");
        assert_eq!(a.ret, b.ret);
        assert_eq!(b.vector_stores, 4 * steps(k, i0), "K {k} i0 {i0}");
    }
}

#[test]
fn a_header_conversion_read_after_the_loop_is_still_widened() {
    let mut f = fill(Slot::HeaderF64);
    f.ret = Type::F64;
    f.blocks[4].term = Terminator::Ret(Some(v(4)));
    let (n, wide) = widened(f.clone());
    assert_eq!(n, 1);
    let i0 = (1i64 << 53) - 4;
    for trip in [0, 1, 8, 9, 17, 40] {
        let k = i0 + trip;
        let (a, b) = (run(&f, [D, k, i0]), run(&wide, [D, k, i0]));
        assert_eq!(a.mem, b.mem, "trip {trip}");
        assert_eq!(a.ret, b.ret, "trip {trip}");
        assert_eq!(b.vector_stores, 4 * steps(k, i0));
    }
}
