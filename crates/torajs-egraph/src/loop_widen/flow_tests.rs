use torajs_core::ssa::{
    BinOp, Block, BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId, ValueInfo,
    visit_value_operands,
};

use super::flow::{any_live_in, successors};

fn v(n: u32) -> Operand {
    Operand::Value(ValueId(n))
}

fn add(r: u32, a: Operand) -> Inst {
    Inst {
        result: Some(ValueId(r)),
        kind: InstKind::BinOp(BinOp::Add, a, Operand::ConstI64(1)),
        origin: None,
    }
}

fn func(blocks: Vec<(Vec<Inst>, Terminator)>) -> Function {
    let blocks = (blocks.into_iter().enumerate())
        .map(|(i, (insts, term))| Block {
            id: BlockId(i as u32),
            insts,
            term,
        })
        .collect();
    Function {
        name: "f".into(),
        params: vec![],
        ret: Type::I64,
        blocks,
        values: (0..16)
            .map(|_| ValueInfo {
                ty: Type::I64,
                name: None,
            })
            .collect(),
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    }
}

fn split(c: u32, a: u32, b: u32) -> Terminator {
    Terminator::CondBr {
        cond: v(c),
        then_blk: BlockId(a),
        else_blk: BlockId(b),
    }
}

/// the per-value walk the set walk stands in for
fn live_in_one(func: &Function, from: BlockId, x: ValueId) -> bool {
    let mut seen = std::collections::HashSet::new();
    let mut work = vec![from];
    while let Some(b) = work.pop() {
        if !seen.insert(b) {
            continue;
        }
        let block = &func.blocks[b.0 as usize];
        let mut killed = false;
        for inst in &block.insts {
            let mut used = false;
            visit_value_operands(&inst.kind, |y| used |= y == x);
            if used {
                return true;
            }
            if inst.result == Some(x) {
                killed = true;
                break;
            }
        }
        if killed {
            continue;
        }
        let reads = match &block.term {
            Terminator::CondBr { cond, .. } => *cond == Operand::Value(x),
            Terminator::Ret(Some(op)) => *op == Operand::Value(x),
            _ => false,
        };
        if reads {
            return true;
        }
        work.extend(successors(&block.term));
    }
    false
}

fn agree(f: &Function, vals: &[u32]) -> bool {
    let vals: Vec<ValueId> = vals.iter().map(|&n| ValueId(n)).collect();
    let one = vals.iter().any(|&x| live_in_one(f, BlockId(0), x));
    let set = any_live_in(f, BlockId(0), &vals);
    assert_eq!(one, set, "{vals:?}");
    set
}

#[test]
fn a_value_killed_on_one_path_is_still_live_through_the_other() {
    // 0: cond_br %1, 1, 2 ; 1: %5 = %1 + 1 ; br 3 ; 2: br 3 ; 3: ret %5
    let f = func(vec![
        (vec![], split(1, 1, 2)),
        (vec![add(5, v(1))], Terminator::Br(BlockId(3))),
        (vec![], Terminator::Br(BlockId(3))),
        (vec![], Terminator::Ret(Some(v(5)))),
    ]);
    assert!(agree(&f, &[5]));
    assert!(agree(&f, &[4, 5, 6]));
}

#[test]
fn a_value_killed_on_every_path_is_dead() {
    let f = func(vec![
        (vec![], split(1, 1, 2)),
        (vec![add(5, v(1))], Terminator::Br(BlockId(3))),
        (vec![add(5, v(2))], Terminator::Br(BlockId(3))),
        (vec![], Terminator::Ret(Some(v(5)))),
    ]);
    assert!(!agree(&f, &[5]));
    assert!(!agree(&f, &[3, 5, 7]));
    assert!(agree(&f, &[2, 5]));
}

#[test]
fn a_read_by_the_defining_inst_counts_and_later_reads_do_not() {
    let f = func(vec![
        (vec![add(5, v(5))], Terminator::Ret(None)),
        (vec![], Terminator::Ret(None)),
    ]);
    assert!(agree(&f, &[5]));
    let f = func(vec![(
        vec![add(5, v(1)), add(6, v(5))],
        Terminator::Ret(Some(v(5))),
    )]);
    assert!(!agree(&f, &[5]));
    assert!(agree(&f, &[1, 5]));
}

#[test]
fn a_loop_back_to_a_block_carries_only_the_values_not_seen_there() {
    // 0: %4 = %3 + 1 ; br 1 ; 1: cond_br %2, 0, 2 ; 2: ret %4
    // every way to block 2 passes the def of %4 in block 0 first
    let f = func(vec![
        (vec![add(4, v(3))], Terminator::Br(BlockId(1))),
        (vec![], split(2, 0, 2)),
        (vec![], Terminator::Ret(Some(v(4)))),
    ]);
    assert!(!agree(&f, &[4]));
    assert!(agree(&f, &[3]));
    assert!(agree(&f, &[2, 4]));
    assert!(!agree(&f, &[]));
}

#[test]
fn more_values_than_one_mask_holds_are_all_asked() {
    // 0: %90 = %1 + 1 ; br 1 ; 1: ret %95
    let f = func(vec![
        (vec![add(90, v(1))], Terminator::Br(BlockId(1))),
        (vec![], Terminator::Ret(Some(v(95)))),
    ]);
    let all: Vec<u32> = (2..100).collect();
    assert!(agree(&f, &all));
    let dead: Vec<u32> = (2..100).filter(|&n| n != 95).collect();
    assert!(!agree(&f, &dead));
    assert!(agree(&f, &[1, 90]));
}
