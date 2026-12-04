use super::super::tests::{block, has, inst, v};
use super::super::*;
use crate::null_check_fold::str_reads::STR_IS_LATIN1;
use torajs_core::ssa::loop_analysis::LoopAnalysis;
use torajs_core::ssa::{BinOp, FuncId, IPred, Inst, InstKind, Type, ValueInfo};

const FLAG_MASK: i64 = 0x8310 << 48;

/// A store loop with the array's flag test cached in the cell `%3`,
/// read again after the kernel on the cold arm:
///
/// ```text
/// bb0: %0 = call f() ; %1 = load i64 %0 ; %2 = and %1, MASK
///      %3 = copy i64 %2 ; %4 = copy i64 0 ; br bb1
/// bb1: %5 = icmp slt %4, 10 ; cond_br %5, bb2, bb5
/// bb2: %6 = icmp ne %3, 0 ; cond_br %6, bb3, bb4
/// bb3: call g(%0) ; <reread>  ; br bb4
/// bb4: %9 = add %4, 1 ; <latch> ; %4 = copy i64 %9 ; br bb1
/// bb5: ret %4
/// ```
///
/// `<reread>` is `%7 = load i64 %0 ; %8 = and %7, mask ; %3 = copy %8`,
/// on the cold arm or, with `reread_in_latch`, in the latch.
fn flag_store_loop(mask: i64, reread_in_latch: bool) -> Module {
    let tys = [
        Type::Ptr,
        Type::I64,
        Type::I64,
        Type::I64,
        Type::I64,
        Type::Bool,
        Type::Bool,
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
    let reread = vec![
        inst(7, InstKind::Load(Type::I64, v(0), 0)),
        inst(
            8,
            InstKind::BinOp(BinOp::And, v(7), Operand::ConstI64(mask)),
        ),
        inst(3, InstKind::Copy(Type::I64, v(8))),
    ];
    let kernel = Inst {
        result: None,
        kind: InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(1)),
            vec![v(0)],
        ),
        origin: None,
    };
    let (mut cold, mut latch) = (
        vec![kernel],
        vec![inst(
            9,
            InstKind::BinOp(BinOp::Add, v(4), Operand::ConstI64(1)),
        )],
    );
    if reread_in_latch {
        latch.extend(reread);
    } else {
        cold.extend(reread);
    }
    latch.push(inst(4, InstKind::Copy(Type::I64, v(9))));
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
                        InstKind::BinOp(BinOp::And, v(1), Operand::ConstI64(mask)),
                    ),
                    inst(3, InstKind::Copy(Type::I64, v(2))),
                    inst(4, InstKind::Copy(Type::I64, Operand::ConstI64(0))),
                ],
                Terminator::Br(BlockId(1)),
            ),
            block(
                1,
                vec![inst(
                    5,
                    InstKind::ICmp(IPred::Slt, v(4), Operand::ConstI64(10)),
                )],
                cond_br(5, 2, 5),
            ),
            block(
                2,
                vec![inst(
                    6,
                    InstKind::ICmp(IPred::Ne, v(3), Operand::ConstI64(0)),
                )],
                cond_br(6, 3, 4),
            ),
            block(3, cold, Terminator::Br(BlockId(4))),
            block(4, latch, Terminator::Br(BlockId(1))),
            block(5, vec![], Terminator::Ret(Some(v(4)))),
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

fn calls_kernel(k: &InstKind) -> bool {
    matches!(k, InstKind::Call(tgt, _) if tgt.fid() == FuncId(1))
}

#[test]
fn flag_test_clear_at_entry_runs_a_copy_without_the_cold_arm() {
    let mut m = flag_store_loop(FLAG_MASK, false);
    let stats = unswitch_loops(&mut m);
    assert_eq!((stats.loops_unswitched, stats.flag_loops), (1, 1));
    let f = &m.funcs[0];
    let dom = DominatorTree::compute(f);
    let loops = LoopAnalysis::compute(f, &dom);
    assert_eq!(loops.loops().len(), 2);
    let whole = loops
        .loops()
        .iter()
        .find(|l| has(f, &l.body, calls_kernel))
        .expect("the loop as it was keeps the kernel");
    let fast = loops
        .loops()
        .iter()
        .find(|l| !has(f, &l.body, calls_kernel))
        .expect("the copy has no cold arm");
    // the copy tests nothing on the cell; the loop as it was still does
    let tests_cell =
        |k: &InstKind| matches!(k, InstKind::ICmp(IPred::Ne, Operand::Value(ValueId(3)), _));
    assert!(has(f, &whole.body, tests_cell));
    assert!(!has(f, &fast.body, tests_cell));
    // one decision on the entry value: bits set → the loop as it was
    let pre = f
        .blocks
        .iter()
        .find(|b| {
            matches!(b.term, Terminator::CondBr { then_blk, else_blk, .. }
                if then_blk == whole.header && else_blk == fast.header)
        })
        .expect("a block deciding between the two loops");
    assert!(pre.insts.iter().any(|i| tests_cell(&i.kind)));
    assert!(!loops.loops().iter().any(|l| l.contains(&pre.id)));
}

#[test]
fn a_cell_written_outside_the_cold_arm_is_left_alone() {
    let mut m = flag_store_loop(FLAG_MASK, true);
    let stats = unswitch_loops(&mut m);
    assert_eq!(stats, LoopUnswitchStats::default());
    assert_eq!(m.funcs[0].blocks.len(), 6);
}

#[test]
fn a_test_computed_before_the_loop_is_left_alone() {
    // `%6` read the cell once, ahead of the loop: the entry decision
    // would read the cell again and could disagree with it
    let mut m = flag_store_loop(FLAG_MASK, false);
    let test = m.funcs[0].blocks[2].insts.remove(0);
    m.funcs[0].blocks[0].insts.push(test);
    let stats = unswitch_loops(&mut m);
    assert_eq!(stats, LoopUnswitchStats::default());
    assert_eq!(m.funcs[0].blocks.len(), 6);
}

#[test]
fn a_mask_with_bits_below_the_flags_is_not_a_flag_test() {
    let mut m = flag_store_loop(0xff, false);
    let stats = unswitch_loops(&mut m);
    assert_eq!(stats, LoopUnswitchStats::default());
    assert_eq!(m.funcs[0].blocks.len(), 6);
}

#[test]
fn the_loop_kept_for_set_bits_is_not_copied_for_its_width_test() {
    // the store loop above with a string read on the latch path whose
    // width test `%13` is hoisted: bb4 branches on it to bb6 (byte) or
    // bb7 (halfword), both joining the latch, now bb8
    let mut m = flag_store_loop(FLAG_MASK, false);
    let f = &mut m.funcs[0];
    for ty in [
        Type::Str,
        Type::I64,
        Type::I64,
        Type::Bool,
        Type::I64,
        Type::I64,
    ] {
        f.values.push(ValueInfo { ty, name: None });
    }
    f.blocks[0].insts.extend([
        inst(
            10,
            InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(2)), vec![]),
        ),
        inst(11, InstKind::Load(Type::I64, v(10), 0)),
        inst(
            12,
            InstKind::BinOp(BinOp::And, v(11), Operand::ConstI64(STR_IS_LATIN1)),
        ),
        inst(13, InstKind::ICmp(IPred::Ne, v(12), Operand::ConstI64(0))),
    ]);
    let latch = std::mem::take(&mut f.blocks[4].insts);
    f.blocks[4].term = Terminator::CondBr {
        cond: v(13),
        then_blk: BlockId(6),
        else_blk: BlockId(7),
    };
    f.blocks.extend([
        block(
            6,
            vec![inst(14, InstKind::LoadU8Dyn(v(10), v(4)))],
            Terminator::Br(BlockId(8)),
        ),
        block(
            7,
            vec![inst(15, InstKind::LoadU16Dyn(v(10), v(4)))],
            Terminator::Br(BlockId(8)),
        ),
        block(8, latch, Terminator::Br(BlockId(1))),
    ]);
    let stats = unswitch_loops(&mut m);
    assert_eq!((stats.loops_unswitched, stats.flag_loops), (2, 1));
    let f = &m.funcs[0];
    let dom = DominatorTree::compute(f);
    let loops = LoopAnalysis::compute(f, &dom);
    assert_eq!(loops.loops().len(), 3);
    let u8 = |k: &InstKind| matches!(k, InstKind::LoadU8Dyn(..));
    let u16 = |k: &InstKind| matches!(k, InstKind::LoadU16Dyn(..));
    for l in loops.loops() {
        if has(f, &l.body, calls_kernel) {
            assert!(has(f, &l.body, u8) && has(f, &l.body, u16));
        } else {
            assert!(has(f, &l.body, u8) != has(f, &l.body, u16));
        }
    }
    assert_eq!(
        loops
            .loops()
            .iter()
            .filter(|l| has(f, &l.body, calls_kernel))
            .count(),
        1
    );
}

mod multi;
