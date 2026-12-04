use super::*;
use crate::null_check_fold::str_reads::STR_IS_LATIN1;
use torajs_core::ssa::loop_analysis::LoopAnalysis;
use torajs_core::ssa::{BinOp, Block, FuncId, IPred, Inst, InstKind, Type, ValueInfo};

pub(super) fn v(id: u32) -> Operand {
    Operand::Value(ValueId(id))
}

pub(super) fn inst(result: u32, kind: InstKind) -> Inst {
    Inst {
        result: Some(ValueId(result)),
        kind,
        origin: None,
    }
}

pub(super) fn block(id: u32, insts: Vec<Inst>, term: Terminator) -> Block {
    Block {
        id: BlockId(id),
        insts,
        term,
    }
}

/// `for (i = 0; i < 10; i++) total += s.charCodeAt(i)` after the
/// header read of `s` was hoisted, the width test `%3` in the loop:
///
/// ```text
/// bb0: %0 = call f()                    ; the string
///      %1 = load i64 %0
///      %2 = and %1, IS_LATIN1
///      %3 = icmp ne %2, 0
///      %4 = copy i64 0                  ; i
///      %5 = copy i64 0                  ; total
///      br bb1
/// bb1: %6 = icmp slt %4, 10
///      cond_br %6, bb2, bb6
/// bb2: cond_br %3, bb3, bb4
/// bb3: %7 = load_u8_dyn %0 + %4         ; %8 = copy %7 ; br bb5
/// bb4: %9 = load_u16_dyn %0 + 2*%4      ; %8 = copy %9 ; br bb5
/// bb5: %10 = add %5, %8
///      %11 = add %4, 1
///      <extra>
///      %5 = copy i64 %10
///      %4 = copy i64 %11
///      br bb1
/// bb6: ret <ret>
/// ```
fn char_sum_loop(extra: Vec<Inst>, ret: Operand) -> Module {
    let tys = [
        Type::Str,
        Type::I64,
        Type::I64,
        Type::Bool,
        Type::I64,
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
    let mut latch = vec![
        inst(10, InstKind::BinOp(BinOp::Add, v(5), v(8))),
        inst(11, InstKind::BinOp(BinOp::Add, v(4), Operand::ConstI64(1))),
    ];
    latch.extend(extra);
    latch.push(inst(5, InstKind::Copy(Type::I64, v(10))));
    latch.push(inst(4, InstKind::Copy(Type::I64, v(11))));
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
                    inst(1, InstKind::Load(Type::I64, v(0), 0)),
                    inst(
                        2,
                        InstKind::BinOp(BinOp::And, v(1), Operand::ConstI64(STR_IS_LATIN1)),
                    ),
                    inst(3, InstKind::ICmp(IPred::Ne, v(2), Operand::ConstI64(0))),
                    inst(4, InstKind::Copy(Type::I64, Operand::ConstI64(0))),
                    inst(5, InstKind::Copy(Type::I64, Operand::ConstI64(0))),
                ],
                Terminator::Br(BlockId(1)),
            ),
            block(
                1,
                vec![inst(
                    6,
                    InstKind::ICmp(IPred::Slt, v(4), Operand::ConstI64(10)),
                )],
                Terminator::CondBr {
                    cond: v(6),
                    then_blk: BlockId(2),
                    else_blk: BlockId(6),
                },
            ),
            block(
                2,
                vec![],
                Terminator::CondBr {
                    cond: v(3),
                    then_blk: BlockId(3),
                    else_blk: BlockId(4),
                },
            ),
            block(
                3,
                vec![
                    inst(7, InstKind::LoadU8Dyn(v(0), v(4))),
                    inst(8, InstKind::Copy(Type::I64, v(7))),
                ],
                Terminator::Br(BlockId(5)),
            ),
            block(
                4,
                vec![
                    inst(9, InstKind::LoadU16Dyn(v(0), v(4))),
                    inst(8, InstKind::Copy(Type::I64, v(9))),
                ],
                Terminator::Br(BlockId(5)),
            ),
            block(5, latch, Terminator::Br(BlockId(1))),
            block(6, vec![], Terminator::Ret(Some(ret))),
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

/// `for (i < 10) { c = s.charCodeAt(i); for (j < c) total += s.charCodeAt(j) }`:
/// the inner loop branches on the width test `%3`, the outer one on it
/// too, or, with `outer_on_width` false, on its own exit test.
fn nested_char_loops(outer_on_width: bool) -> Module {
    let tys = [
        Type::Str,
        Type::I64,
        Type::I64,
        Type::Bool,
        Type::I64,
        Type::I64,
        Type::Bool,
        Type::I64,
        Type::I64,
        Type::I64,
        Type::I64,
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
                    inst(1, InstKind::Load(Type::I64, v(0), 0)),
                    inst(
                        2,
                        InstKind::BinOp(BinOp::And, v(1), Operand::ConstI64(STR_IS_LATIN1)),
                    ),
                    inst(3, InstKind::ICmp(IPred::Ne, v(2), Operand::ConstI64(0))),
                    inst(4, InstKind::Copy(Type::I64, Operand::ConstI64(0))),
                    inst(5, InstKind::Copy(Type::I64, Operand::ConstI64(0))),
                ],
                br(1),
            ),
            block(
                1,
                vec![inst(
                    6,
                    InstKind::ICmp(IPred::Slt, v(4), Operand::ConstI64(10)),
                )],
                cond_br(6, 2, 12),
            ),
            block(2, vec![], cond_br(if outer_on_width { 3 } else { 6 }, 3, 4)),
            block(
                3,
                vec![
                    inst(7, InstKind::LoadU8Dyn(v(0), v(4))),
                    inst(8, InstKind::Copy(Type::I64, v(7))),
                ],
                br(5),
            ),
            block(
                4,
                vec![
                    inst(9, InstKind::LoadU16Dyn(v(0), v(4))),
                    inst(8, InstKind::Copy(Type::I64, v(9))),
                ],
                br(5),
            ),
            block(
                5,
                vec![inst(10, InstKind::Copy(Type::I64, Operand::ConstI64(0)))],
                br(6),
            ),
            block(
                6,
                vec![inst(12, InstKind::ICmp(IPred::Slt, v(10), v(8)))],
                cond_br(12, 7, 11),
            ),
            block(7, vec![], cond_br(3, 8, 9)),
            block(
                8,
                vec![
                    inst(13, InstKind::LoadU8Dyn(v(0), v(10))),
                    inst(14, InstKind::Copy(Type::I64, v(13))),
                ],
                br(10),
            ),
            block(
                9,
                vec![
                    inst(15, InstKind::LoadU16Dyn(v(0), v(10))),
                    inst(14, InstKind::Copy(Type::I64, v(15))),
                ],
                br(10),
            ),
            block(
                10,
                vec![
                    inst(16, InstKind::BinOp(BinOp::Add, v(5), v(14))),
                    inst(17, InstKind::BinOp(BinOp::Add, v(10), Operand::ConstI64(1))),
                    inst(5, InstKind::Copy(Type::I64, v(16))),
                    inst(10, InstKind::Copy(Type::I64, v(17))),
                ],
                br(6),
            ),
            block(
                11,
                vec![
                    inst(11, InstKind::BinOp(BinOp::Add, v(4), Operand::ConstI64(1))),
                    inst(4, InstKind::Copy(Type::I64, v(11))),
                ],
                br(1),
            ),
            block(12, vec![], Terminator::Ret(Some(v(5)))),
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

/// The blocks that branch on `cond`.
fn branches_on(func: &Function, cond: u32) -> Vec<BlockId> {
    func.blocks
        .iter()
        .filter(|b| matches!(b.term, Terminator::CondBr { cond: c, .. } if c == v(cond)))
        .map(|b| b.id)
        .collect()
}

pub(super) fn has(func: &Function, body: &[BlockId], pick: impl Fn(&InstKind) -> bool) -> bool {
    body.iter().any(|b| {
        func.blocks[b.0 as usize]
            .insts
            .iter()
            .any(|i| pick(&i.kind))
    })
}

#[test]
fn width_test_decided_once_in_front_of_two_loops() {
    let mut m = char_sum_loop(vec![], v(5));
    let stats = unswitch_loops(&mut m);
    assert_eq!(stats.loops_unswitched, 1);
    assert_eq!((stats.skipped_escaping, stats.skipped_budget), (0, 0));
    let f = &m.funcs[0];
    assert!(
        f.blocks
            .iter()
            .enumerate()
            .all(|(i, b)| b.id.0 as usize == i)
    );
    let dom = DominatorTree::compute(f);
    let loops = LoopAnalysis::compute(f, &dom);
    assert_eq!(loops.loops().len(), 2);
    // the one branch on %3 sits outside both loops and enters one each way
    let [pre] = branches_on(f, 3)[..] else {
        panic!("one branch on the width test");
    };
    assert!(loops.loops().iter().all(|l| !l.contains(&pre)));
    let Terminator::CondBr {
        then_blk, else_blk, ..
    } = f.blocks[pre.0 as usize].term
    else {
        unreachable!()
    };
    let byte = loops.loops().iter().find(|l| l.header == then_blk).unwrap();
    let half = loops.loops().iter().find(|l| l.header == else_blk).unwrap();
    let u8 = |k: &InstKind| matches!(k, InstKind::LoadU8Dyn(..));
    let u16 = |k: &InstKind| matches!(k, InstKind::LoadU16Dyn(..));
    assert!(has(f, &byte.body, u8) && !has(f, &byte.body, u16));
    assert!(has(f, &half.body, u16) && !has(f, &half.body, u8));
    // the accumulator cell is shared: the exit reads it as it was
    let rets: Vec<_> = f
        .blocks
        .iter()
        .filter(|b| matches!(b.term, Terminator::Ret(_)))
        .collect();
    assert_eq!(rets.len(), 1);
    assert_eq!(rets[0].term, Terminator::Ret(Some(v(5))));
    let defs_of_5 = f
        .blocks
        .iter()
        .flat_map(|b| &b.insts)
        .filter(|i| i.result == Some(ValueId(5)))
        .count();
    assert_eq!(defs_of_5, 3);
}

#[test]
fn a_value_read_after_the_loop_keeps_it_whole() {
    let mut m = char_sum_loop(vec![], v(10));
    let stats = unswitch_loops(&mut m);
    assert_eq!(stats.loops_unswitched, 0);
    assert_eq!(stats.skipped_escaping, 1);
    assert_eq!(branches_on(&m.funcs[0], 3).len(), 1);
}

#[test]
fn a_test_the_loop_recomputes_is_not_invariant() {
    // %3 written again in the latch: a cell, not a single def outside
    let again = vec![inst(
        3,
        InstKind::ICmp(IPred::Ne, v(2), Operand::ConstI64(0)),
    )];
    let mut m = char_sum_loop(again, v(5));
    let stats = unswitch_loops(&mut m);
    assert_eq!(stats, LoopUnswitchStats::default());
    assert_eq!(m.funcs[0].blocks.len(), 7);
}

#[test]
fn a_body_past_the_budget_is_left_alone() {
    let padding: Vec<Inst> = (0..BODY_INST_BUDGET)
        .map(|_| inst(11, InstKind::BinOp(BinOp::Add, v(11), Operand::ConstI64(0))))
        .collect();
    let mut m = char_sum_loop(padding, v(5));
    let stats = unswitch_loops(&mut m);
    assert_eq!(stats.loops_unswitched, 0);
    assert_eq!(stats.skipped_budget, 1);
}

#[test]
fn one_decision_covers_the_loop_inside() {
    let mut m = nested_char_loops(true);
    let stats = unswitch_loops(&mut m);
    assert_eq!(stats.loops_unswitched, 1);
    let f = &m.funcs[0];
    assert_eq!(branches_on(f, 3).len(), 1);
    let dom = DominatorTree::compute(f);
    let loops = LoopAnalysis::compute(f, &dom);
    assert_eq!(loops.loops().len(), 4);
    // each loop reads one width only
    let u8 = |k: &InstKind| matches!(k, InstKind::LoadU8Dyn(..));
    let u16 = |k: &InstKind| matches!(k, InstKind::LoadU16Dyn(..));
    assert!(
        loops
            .loops()
            .iter()
            .all(|l| has(f, &l.body, u8) != has(f, &l.body, u16))
    );
}

#[test]
fn a_loop_inside_another_is_left_alone() {
    // the outer loop's counter step is read after it, so the outer
    // loop stays whole; the inner one is then not taken on its own
    let mut m = nested_char_loops(false);
    m.funcs[0].blocks[12].term = Terminator::Ret(Some(v(11)));
    let stats = unswitch_loops(&mut m);
    assert_eq!(stats.loops_unswitched, 0);
    assert_eq!((stats.skipped_escaping, stats.skipped_nested), (1, 1));
    assert_eq!(m.funcs[0].blocks.len(), 13);
}
