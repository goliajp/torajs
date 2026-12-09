use super::*;
use crate::test_support::call_to;

/// A parameter kept in its argument register holds it: with the
/// pool spilling into X1..X8, no value live alongside the param may
/// be handed its register.
#[test]
fn param_kept_in_arg_register_is_not_shared() {
    let n: u32 = 12;
    let (p0, p1) = (ValueId(0), ValueId(1));
    let mut insts: Vec<Inst> = (0..n)
        .map(|i| Inst {
            result: Some(ValueId(2 + i)),
            kind: InstKind::BinOp(BinOp::Add, Operand::Value(p0), Operand::ConstI64(i as i64)),
            origin: None,
        })
        .collect();
    let mut acc = ValueId(1);
    for i in 0..n {
        let next = ValueId(2 + n + i);
        insts.push(Inst {
            result: Some(next),
            kind: InstKind::BinOp(
                BinOp::Add,
                Operand::Value(acc),
                Operand::Value(ValueId(2 + i)),
            ),
            origin: None,
        });
        acc = next;
    }
    let func = Function {
        name: "f".into(),
        params: vec![p0, p1],
        ret: Type::I64,
        values: (0..2 + 2 * n)
            .map(|_| ValueInfo {
                ty: Type::I64,
                name: None,
            })
            .collect(),
        blocks: vec![Block {
            id: BlockId(0),
            insts,
            term: Terminator::Ret(Some(Operand::Value(acc))),
        }],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    };
    let a = allocate_linear_scan::<Arm64>(&func);
    assert_eq!(a.of(p1), Reg::Gpr(Gpr::X1));
    for v in 2..2 + n {
        assert_ne!(a.of(ValueId(v)), Reg::Gpr(Gpr::X1), "v{v}");
    }
}

/// Past the callee-saved pool, a call-crossing value whose calls
/// are colder than its uses takes a caller-saved register and is
/// saved around every later call it crosses — and only those.
/// Thirteen call results at depth 0, each read in a loop body.
#[test]
fn crossing_values_past_the_callee_pool_are_saved_around_calls() {
    let f0 = FuncId(0);
    let n: u32 = 13;
    let mut values: Vec<ValueInfo> = Vec::new();
    let mut entry = Vec::new();
    for i in 0..n {
        values.push(ValueInfo {
            ty: Type::I64,
            name: None,
        });
        entry.push(Inst {
            result: Some(ValueId(i)),
            kind: call_to(f0, Vec::new()),
            origin: None,
        });
    }
    let mut body = Vec::new();
    let mut acc = Operand::Value(ValueId(0));
    for i in 1..n {
        let nv = ValueId(n + i - 1);
        values.push(ValueInfo {
            ty: Type::I64,
            name: None,
        });
        body.push(Inst {
            result: Some(nv),
            kind: InstKind::BinOp(BinOp::Add, acc, Operand::Value(ValueId(i))),
            origin: None,
        });
        acc = Operand::Value(nv);
    }
    let cond = ValueId(2 * n - 1);
    values.push(ValueInfo {
        ty: Type::Bool,
        name: None,
    });
    body.push(Inst {
        result: Some(cond),
        kind: InstKind::ICmp(IPred::Slt, acc, Operand::ConstI64(0)),
        origin: None,
    });
    let func = Function {
        name: "saved".into(),
        params: Vec::new(),
        ret: Type::I64,
        values,
        blocks: vec![
            Block {
                id: BlockId(0),
                insts: entry,
                term: Terminator::Br(BlockId(1)),
            },
            Block {
                id: BlockId(1),
                insts: body,
                term: Terminator::CondBr {
                    cond: Operand::Value(cond),
                    then_blk: BlockId(1),
                    else_blk: BlockId(2),
                },
            },
            Block {
                id: BlockId(2),
                insts: Vec::new(),
                term: Terminator::Ret(Some(Operand::Value(ValueId(0)))),
            },
        ],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);
    let mut saved_regs = 0;
    for i in 0..n {
        let reg = alloc.of(ValueId(i));
        let Reg::Gpr(g) = reg else { continue };
        if !Arm64::CALLER_SAVED_SCRATCH.contains(&g) {
            continue;
        }
        saved_regs += 1;
        // v_i is defined by the call at slot i and crosses the calls
        // at slots i+1 .. n-1
        for p in 0..n {
            let saved = alloc
                .call_saves
                .get(&p)
                .is_some_and(|v| v.iter().any(|&(r, _)| r == reg));
            assert_eq!(saved, p > i, "v{i} in {g:?} at call {p}");
        }
    }
    assert!(saved_regs > 0, "some value must overflow the callee pool");
    assert_eq!(alloc.used_callee_gpr_mask.count_ones(), 10);
}

/// A value live into a block whose first instruction is a call is
/// live across that call even though its interval starts there:
/// layout bb0 → bb1 (call; → bb4) → bb3 (def v1; → bb1) → bb4
/// (use v1). v1's uses all follow its def, so only the live-in
/// start says it is live at bb1's call.
#[test]
fn value_live_into_a_block_that_opens_with_a_call_crosses_it() {
    let (p0, v1, v2) = (ValueId(0), ValueId(1), ValueId(2));
    let func = Function {
        name: "f".into(),
        params: vec![p0],
        ret: Type::I64,
        values: (0..3)
            .map(|_| ValueInfo {
                ty: Type::I64,
                name: None,
            })
            .collect(),
        blocks: vec![
            Block {
                id: BlockId(0),
                insts: vec![],
                term: Terminator::Br(BlockId(3)),
            },
            Block {
                id: BlockId(1),
                insts: vec![Inst {
                    result: None,
                    kind: call_to(FuncId(0), Vec::new()),
                    origin: None,
                }],
                term: Terminator::Br(BlockId(4)),
            },
            Block {
                id: BlockId(3),
                insts: vec![Inst {
                    result: Some(v1),
                    kind: InstKind::BinOp(BinOp::Add, Operand::Value(p0), Operand::ConstI64(1)),
                    origin: None,
                }],
                term: Terminator::Br(BlockId(1)),
            },
            Block {
                id: BlockId(4),
                insts: vec![Inst {
                    result: Some(v2),
                    kind: InstKind::BinOp(BinOp::Add, Operand::Value(v1), Operand::ConstI64(1)),
                    origin: None,
                }],
                term: Terminator::Ret(Some(Operand::Value(v2))),
            },
        ],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    };
    let a = allocate_linear_scan::<Arm64>(&func);
    match a.of(v1) {
        Reg::Gpr(g) => assert!(Arm64::CALLEE_SAVED_SCRATCH.contains(&g), "{g:?}"),
        other => panic!("{other:?}"),
    }
}
