use super::tests::{block, inst, v};
use super::*;
use crate::null_check_fold::str_reads::STR_IS_LATIN1;
use torajs_core::ssa::{BinOp, FuncId, IPred, InstKind, SigId, Type, ValueInfo};

const RECV: i64 = (torajs_abi::FLAG_CLOSURE_RECV_FIRST as i64) << 48;

/// A higher-order lane's loop inside another, its callback read anew on
/// every outer pass and its receiver bit tested once ahead of the inner
/// loop (`%4`); each step calls one of two entries:
///
/// ```text
/// bb0: %0 = call f()                      ; the callback cell
///      %9 = copy i64 0                    ; o
///      br bb1
/// bb1: %1 = icmp slt %9, 3 ; cond_br %1, bb2, bb8
/// bb2: %2 = load i64 %0 ; %3 = and %2, <mask> ; %4 = icmp ne %3, 0
///      %5 = copy i64 0                    ; i
///      br bb3
/// bb3: %6 = icmp slt %5, 10 ; cond_br %6, bb4, bb7
/// bb4: cond_br %4, bb5, bb6
/// bb5: %7 = call kernel() ; br bb9
/// bb6: %8 = call native() ; br bb9
/// bb7: %10 = add %9, 1 ; %9 = copy %10 ; br bb1
/// bb8: ret 0
/// bb9: %11 = add %5, 1 ; %5 = copy %11 ; br bb3
/// ```
fn nested_callback_loop(cell_ty: Type, mask: i64) -> Module {
    let tys = [
        cell_ty,
        Type::Bool,
        Type::I64,
        Type::I64,
        Type::Bool,
        Type::I64,
        Type::Bool,
        Type::I64,
        Type::I64,
        Type::I64,
        Type::I64,
        Type::I64,
    ];
    let values = tys
        .iter()
        .map(|ty| ValueInfo {
            ty: *ty,
            name: None,
        })
        .collect();
    let br = |b: u32| Terminator::Br(BlockId(b));
    let cond_br = |c: u32, t: u32, e: u32| Terminator::CondBr {
        cond: v(c),
        then_blk: BlockId(t),
        else_blk: BlockId(e),
    };
    let zero = || Operand::ConstI64(0);
    let f = Function {
        name: "f".into(),
        params: vec![],
        ret: Type::I64,
        blocks: vec![
            block(
                0,
                vec![
                    inst(
                        0,
                        InstKind::Call(
                            torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                            vec![],
                        ),
                    ),
                    inst(9, InstKind::Copy(Type::I64, zero())),
                ],
                br(1),
            ),
            block(
                1,
                vec![inst(
                    1,
                    InstKind::ICmp(IPred::Slt, v(9), Operand::ConstI64(3)),
                )],
                cond_br(1, 2, 8),
            ),
            block(
                2,
                vec![
                    inst(2, InstKind::Load(Type::I64, v(0), 0)),
                    inst(
                        3,
                        InstKind::BinOp(BinOp::And, v(2), Operand::ConstI64(mask)),
                    ),
                    inst(4, InstKind::ICmp(IPred::Ne, v(3), zero())),
                    inst(5, InstKind::Copy(Type::I64, zero())),
                ],
                br(3),
            ),
            block(
                3,
                vec![inst(
                    6,
                    InstKind::ICmp(IPred::Slt, v(5), Operand::ConstI64(10)),
                )],
                cond_br(6, 4, 7),
            ),
            block(4, vec![], cond_br(4, 5, 6)),
            block(
                5,
                vec![inst(
                    7,
                    InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(1)), vec![]),
                )],
                br(9),
            ),
            block(
                6,
                vec![inst(
                    8,
                    InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(2)), vec![]),
                )],
                br(9),
            ),
            block(
                7,
                vec![
                    inst(10, InstKind::BinOp(BinOp::Add, v(9), Operand::ConstI64(1))),
                    inst(9, InstKind::Copy(Type::I64, v(10))),
                ],
                br(1),
            ),
            block(8, vec![], Terminator::Ret(Some(zero()))),
            block(
                9,
                vec![
                    inst(11, InstKind::BinOp(BinOp::Add, v(5), Operand::ConstI64(1))),
                    inst(5, InstKind::Copy(Type::I64, v(11))),
                ],
                br(3),
            ),
        ],
        values,
        current_origin: None,
        origin: Default::default(),
    };
    Module {
        funcs: vec![f],
        ..Module::default()
    }
}

fn tests_left(m: &Module) -> usize {
    (m.funcs[0].blocks.iter())
        .filter(|b| matches!(b.term, Terminator::CondBr { cond, .. } if cond == v(4)))
        .count()
}

#[test]
fn a_receiver_test_is_decided_in_a_nested_loop() {
    let mut m = nested_callback_loop(Type::Closure(SigId(0)), RECV);
    let stats = unswitch_loops(&mut m);
    assert_eq!((stats.loops_unswitched, stats.skipped_nested), (1, 0));
    // the decision ahead of the two inner loops; neither step tests
    assert_eq!(tests_left(&m), 1);
    let calls = |fid: u32| {
        (m.funcs[0].blocks.iter())
            .flat_map(|b| &b.insts)
            .filter(|i| matches!(&i.kind, InstKind::Call(tgt, _) if tgt.fid().0 == fid))
            .count()
    };
    assert_eq!((calls(1), calls(2)), (1, 1));
}

#[test]
fn a_width_test_in_a_nested_loop_stays() {
    let mut m = nested_callback_loop(Type::Str, STR_IS_LATIN1);
    let stats = unswitch_loops(&mut m);
    assert_eq!((stats.loops_unswitched, stats.skipped_nested), (0, 1));
    assert_eq!(tests_left(&m), 1);
}

#[test]
fn the_receiver_bit_of_anything_but_a_closure_is_not_a_receiver_test() {
    // the same header bit is an object's expando flag
    let mut m = nested_callback_loop(Type::Ptr, RECV);
    let stats = unswitch_loops(&mut m);
    assert_eq!(stats.loops_unswitched, 0);
    assert_eq!(tests_left(&m), 1);
}

/// Adds a second callback cell `%12`, its receiver test `%15` read next
/// to the first in bb2, and a step branch on it in bb6:
///
/// ```text
/// bb0:  ... %12 = call f()
/// bb2:  ... %13 = load i64 %12 ; %14 = and %13, <mask> ; %15 = icmp ne %14, 0
/// bb6:  %8 = call native() ; cond_br %15, bb10, bb11
/// bb10: %16 = call kernel2() ; br bb9
/// bb11: br bb9
/// ```
fn with_second_receiver_test(m: &mut Module) {
    let f = &mut m.funcs[0];
    for ty in [
        Type::Closure(SigId(0)),
        Type::I64,
        Type::I64,
        Type::Bool,
        Type::I64,
    ] {
        f.values.push(ValueInfo { ty, name: None });
    }
    f.blocks[0].insts.push(inst(
        12,
        InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(0)), vec![]),
    ));
    f.blocks[2].insts.extend([
        inst(13, InstKind::Load(Type::I64, v(12), 0)),
        inst(
            14,
            InstKind::BinOp(BinOp::And, v(13), Operand::ConstI64(RECV)),
        ),
        inst(15, InstKind::ICmp(IPred::Ne, v(14), Operand::ConstI64(0))),
    ]);
    f.blocks[6].term = Terminator::CondBr {
        cond: v(15),
        then_blk: BlockId(10),
        else_blk: BlockId(11),
    };
    f.blocks.push(block(
        10,
        vec![inst(
            16,
            InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(3)), vec![]),
        )],
        Terminator::Br(BlockId(9)),
    ));
    f.blocks.push(block(11, vec![], Terminator::Br(BlockId(9))));
}

#[test]
fn two_receiver_tests_in_a_nested_loop_stay() {
    // deciding both would copy the inner loop once per answer pair
    let mut m = nested_callback_loop(Type::Closure(SigId(0)), RECV);
    with_second_receiver_test(&mut m);
    let stats = unswitch_loops(&mut m);
    assert_eq!((stats.loops_unswitched, stats.skipped_nested), (0, 1));
    assert_eq!(tests_left(&m), 1);
}
