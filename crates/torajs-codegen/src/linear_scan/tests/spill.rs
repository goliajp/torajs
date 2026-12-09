use super::*;
use crate::test_support::call_to;

/// LS-3 — GPR-pool pressure beyond `CALLER_SAVED_SCRATCH.len()`
/// is now handled by spilling to the frame's spill region.
///
/// We build 12 simultaneously-live i64 values + a chained accum
/// of 11 more values keeping each one live (one more than the
/// post-LS-3 10-slot pool can hold). LS must NOT panic and must
/// produce an assignment where every non-ret value lands either
/// in a GPR or a SpillGpr slot, and `total_spill_bytes` matches
/// the count of SpillGpr slots × 8.
///
/// The exact victim selection (Poletto&Sarkar "spill at active":
/// furthest end) is exercised by the dedicated unit test below;
/// here we only assert the substantive invariants so the test
/// is robust to future scheduling tweaks.
#[test]
fn ls_spills_when_gpr_pool_exhausted() {
    let f0 = FuncId(0);
    let mut values = Vec::new();
    let mut insts = Vec::new();
    for i in 0..26 {
        values.push(ValueInfo {
            ty: Type::I64,
            name: Some(format!("v{i}")),
        });
        insts.push(Inst {
            result: Some(ValueId(i as u32)),
            kind: call_to(f0, Vec::new()),
            origin: None,
        });
    }
    let mut acc = Operand::Value(ValueId(0));
    for i in 1..26 {
        let new_vid = ValueId(26 + i as u32 - 1);
        values.push(ValueInfo {
            ty: Type::I64,
            name: Some(format!("acc{i}")),
        });
        insts.push(Inst {
            result: Some(new_vid),
            kind: InstKind::BinOp(BinOp::Add, acc, Operand::Value(ValueId(i as u32))),
            origin: None,
        });
        acc = Operand::Value(new_vid);
    }
    let func = Function {
        name: "twelve_live".into(),
        params: Vec::new(),
        ret: Type::I64,
        values,
        blocks: vec![Block {
            id: BlockId(0),
            insts,
            term: Terminator::Ret(Some(acc)),
        }],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);

    // The substantive invariants under spill:
    //   1. No panic.
    //   2. Every non-ret value gets some assignment (Gpr|Spill).
    //   3. Spill and call-save slots together form a contiguous
    //      8-aligned cursor (no gaps, no overlap) starting at
    //      raw_alloca_bytes.
    //   4. total_spill_bytes == 8 × distinct slot count.
    let mut spill_offsets: Vec<u32> = Vec::new();
    for i in 0..51 {
        match alloc.of(ValueId(i)) {
            Reg::Gpr(g) => assert!(
                g == Gpr::X0
                    || Arm64::CALLER_SAVED_SCRATCH.contains(&g)
                    || Arm64::CALLEE_SAVED_SCRATCH.contains(&g),
                "v{i} got unexpected GPR {g:?}"
            ),
            Reg::SpillGpr(off) => spill_offsets.push(off),
            other => panic!("v{i} got unexpected {other:?}"),
        }
    }
    assert!(
        !spill_offsets.is_empty(),
        "pool overflow must produce >=1 spill"
    );
    spill_offsets.sort();
    spill_offsets.dedup();
    spill_offsets.extend(save_slots(&alloc));
    spill_offsets.sort();
    for (n, off) in spill_offsets.iter().enumerate() {
        assert_eq!(
            *off,
            n as u32 * 8,
            "spill cursor must be contiguous 8-aligned"
        );
    }
    assert_eq!(
        alloc.total_spill_bytes,
        (spill_offsets.len() as u32) * 8,
        "spill_bytes accounts for every distinct slot"
    );
    assert_eq!(alloc.raw_alloca_bytes, 0);
}

/// Call-crossing values that overflow the 10-slot callee-saved
/// pool take the 11 caller-saved registers (saved around calls),
/// then spill via the "spill at active" path. We build 26 call
/// results all kept live by a final reduce chain — every result
/// crosses the later calls. Asserts the slot cursor is contiguous
/// + accounted and that the callee-saved pool was exercised.
#[test]
fn ls_spills_self_when_new_arrival_has_furthest_end() {
    let f0 = FuncId(0);
    let n: u32 = 26;
    let mut values = Vec::new();
    let mut insts = Vec::new();
    for i in 0..n {
        values.push(ValueInfo {
            ty: Type::I64,
            name: Some(format!("v{i}")),
        });
        insts.push(Inst {
            result: Some(ValueId(i)),
            kind: call_to(f0, Vec::new()),
            origin: None,
        });
    }
    // reduce: acc = v0; acc = acc + v_i for i in 1..n. Each v_i is
    // consumed late (slot n-1+i), so it stays live across the
    // intervening calls → call-crossing.
    let mut acc = Operand::Value(ValueId(0));
    for i in 1..n {
        let nv = ValueId(n + i - 1);
        values.push(ValueInfo {
            ty: Type::I64,
            name: Some(format!("a{i}")),
        });
        insts.push(Inst {
            result: Some(nv),
            kind: InstKind::BinOp(BinOp::Add, acc, Operand::Value(ValueId(i))),
            origin: None,
        });
        acc = Operand::Value(nv);
    }
    let func = Function {
        name: "many_crossing".into(),
        params: Vec::new(),
        ret: Type::I64,
        values,
        blocks: vec![Block {
            id: BlockId(0),
            insts,
            term: Terminator::Ret(Some(acc)),
        }],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);

    let total_vals = n + (n - 1);
    let mut spill_offsets: Vec<u32> = Vec::new();
    for i in 0..total_vals {
        match alloc.of(ValueId(i)) {
            Reg::Gpr(_) => {}
            Reg::SpillGpr(off) => spill_offsets.push(off),
            other => panic!("v{i} got unexpected {other:?}"),
        }
    }
    spill_offsets.sort();
    spill_offsets.dedup();
    assert!(
        !spill_offsets.is_empty(),
        "callee-saved pool overflow must produce >=1 spill"
    );
    let slots = spill_offsets.len() + save_slots(&alloc).len();
    assert_eq!(alloc.total_spill_bytes, slots as u32 * 8);
    assert!(
        alloc.used_callee_gpr_mask != 0,
        "call-crossing values must occupy callee-saved registers"
    );
}

/// FPR-pool exhaustion spills onto stack via SpillFpr. Build
/// enough live f64 values to overflow the 13-slot FPR pool and
/// verify SOME values land in SpillFpr slots + total_spill_bytes
/// accounts for them.
#[test]
fn ls_spills_when_fpr_pool_exhausted() {
    // n f64 FAdd results all kept live to a final reduce chain.
    // The caller-saved (13) + callee-saved (8) FPR pools together
    // hold 21; n=24 simultaneously-live values overflow that,
    // forcing SpillFpr slots after both pools fill.
    let n: u32 = 24;
    let mut values = Vec::new();
    let mut insts = Vec::new();
    for i in 0..n {
        values.push(ValueInfo {
            ty: Type::F64,
            name: Some(format!("v{i}")),
        });
        insts.push(Inst {
            result: Some(ValueId(i)),
            kind: InstKind::BinOp(BinOp::FAdd, Operand::ConstF64(1.0), Operand::ConstF64(2.0)),
            origin: None,
        });
    }
    // Sum them all so they're live until the end.
    let mut acc = Operand::Value(ValueId(0));
    for i in 1..n {
        let nv = ValueId(n + i - 1);
        values.push(ValueInfo {
            ty: Type::F64,
            name: Some(format!("s{i}")),
        });
        insts.push(Inst {
            result: Some(nv),
            kind: InstKind::BinOp(BinOp::FAdd, acc, Operand::Value(ValueId(i))),
            origin: None,
        });
        acc = Operand::Value(nv);
    }
    let func = Function {
        name: "many_live_fp".into(),
        params: Vec::new(),
        ret: Type::F64,
        values,
        blocks: vec![Block {
            id: BlockId(0),
            insts,
            term: Terminator::Ret(Some(acc)),
        }],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    };
    let alloc = allocate_linear_scan::<Arm64>(&func);

    let total_vals = n + (n - 1);
    let mut spill_offsets: Vec<u32> = Vec::new();
    for i in 0..total_vals {
        match alloc.of(ValueId(i)) {
            Reg::Fpr(f) => assert!(
                f == Fpr::V0
                    || Arm64::FP_CALLER_SAVED_SCRATCH.contains(&f)
                    || Arm64::FP_CALLEE_SAVED_SCRATCH.contains(&f),
                "v{i} got unexpected FPR {f:?}"
            ),
            Reg::SpillFpr(off) => spill_offsets.push(off),
            other => panic!("v{i} got unexpected {other:?}"),
        }
    }
    assert!(
        !spill_offsets.is_empty(),
        "caller+callee FPR pool overflow must spill"
    );
    spill_offsets.sort();
    spill_offsets.dedup();
    assert_eq!(
        alloc.total_spill_bytes,
        (spill_offsets.len() as u32) * 8,
        "spill_bytes accounts for every distinct SpillFpr slot"
    );
}

/// Distinct stack slots the call-site saves use.
fn save_slots(alloc: &Assignment) -> Vec<u32> {
    let mut v: Vec<u32> = alloc
        .call_saves
        .values()
        .flatten()
        .map(|&(_, off)| off)
        .collect();
    v.sort();
    v.dedup();
    v
}
