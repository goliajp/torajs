use super::*;
use crate::isa::Arm64;
use crate::reg::{Fpr, Gpr};
use crate::test_support::call_to;
use torajs_core::ssa::{
    BinOp, Block, BlockId, FuncId, Function, IPred, Inst, InstKind, Operand, Terminator, Type,
    ValueId, ValueInfo,
};

mod call_crossing;
mod pools;
mod reserved_lanes;
mod spill;

/// One-inst baseline: `fn f() -> i64 { 1 + 2 }`. v0 is the ret
/// value — LS gives it X0 (AAPCS64 ret lane), no scratch consumed.
#[test]
fn ls_one_plus_two_returns_x0() {
    let v0 = ValueId(0);
    let func = Function {
        name: "f".into(),
        params: Vec::new(),
        ret: Type::I64,
        values: vec![ValueInfo {
            ty: Type::I64,
            name: Some("v0".into()),
        }],
        blocks: vec![Block {
            id: BlockId(0),
            insts: vec![Inst {
                result: Some(v0),
                kind: InstKind::BinOp(BinOp::Add, Operand::ConstI64(1), Operand::ConstI64(2)),
                origin: None,
            }],
            term: Terminator::Ret(Some(Operand::Value(v0))),
        }],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);
    assert_eq!(alloc.of(v0), Reg::Gpr(Gpr::X0));
}

/// Stack params: `fn nine(a..i) -> i64 { i }` — the 9th int param
/// has no ARG lane; the allocator hands it a home and records
/// an entry load from incoming slot 0.
#[test]
fn ls_ninth_param_gets_stack_entry_load() {
    let vals: Vec<ValueInfo> = (0..9)
        .map(|i| ValueInfo {
            ty: Type::I64,
            name: Some(format!("p{i}")),
        })
        .collect();
    let params: Vec<ValueId> = (0..9).map(ValueId).collect();
    let func = Function {
        name: "nine".into(),
        params,
        ret: Type::I64,
        values: vals,
        blocks: vec![Block {
            id: BlockId(0),
            insts: Vec::new(),
            term: Terminator::Ret(Some(Operand::Value(ValueId(8)))),
        }],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);
    assert_eq!(alloc.stack_param_entry_loads.len(), 1);
    let (slot, dst) = alloc.stack_param_entry_loads[0];
    assert_eq!(slot, 0);
    assert_eq!(alloc.of(ValueId(8)), dst);
    // first 8 params keep their AAPCS64 lanes
    assert_eq!(alloc.of(ValueId(0)), Reg::Gpr(Gpr::X0));
    assert_eq!(alloc.of(ValueId(7)), Reg::Gpr(Gpr::X7));
}

/// Outgoing area: a call passing 9 args biases the alloca/spill
/// region past one 16-byte-aligned outgoing slot chunk.
#[test]
fn ls_nine_arg_call_reserves_outgoing_area() {
    let args: Vec<Operand> = (1..=9).map(Operand::ConstI64).collect();
    let func = Function {
        name: "caller".into(),
        params: Vec::new(),
        ret: Type::I64,
        values: vec![ValueInfo {
            ty: Type::I64,
            name: Some("r".into()),
        }],
        blocks: vec![Block {
            id: BlockId(0),
            insts: vec![Inst {
                result: Some(ValueId(0)),
                kind: call_to(FuncId(0), args),
                origin: None,
            }],
            term: Terminator::Ret(Some(Operand::Value(ValueId(0)))),
        }],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);
    // one overflow slot, 16-aligned → 16 bytes of outgoing area
    // baked into the frame below every alloca/spill offset.
    assert!(alloc.raw_alloca_bytes >= 16);
}

/// Param matches AAPCS64: `fn id(x: i64) -> i64 { x }` — x in X0.
#[test]
fn ls_single_param_in_x0() {
    let x = ValueId(0);
    let func = Function {
        name: "id".into(),
        params: vec![x],
        ret: Type::I64,
        values: vec![ValueInfo {
            ty: Type::I64,
            name: Some("x".into()),
        }],
        blocks: vec![Block {
            id: BlockId(0),
            insts: Vec::new(),
            term: Terminator::Ret(Some(Operand::Value(x))),
        }],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);
    assert_eq!(alloc.of(x), Reg::Gpr(Gpr::X0));
}

/// Mixed int + fp params: `fn mix(a: i64, b: f64, c: i64) -> i64
/// { a }`. AAPCS64 §5.4.2 → a=X0, b=V0, c=X1.
#[test]
fn ls_mixed_params_separate_lanes() {
    let a = ValueId(0);
    let b = ValueId(1);
    let c = ValueId(2);
    let func = Function {
        name: "mix".into(),
        params: vec![a, b, c],
        ret: Type::I64,
        values: vec![
            ValueInfo {
                ty: Type::I64,
                name: Some("a".into()),
            },
            ValueInfo {
                ty: Type::F64,
                name: Some("b".into()),
            },
            ValueInfo {
                ty: Type::I64,
                name: Some("c".into()),
            },
        ],
        blocks: vec![Block {
            id: BlockId(0),
            insts: Vec::new(),
            term: Terminator::Ret(Some(Operand::Value(a))),
        }],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);
    assert_eq!(alloc.of(a), Reg::Gpr(Gpr::X0));
    assert_eq!(alloc.of(b), Reg::Fpr(Fpr::V0));
    assert_eq!(alloc.of(c), Reg::Gpr(Gpr::X1));
}

/// Reg reuse across non-overlapping intervals — three sequential
/// SSA values, each only used by the next inst. LS sweep should
/// expire v0 before v1 starts, and v1 before v2 starts, so v1
/// and v2 can reuse v0's scratch slot. Trivial would give each a
/// distinct scratch.
///
/// `fn chain3() {
///    v0 = ((Call f0)) ;   (void call so v0..v2 are non-ret throwaways)
///    v1 = ((Call f0))
///    v2 = ((Call f0))
///    ret void
/// }`
///
/// Each v_i's interval is [i, i] — disjoint. LS should give all
/// three the same scratch (X13, first in CALLER_SAVED_SCRATCH
/// after LS-3 reserved X12 for OP_SCRATCH_RESULT_GPR).
#[test]
fn ls_reuses_register_after_expiry() {
    let v0 = ValueId(0);
    let v1 = ValueId(1);
    let v2 = ValueId(2);
    let f0 = FuncId(0);
    let func = Function {
        name: "chain3".into(),
        params: Vec::new(),
        ret: Type::Void,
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
                    kind: call_to(f0, Vec::new()),
                    origin: None,
                },
                Inst {
                    result: Some(v1),
                    kind: call_to(f0, Vec::new()),
                    origin: None,
                },
                Inst {
                    result: Some(v2),
                    kind: call_to(f0, Vec::new()),
                    origin: None,
                },
            ],
            term: Terminator::Ret(None),
        }],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);
    // All three should land in X13 (first scratch after LS-3
    // reserved X12) because each expires before the next claim.
    assert_eq!(alloc.of(v0), Reg::Gpr(Gpr::X13));
    assert_eq!(alloc.of(v1), Reg::Gpr(Gpr::X13));
    assert_eq!(alloc.of(v2), Reg::Gpr(Gpr::X13));
}
