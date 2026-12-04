use super::*;

/// Overlapping intervals must claim distinct registers:
///
/// `fn live2() -> i64 {
///    v0 = (Call f0)         ; void call result
///    v1 = (Call f0)         ; v0 still live for the final binop
///    v2 = v0 + v1           ; uses both → ret
///    ret v2
/// }`
///
/// v0 lives across the v1 call (reused at the final binop) so it
/// must land in a callee-saved register (X19); v1 is that call's
/// own result and dies right after, so it gets a caller-saved
/// register (X13). v2 = ret → X0.
#[test]
fn ls_separate_regs_when_intervals_overlap() {
    let v0 = ValueId(0);
    let v1 = ValueId(1);
    let v2 = ValueId(2);
    let f0 = FuncId(0);
    let func = Function {
        name: "live2".into(),
        params: Vec::new(),
        ret: Type::I64,
        values: vec![
            ValueInfo {
                ty: Type::I64,
                name: Some("v0".into()),
            },
            ValueInfo {
                ty: Type::I64,
                name: Some("v1".into()),
            },
            ValueInfo {
                ty: Type::I64,
                name: Some("v2".into()),
            },
        ],
        blocks: vec![Block {
            id: BlockId(0),
            insts: vec![
                Inst {
                    result: Some(v0),
                    kind: InstKind::Call(torajs_core::ssa::CallTarget::post_settle(f0), Vec::new()),
                    origin: None,
                },
                Inst {
                    result: Some(v1),
                    kind: InstKind::Call(torajs_core::ssa::CallTarget::post_settle(f0), Vec::new()),
                    origin: None,
                },
                Inst {
                    result: Some(v2),
                    kind: InstKind::BinOp(BinOp::Add, Operand::Value(v0), Operand::Value(v1)),
                    origin: None,
                },
            ],
            term: Terminator::Ret(Some(Operand::Value(v2))),
        }],
        current_origin: None,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);
    // v0 crosses the v1 call (its value is reused at the post-call
    // add) → callee-saved X19; v1 is that call's own result and
    // dies at the add with no intervening call → caller-saved X13;
    // v2 is the ret value → X0.
    assert_eq!(alloc.of(v0), Reg::Gpr(Gpr::X19));
    assert_eq!(alloc.of(v1), Reg::Gpr(Gpr::X13));
    assert_eq!(alloc.of(v2), Reg::Gpr(Gpr::X0));
    assert_eq!(alloc.used_callee_gpr_mask, 1 << Gpr::X19.number());
}

/// Param consumed AFTER a call at inst slot 0 (the post-inline /
/// slot-forward closure shape: `%arr = call alloc; store %param,
/// %arr +24`). The param's interval is [0, 2] with a call at
/// p == 0 == start — `crosses_call`'s start exemption must NOT
/// apply to params (they def at entry, before the call), so the
/// param must be relocated off its clobbered arg register with a
/// matching entry move.
#[test]
fn ls_param_crossing_leading_call_relocated() {
    let p0 = ValueId(0); // param, read back after the call
    let v1 = ValueId(1); // the call's own result
    let f0 = FuncId(0);
    let func = Function {
        name: "t".into(),
        params: vec![p0],
        ret: Type::Void,
        blocks: vec![Block {
            id: BlockId(0),
            insts: vec![
                Inst {
                    result: Some(v1),
                    kind: InstKind::Call(torajs_core::ssa::CallTarget::post_settle(f0), Vec::new()),
                    origin: None,
                },
                Inst {
                    result: None,
                    kind: InstKind::Store(Operand::Value(p0), Operand::Value(v1), 24),
                    origin: None,
                },
            ],
            term: Terminator::Ret(None),
        }],
        values: vec![
            ValueInfo {
                ty: Type::I64,
                name: None,
            },
            ValueInfo {
                ty: Type::Ptr,
                name: None,
            },
        ],
        current_origin: None,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);
    let preg = alloc.of(p0);
    assert_ne!(
        preg,
        Reg::Gpr(Gpr::X0),
        "param crossing a leading call must leave its arg register"
    );
    assert!(
        alloc
            .param_entry_moves
            .iter()
            .any(|&(from, to)| from == Reg::Gpr(Gpr::X0) && to == preg),
        "entry move from X0 to the relocated register must exist"
    );
}

/// FPR + GPR separate pools — fp value gets V19 (first FP
/// scratch after LS-3 reserved V18), int value gets X13 (first
/// GPR scratch after LS-3 reserved X12).
#[test]
fn ls_separate_pools_for_int_and_fp() {
    let v0 = ValueId(0); // int, non-ret
    let v1 = ValueId(1); // fp, non-ret
    let v2 = ValueId(2); // int ret
    let f0 = FuncId(0);
    let func = Function {
        name: "mix_pools".into(),
        params: Vec::new(),
        ret: Type::I64,
        values: vec![
            ValueInfo {
                ty: Type::I64,
                name: Some("v0".into()),
            },
            ValueInfo {
                ty: Type::F64,
                name: Some("v1".into()),
            },
            ValueInfo {
                ty: Type::I64,
                name: Some("v2".into()),
            },
        ],
        blocks: vec![Block {
            id: BlockId(0),
            insts: vec![
                Inst {
                    result: Some(v0),
                    kind: InstKind::Call(torajs_core::ssa::CallTarget::post_settle(f0), Vec::new()),
                    origin: None,
                },
                Inst {
                    result: Some(v1),
                    kind: InstKind::BinOp(
                        BinOp::FAdd,
                        Operand::ConstF64(1.0),
                        Operand::ConstF64(2.0),
                    ),
                    origin: None,
                },
                Inst {
                    result: Some(v2),
                    kind: InstKind::FpToSi(Operand::Value(v1)),
                    origin: None,
                },
            ],
            term: Terminator::Ret(Some(Operand::Value(v2))),
        }],
        current_origin: None,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);
    assert_eq!(alloc.of(v0), Reg::Gpr(Gpr::X13));
    assert_eq!(alloc.of(v1), Reg::Fpr(Fpr::V19));
    assert_eq!(alloc.of(v2), Reg::Gpr(Gpr::X0));
}

/// Alloca offsets + has_calls share trivial's policy — `fn f() {
/// alloca 8; call f0(); }`. The alloca, never read, spills into its
/// own slot and takes no spill slot of its own.
#[test]
fn ls_preserves_alloca_offsets_and_has_calls() {
    let v0 = ValueId(0); // alloca ptr
    let v1 = ValueId(1); // call result (void-ish — placeholder int)
    let f0 = FuncId(0);
    let func = Function {
        name: "f".into(),
        params: Vec::new(),
        ret: Type::Void,
        values: vec![
            ValueInfo {
                ty: Type::Ptr,
                name: Some("v0".into()),
            },
            ValueInfo {
                ty: Type::I64,
                name: Some("v1".into()),
            },
        ],
        blocks: vec![Block {
            id: BlockId(0),
            insts: vec![
                Inst {
                    result: Some(v0),
                    kind: InstKind::AllocaBytes(16),
                    origin: None,
                },
                Inst {
                    result: Some(v1),
                    kind: InstKind::Call(torajs_core::ssa::CallTarget::post_settle(f0), Vec::new()),
                    origin: None,
                },
            ],
            term: Terminator::Ret(None),
        }],
        current_origin: None,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);
    assert_eq!(alloc.alloca_offset_of(v0), 0);
    assert_eq!(alloc.raw_alloca_bytes, 16);
    assert!(alloc.has_calls);
    assert_eq!(alloc.of(v0), Reg::SpillGpr(0));
    assert_eq!(alloc.total_spill_bytes, 0);
}
