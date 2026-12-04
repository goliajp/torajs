//! Several decisions planned at once: more than one cell on one copy,
//! and more than one loop of a function, applied in turn on one scan
//! of its definitions.

use super::*;
use crate::float_demote::cfg::successors;
use torajs_core::ssa::Block;

fn calls(f: u32) -> impl Fn(&InstKind) -> bool {
    move |k| matches!(k, InstKind::Call(tgt, _) if tgt.fid().0 == f)
}

fn tests_cell(cell: u32) -> impl Fn(&InstKind) -> bool {
    move |k| matches!(k, InstKind::ICmp(_, Operand::Value(ValueId(c)), _) if *c == cell)
}

fn push_values(f: &mut Function, tys: &[Type]) {
    for ty in tys {
        f.values.push(ValueInfo {
            ty: *ty,
            name: None,
        });
    }
}

/// The blocks a loop's body leaves to.
fn exits(f: &Function, body: &[BlockId]) -> Vec<BlockId> {
    let mut out: Vec<BlockId> = body
        .iter()
        .flat_map(|b| successors(&f.blocks[b.0 as usize].term))
        .filter(|s| !body.contains(s))
        .collect();
    out.sort_by_key(|b| b.0);
    out.dedup();
    out
}

/// The block branching to `then_blk` and `else_blk`.
fn decides(f: &Function, then_blk: BlockId, else_blk: BlockId) -> Option<&Block> {
    f.blocks.iter().find(|b| {
        matches!(b.term, Terminator::CondBr { then_blk: t, else_blk: e, .. }
            if t == then_blk && e == else_blk)
    })
}

/// `flag_store_loop` with a second array's flag test cached in the cell
/// `%13`, tested after the first one's arms join:
///
/// ```text
/// bb0: ... ; %10 = call h() ; %11 = load i64 %10 ; %12 = and %11, MASK
///      %13 = copy i64 %12 ; br bb1
/// bb4: %14 = icmp <pred> %13, 0 ; cond_br %14, bb6, bb7
/// bb6: call k(%10) ; %15 = load i64 %10 ; %16 = and %15, MASK
///      %13 = copy %16 ; br bb7
/// bb7: <the latch bb4 was> ; br bb1
/// ```
///
/// With `Ne` both cold arms run on set bits; with `Eq` the second one
/// runs on clear bits, the other way from the first.
fn two_cell_loop(pred: IPred) -> Module {
    let mut m = flag_store_loop(FLAG_MASK, false);
    let f = &mut m.funcs[0];
    push_values(
        f,
        &[
            Type::Ptr,
            Type::I64,
            Type::I64,
            Type::I64,
            Type::Bool,
            Type::I64,
            Type::I64,
        ],
    );
    f.blocks[0].insts.extend([
        inst(
            10,
            InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(2)), vec![]),
        ),
        inst(11, InstKind::Load(Type::I64, v(10), 0)),
        inst(
            12,
            InstKind::BinOp(BinOp::And, v(11), Operand::ConstI64(FLAG_MASK)),
        ),
        inst(13, InstKind::Copy(Type::I64, v(12))),
    ]);
    let latch = std::mem::take(&mut f.blocks[4].insts);
    f.blocks[4].insts = vec![inst(14, InstKind::ICmp(pred, v(13), Operand::ConstI64(0)))];
    f.blocks[4].term = Terminator::CondBr {
        cond: v(14),
        then_blk: BlockId(6),
        else_blk: BlockId(7),
    };
    let kernel = Inst {
        result: None,
        kind: InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(3)),
            vec![v(10)],
        ),
        origin: None,
    };
    f.blocks.extend([
        block(
            6,
            vec![
                kernel,
                inst(15, InstKind::Load(Type::I64, v(10), 0)),
                inst(
                    16,
                    InstKind::BinOp(BinOp::And, v(15), Operand::ConstI64(FLAG_MASK)),
                ),
                inst(13, InstKind::Copy(Type::I64, v(16))),
            ],
            Terminator::Br(BlockId(7)),
        ),
        block(7, latch, Terminator::Br(BlockId(1))),
    ]);
    m
}

#[test]
fn two_cells_one_way_share_one_copy_entered_past_both_tests() {
    let mut m = two_cell_loop(IPred::Ne);
    let stats = unswitch_loops(&mut m);
    assert_eq!((stats.loops_unswitched, stats.flag_loops), (1, 1));
    let f = &m.funcs[0];
    let dom = DominatorTree::compute(f);
    let loops = LoopAnalysis::compute(f, &dom);
    assert_eq!(loops.loops().len(), 2);
    let (whole, fast): (Vec<_>, Vec<_>) = loops
        .loops()
        .iter()
        .partition(|l| has(f, &l.body, calls(1)));
    let (whole, fast) = (whole[0], fast[0]);
    assert!(has(f, &whole.body, calls(3)));
    // neither cold arm, nor either test, is in the copy
    for (kernel, cell) in [(1, 3), (3, 13)] {
        assert!(!has(f, &fast.body, calls(kernel)));
        assert!(!has(f, &fast.body, tests_cell(cell)));
    }
    // a run with either cell's bits set at entry takes the loop as it
    // was: the first cell decides, then the second, then the copy runs
    let second = decides(f, whole.header, fast.header).expect("the second test");
    let first = decides(f, whole.header, second.id).expect("the first test");
    assert!(first.insts.iter().any(|i| tests_cell(3)(&i.kind)));
    assert!(second.insts.iter().any(|i| tests_cell(13)(&i.kind)));
    assert_eq!(f.blocks[0].term, Terminator::Br(first.id));
    for b in [first.id, second.id] {
        assert!(!loops.loops().iter().any(|l| l.contains(&b)));
    }
}

#[test]
fn a_cell_tested_the_other_way_keeps_its_branch_in_the_copy() {
    let mut m = two_cell_loop(IPred::Eq);
    let stats = unswitch_loops(&mut m);
    assert_eq!((stats.loops_unswitched, stats.flag_loops), (1, 1));
    let f = &m.funcs[0];
    let dom = DominatorTree::compute(f);
    let loops = LoopAnalysis::compute(f, &dom);
    assert_eq!(loops.loops().len(), 2);
    let (whole, fast): (Vec<_>, Vec<_>) = loops
        .loops()
        .iter()
        .partition(|l| has(f, &l.body, calls(1)));
    let (whole, fast) = (whole[0], fast[0]);
    // the first cell alone decides which loop runs
    let pre = decides(f, whole.header, fast.header).expect("the entry test");
    assert!(pre.insts.iter().any(|i| tests_cell(3)(&i.kind)));
    assert!(!pre.insts.iter().any(|i| tests_cell(13)(&i.kind)));
    assert_eq!(f.blocks[0].term, Terminator::Br(pre.id));
    // the copy still tests the second cell and branches to its kernel
    assert!(!has(f, &fast.body, calls(1)));
    let branch = fast
        .body
        .iter()
        .map(|b| &f.blocks[b.0 as usize])
        .find(|b| b.insts.iter().any(|i| tests_cell(13)(&i.kind)))
        .expect("the copy's test of the second cell");
    let Terminator::CondBr { then_blk, .. } = branch.term else {
        panic!("the second cell's branch was folded in the copy");
    };
    assert!(fast.contains(&then_blk));
    assert!(has(f, &[then_blk], calls(3)));
}

/// `flag_store_loop` behind a string loop that tests its width `%13`
/// and exits straight into the store loop's header:
///
/// ```text
/// bb0: ... ; %10 = call s() ; %11 = load i64 %10 ; %12 = and %11, IS_LATIN1
///      %13 = icmp ne %12, 0 ; %14 = copy i64 0 ; br bb6
/// bb6: %15 = icmp slt %14, 10 ; cond_br %15, bb7, bb1
/// bb7: cond_br %13, bb8, bb9
/// bb8: %16 = load_u8_dyn %10 + %14 ; br bb10
/// bb9: %17 = load_u16_dyn %10 + 2*%14 ; br bb10
/// bb10: %18 = add %14, 1 ; %14 = copy i64 %18 ; br bb6
/// ```
///
/// The string loop is the larger one, so it is copied first, and the
/// store loop is copied after it on the definitions scanned before.
fn string_loop_then_store_loop() -> Module {
    let mut m = flag_store_loop(FLAG_MASK, false);
    let f = &mut m.funcs[0];
    push_values(
        f,
        &[
            Type::Str,
            Type::I64,
            Type::I64,
            Type::Bool,
            Type::I64,
            Type::Bool,
            Type::I64,
            Type::I64,
            Type::I64,
        ],
    );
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
        inst(14, InstKind::Copy(Type::I64, Operand::ConstI64(0))),
    ]);
    f.blocks[0].term = Terminator::Br(BlockId(6));
    let cond_br = |c: u32, t: u32, e: u32| Terminator::CondBr {
        cond: v(c),
        then_blk: BlockId(t),
        else_blk: BlockId(e),
    };
    f.blocks.extend([
        block(
            6,
            vec![inst(
                15,
                InstKind::ICmp(IPred::Slt, v(14), Operand::ConstI64(10)),
            )],
            cond_br(15, 7, 1),
        ),
        block(7, vec![], cond_br(13, 8, 9)),
        block(
            8,
            vec![inst(16, InstKind::LoadU8Dyn(v(10), v(14)))],
            Terminator::Br(BlockId(10)),
        ),
        block(
            9,
            vec![inst(17, InstKind::LoadU16Dyn(v(10), v(14)))],
            Terminator::Br(BlockId(10)),
        ),
        block(
            10,
            vec![
                inst(18, InstKind::BinOp(BinOp::Add, v(14), Operand::ConstI64(1))),
                inst(14, InstKind::Copy(Type::I64, v(18))),
            ],
            Terminator::Br(BlockId(6)),
        ),
    ]);
    m
}

#[test]
fn two_loops_of_a_function_each_leave_to_where_they_did() {
    let mut m = string_loop_then_store_loop();
    let stats = unswitch_loops(&mut m);
    assert_eq!((stats.loops_unswitched, stats.flag_loops), (2, 1));
    let f = &m.funcs[0];
    let dom = DominatorTree::compute(f);
    let loops = LoopAnalysis::compute(f, &dom);
    assert_eq!(loops.loops().len(), 4);
    let u8 = |k: &InstKind| matches!(k, InstKind::LoadU8Dyn(..));
    let u16 = |k: &InstKind| matches!(k, InstKind::LoadU16Dyn(..));
    let find = |pick: &dyn Fn(&[BlockId]) -> bool| {
        let found: Vec<_> = loops.loops().iter().filter(|l| pick(&l.body)).collect();
        assert_eq!(found.len(), 1);
        found[0]
    };
    let byte = find(&|b| has(f, b, u8) && !has(f, b, u16));
    let half = find(&|b| has(f, b, u16) && !has(f, b, u8));
    let whole = find(&|b| has(f, b, calls(1)));
    let fast = find(&|b| has(f, b, tests_cell(4)) && !has(f, b, calls(1)));
    // the string loop is decided on its width ahead of it
    let w = decides(f, byte.header, half.header).expect("the width test");
    assert_eq!(f.blocks[0].term, Terminator::Br(w.id));
    // both string loops leave to the store loop's decision; both store
    // loops leave to where the store loop did
    let d = decides(f, whole.header, fast.header).expect("the flag test");
    assert!(d.insts.iter().any(|i| tests_cell(3)(&i.kind)));
    assert_eq!(exits(f, &byte.body), vec![d.id]);
    assert_eq!(exits(f, &half.body), vec![d.id]);
    assert_eq!(exits(f, &whole.body), vec![BlockId(5)]);
    assert_eq!(exits(f, &fast.body), vec![BlockId(5)]);
    assert!(!has(f, &fast.body, tests_cell(3)));
}
