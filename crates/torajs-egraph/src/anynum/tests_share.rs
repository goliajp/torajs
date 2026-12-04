use super::*;
use torajs_core::ssa::{
    BinOp, Block, FPred, FuncId, Inst, InstKind, Operand, Terminator, Type, ValueId, ValueInfo,
};

fn v(id: u32) -> Operand {
    Operand::Value(ValueId(id))
}

fn inst(result: u32, kind: InstKind) -> Inst {
    Inst {
        result: Some(ValueId(result)),
        kind,
        origin: None,
    }
}

fn block(id: u32, insts: Vec<Inst>, term: Terminator) -> Block {
    Block {
        id: BlockId(id),
        insts,
        term,
    }
}

fn cond(c: u32, t: u32, e: u32) -> Terminator {
    Terminator::CondBr {
        cond: v(c),
        then_blk: BlockId(t),
        else_blk: BlockId(e),
    }
}

fn br(t: u32) -> Terminator {
    Terminator::Br(BlockId(t))
}

/// `total = total + x()` whose arms store the sum into a result cell
/// %25 that the end of the trip copies into `total` (%2); `latch` runs
/// ahead of that copy.
///
/// ```text
/// bb0: %0 = call n(); %1 = box_int32 0; %2 = copy any %1; %3 = copy i64 0
/// bb1: %4 = sitofp %3; %5 = fcmp olt %4, %0; cond_br %5, bb2, bb8
/// bb2: %6 = call x(); %7 = any_is_int32 %2; %8 = any_is_int32 %6
///      %9 = and %7, %8; cond_br %9, bb3, bb4
/// bb3: %10 = any_to_int32 %2; %11 = any_to_int32 %6; %12 = add %10, %11
///      %16 = box_int32 %12; %25 = copy any %16; br bb7
/// bb4: %17 = any_is_number %2; cond_br %17, bb5, bb6
/// bb5: %18 = any_to_f64 %2, %7; %19 = any_is_number %6; cond_br %19, bb9, bb6
/// bb9: %20 = any_to_f64 %6, %8; %21 = fadd %18, %20; %22 = box_f64 %21
///      %25 = copy any %22; br bb7
/// bb6: %23 = call add(%2, %6); %25 = copy any %23; br bb7
/// bb7: <latch>; %2 = copy any %25; %24 = add %3, 1; %3 = copy i64 %24; br bb1
/// bb8: call print(%2); ret
/// ```
fn result_cell_loop(latch: Vec<Inst>) -> Module {
    use Type::*;
    let tys = [
        F64, Any, Any, I64, F64, Bool, Any, Bool, Bool, Bool, I64, I64, I64, F64, F64, F64, Any,
        Bool, F64, Bool, F64, F64, Any, Any, I64, Any, Bool,
    ];
    let values = (tys.iter())
        .map(|ty| ValueInfo {
            ty: *ty,
            name: None,
        })
        .collect();
    let mut tail = latch;
    tail.extend([
        inst(2, InstKind::Copy(Any, v(25))),
        inst(24, InstKind::BinOp(BinOp::Add, v(3), Operand::ConstI64(1))),
        inst(3, InstKind::Copy(I64, v(24))),
    ]);
    let blocks = vec![
        block(
            0,
            vec![
                inst(
                    0,
                    InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(0)), vec![]),
                ),
                inst(1, InstKind::BoxInt32(Operand::ConstI64(0))),
                inst(2, InstKind::Copy(Any, v(1))),
                inst(3, InstKind::Copy(I64, Operand::ConstI64(0))),
            ],
            br(1),
        ),
        block(
            1,
            vec![
                inst(4, InstKind::SiToFp(v(3))),
                inst(5, InstKind::FCmp(FPred::Olt, v(4), v(0))),
            ],
            cond(5, 2, 8),
        ),
        block(
            2,
            vec![
                inst(
                    6,
                    InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(0)), vec![]),
                ),
                inst(7, InstKind::AnyIsInt32(v(2))),
                inst(8, InstKind::AnyIsInt32(v(6))),
                inst(9, InstKind::BinOp(BinOp::And, v(7), v(8))),
            ],
            cond(9, 3, 4),
        ),
        block(
            3,
            vec![
                inst(10, InstKind::AnyToInt32(v(2))),
                inst(11, InstKind::AnyToInt32(v(6))),
                inst(12, InstKind::BinOp(BinOp::Add, v(10), v(11))),
                inst(16, InstKind::BoxInt32(v(12))),
                inst(25, InstKind::Copy(Any, v(16))),
            ],
            br(7),
        ),
        block(
            4,
            vec![inst(17, InstKind::AnyIsNumber(v(2)))],
            cond(17, 5, 6),
        ),
        block(
            5,
            vec![
                inst(18, InstKind::AnyToF64(v(2), v(7))),
                inst(19, InstKind::AnyIsNumber(v(6))),
            ],
            cond(19, 9, 6),
        ),
        block(
            6,
            vec![
                inst(
                    23,
                    InstKind::Call(
                        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                        vec![v(2), v(6)],
                    ),
                ),
                inst(25, InstKind::Copy(Any, v(23))),
            ],
            br(7),
        ),
        block(7, tail, br(1)),
        block(
            8,
            vec![Inst {
                result: None,
                kind: InstKind::Call(
                    torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                    vec![v(2)],
                ),
                origin: None,
            }],
            Terminator::Ret(None),
        ),
        block(
            9,
            vec![
                inst(20, InstKind::AnyToF64(v(6), v(8))),
                inst(21, InstKind::BinOp(BinOp::FAdd, v(18), v(20))),
                inst(22, InstKind::BoxF64(v(21))),
                inst(25, InstKind::Copy(Any, v(22))),
            ],
            br(7),
        ),
    ];
    let mut m = Module::default();
    for (name, blocks, values) in [("ext", vec![], vec![]), ("f", blocks, values)] {
        m.funcs.push(torajs_core::ssa::Function {
            name: name.into(),
            params: vec![],
            ret: Type::Void,
            blocks,
            values,
            current_origin: None,
            origin: Default::default(),
        });
    }
    m
}

/// Copies of one flag lane into another: what a copy between two cells
/// with lanes of their own moves.
fn flag_moves(f: &torajs_core::ssa::Function) -> usize {
    let insts = || f.blocks.iter().flat_map(|b| b.insts.iter());
    let copied: Vec<ValueId> = insts()
        .filter(|i| matches!(i.kind, InstKind::Copy(Type::Bool, _)))
        .filter_map(|i| i.result)
        .collect();
    insts()
        .filter(|i| {
            matches!(i.kind, InstKind::Copy(Type::Bool, Operand::Value(s)) if copied.contains(&s))
        })
        .count()
}

#[test]
fn a_result_cell_shares_the_lanes_of_the_cell_it_is_copied_into() {
    let mut m = result_cell_loop(vec![]);
    let stats = unbox_loop_cells(&mut m);
    assert_eq!(stats.loops_versioned, 1);
    assert_eq!(stats.cells_unboxed, 2);
    assert_eq!(flag_moves(&m.funcs[1]), 0);
}

#[test]
fn a_decode_of_the_destination_read_past_the_sum_keeps_the_lanes_apart() {
    // %26 reads total's int32 test after the arms wrote the sum: on
    // shared lanes it would read the sum's
    let latch = vec![inst(26, InstKind::BinOp(BinOp::And, v(7), v(7)))];
    let mut m = result_cell_loop(latch);
    let stats = unbox_loop_cells(&mut m);
    assert_eq!(stats.loops_versioned, 1);
    assert_eq!(stats.cells_unboxed, 2);
    assert!(flag_moves(&m.funcs[1]) > 0);
}
