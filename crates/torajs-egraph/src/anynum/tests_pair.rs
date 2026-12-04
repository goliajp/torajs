use super::*;
use crate::anynum::expand::{expand_number_nodes, is_number_node};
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

/// `total = total + x()` with both addends `any`, as the lowering
/// leaves the int32 pair test after φ promotion; `addend` defines %6.
///
/// ```text
/// bb0: %0 = call n(); %1 = box_int32 0; %2 = copy any %1; %3 = copy i64 0
/// bb1: %4 = sitofp %3; %5 = fcmp olt %4, %0; cond_br %5, bb2, bb8
/// bb2: %6 = <addend>; %7 = any_is_int32 %2; %8 = any_is_int32 %6
///      %9 = and %7, %8; cond_br %9, bb3, bb4
/// bb3: %10 = any_to_int32 %2; %11 = any_to_int32 %6; %12 = add %10, %11
///      %16 = box_int32 %12; %2 = copy any %16; br bb7
/// bb4: %17 = any_is_number %2; cond_br %17, bb5, bb6
/// bb5: %18 = any_to_f64 %2, %7; %19 = any_is_number %6; cond_br %19, bb9, bb6
/// bb9: %20 = any_to_f64 %6, %8; %21 = fadd %18, %20; %22 = box_f64 %21
///      %2 = copy any %22; br bb7
/// bb6: %23 = call add(%2, %6); %2 = copy any %23; br bb7
/// bb7: %24 = add %3, 1; %3 = copy i64 %24; br bb1
/// bb8: call print(%2); ret
/// ```
fn pair_loop(addend: InstKind) -> Module {
    use Type::*;
    let tys = [
        F64, Any, Any, I64, F64, Bool, Any, Bool, Bool, Bool, I64, I64, I64, F64, F64, F64, Any,
        Bool, F64, Bool, F64, F64, Any, Any, I64,
    ];
    let values = (tys.iter())
        .map(|ty| ValueInfo {
            ty: *ty,
            name: None,
        })
        .collect();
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
                inst(6, addend),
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
                inst(2, InstKind::Copy(Any, v(16))),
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
                inst(2, InstKind::Copy(Any, v(23))),
            ],
            br(7),
        ),
        block(
            7,
            vec![
                inst(24, InstKind::BinOp(BinOp::Add, v(3), Operand::ConstI64(1))),
                inst(3, InstKind::Copy(I64, v(24))),
            ],
            br(1),
        ),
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
                inst(2, InstKind::Copy(Any, v(22))),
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

/// The blocks ending in a branch on an `and`.
fn and_branches(f: &torajs_core::ssa::Function) -> usize {
    let ands: Vec<ValueId> = (f.blocks.iter())
        .flat_map(|b| b.insts.iter())
        .filter(|i| matches!(i.kind, InstKind::BinOp(BinOp::And, ..)))
        .filter_map(|i| i.result)
        .collect();
    (f.blocks.iter())
        .filter(|b| matches!(b.term, Terminator::CondBr { cond: Operand::Value(c), .. } if ands.contains(&c)))
        .count()
}

#[test]
fn an_addend_that_may_be_a_double_tests_its_tag_before_the_flag() {
    let mut m = pair_loop(InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        vec![],
    ));
    let stats = unbox_loop_cells(&mut m);
    assert_eq!(stats.loops_versioned, 1);
    assert_eq!(stats.tag_first, 1);
    let f = &m.funcs[1];
    // only the slow loop still branches on the and of the two tests
    assert_eq!(and_branches(f), 1);
    // the copy branches on the addend's tag: an int32 goes on to test
    // the flag, anything else to a double arm whose decode is known
    let tag_tests: Vec<(BlockId, BlockId)> = (f.blocks.iter())
        .filter_map(|b| match b.term {
            Terminator::CondBr {
                cond: Operand::Value(c),
                then_blk,
                else_blk,
            } if b.insts.iter().any(|i| {
                i.result == Some(c) && matches!(i.kind, InstKind::AnyIsInt32(Operand::Value(x)) if x == ValueId(6) || x.0 > 24)
            }) =>
            {
                Some((then_blk, else_blk))
            }
            _ => None,
        })
        .collect();
    assert_eq!(tag_tests.len(), 1);
    let (int, dbl) = tag_tests[0];
    assert!(f.blocks[int.0 as usize].insts.is_empty());
    assert!(dbl.0 < int.0, "the double arm is laid out first");
    // the flag test falls through into the int arm, ahead of the double
    // arm it reaches
    let Terminator::CondBr {
        cond: Operand::Value(flag),
        then_blk,
        else_blk,
    } = f.blocks[int.0 as usize].term
    else {
        panic!("the flag test branches");
    };
    assert_eq!(then_blk.0, int.0 + 1);
    // the int arm's def into the sum leaves the flag it was entered on
    let rewrites = |blk: BlockId| {
        (f.blocks[blk.0 as usize].insts.iter())
            .filter(|i| i.result == Some(flag))
            .count()
    };
    assert_eq!(rewrites(then_blk), 0);
    assert!(else_blk.0 > then_blk.0);
    let known_double = (f.blocks.iter())
        .flat_map(|b| b.insts.iter())
        .filter(|i| matches!(i.kind, InstKind::AnyToF64(_, Operand::ConstBool(false))))
        .count();
    assert_eq!(known_double, 1);
    // the double arm left behind the flag test runs only past an int32
    // tag: its decode is the int32 one
    let known_int = (f.blocks.iter())
        .flat_map(|b| b.insts.iter())
        .filter(|i| matches!(i.kind, InstKind::AnyToF64(_, Operand::ConstBool(true))))
        .count();
    assert_eq!(known_int, 1);
    expand_number_nodes(&mut m);
    assert!(
        (m.funcs[1].blocks.iter())
            .flat_map(|b| b.insts.iter())
            .all(|i| !is_number_node(&i.kind))
    );
}

#[test]
fn an_int32_addend_keeps_its_pair_test() {
    let mut m = pair_loop(InstKind::BoxInt32(Operand::ConstI64(1)));
    let stats = unbox_loop_cells(&mut m);
    assert_eq!(stats.loops_versioned, 1);
    assert_eq!(stats.tag_first, 0);
    assert_eq!(and_branches(&m.funcs[1]), 2);
}

#[test]
fn a_length_addend_keeps_its_pair_test() {
    let mut m = pair_loop(InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        vec![],
    ));
    m.funcs[0].name = "__torajs_any_length_get".into();
    let stats = unbox_loop_cells(&mut m);
    assert_eq!(stats.loops_versioned, 1);
    assert_eq!(stats.tag_first, 0);
    assert_eq!(and_branches(&m.funcs[1]), 2);
}

#[test]
fn a_parameter_addend_tests_its_tag_first() {
    let mut m = pair_loop(InstKind::Copy(Type::Any, v(25)));
    let f = &mut m.funcs[1];
    f.values.push(ValueInfo {
        ty: Type::Any,
        name: None,
    });
    f.params = vec![ValueId(25)];
    let stats = unbox_loop_cells(&mut m);
    assert_eq!(stats.loops_versioned, 1);
    assert_eq!(stats.tag_first, 1);
    assert_eq!(and_branches(&m.funcs[1]), 1);
}

#[test]
fn the_tag_first_gate_leaves_the_pair_test() {
    let mut m = pair_loop(InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        vec![],
    ));
    // SAFETY: nextest runs each test in its own process, so no other
    // thread reads the variable while it is set
    unsafe {
        std::env::set_var("TORAJS_ANYNUM_TAG_FIRST_OFF", "1");
    }
    crate::pass_gates::arm();
    let stats = unbox_loop_cells(&mut m);
    unsafe {
        std::env::remove_var("TORAJS_ANYNUM_TAG_FIRST_OFF");
    }
    crate::pass_gates::arm();
    assert_eq!(stats.loops_versioned, 1);
    assert_eq!(stats.tag_first, 0);
    assert_eq!(and_branches(&m.funcs[1]), 2);
}

/// The blocks ending in a branch on a number test.
fn number_branches(f: &torajs_core::ssa::Function) -> usize {
    let tests: Vec<ValueId> = (f.blocks.iter())
        .flat_map(|b| b.insts.iter())
        .filter(|i| matches!(i.kind, InstKind::AnyIsNumber(_)))
        .filter_map(|i| i.result)
        .collect();
    (f.blocks.iter())
        .filter(|b| matches!(b.term, Terminator::CondBr { cond: Operand::Value(c), .. } if tests.contains(&c)))
        .count()
}

/// `pair_loop` with a call addend made a cell: a second def of %6 goes
/// into bb0, and with `after_tag` a third into bb2 after its tag test.
fn cell_addend(after_tag: bool) -> usize {
    let mut m = pair_loop(InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        vec![],
    ));
    let f = &mut m.funcs[1];
    f.blocks[0].insts.push(inst(
        6,
        InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(0)), vec![]),
    ));
    if after_tag {
        f.blocks[2].insts.push(inst(
            6,
            InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(0)), vec![]),
        ));
    }
    let stats = unbox_loop_cells(&mut m);
    assert_eq!(stats.tag_first, 1);
    number_branches(&m.funcs[1])
}

#[test]
fn a_cell_addend_keeps_its_number_test_only_when_written_past_its_tag() {
    let mut m = pair_loop(InstKind::Call(
        torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
        vec![],
    ));
    unbox_loop_cells(&mut m);
    let one_def = number_branches(&m.funcs[1]);
    assert_eq!(cell_addend(false), one_def);
    assert_eq!(cell_addend(true), one_def + 1);
}
