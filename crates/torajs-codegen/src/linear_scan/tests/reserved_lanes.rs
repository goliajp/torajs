//! Allocation under [`TestIsa`], whose second and third integer
//! argument registers, second floating-point one and return registers
//! are reserved operand scratch: none may hold a value across an
//! instruction.

use super::*;
use crate::isa::test_isa::TestIsa;
use crate::linear_scan_lanes::reserved_scratch;

/// `fn f(a, b) -> ty { a <op> b }` with no call: v0 = a, v1 = b, v2 =
/// the returned result.
fn binary_of_params(ty: Type, op: BinOp) -> Function {
    let val = |name: &str| ValueInfo {
        ty,
        name: Some(name.into()),
    };
    Function {
        name: "f".into(),
        params: vec![ValueId(0), ValueId(1)],
        ret: ty,
        values: vec![val("a"), val("b"), val("r")],
        blocks: vec![Block {
            id: BlockId(0),
            insts: vec![Inst {
                result: Some(ValueId(2)),
                kind: InstKind::BinOp(op, Operand::Value(ValueId(0)), Operand::Value(ValueId(1))),
                origin: None,
            }],
            term: Terminator::Ret(Some(Operand::Value(ValueId(2)))),
        }],
        current_origin: None,
        origin: Default::default(),
    }
}

fn reserved(reg: Reg) -> bool {
    reserved_scratch::<TestIsa>(reg)
}

#[test]
fn an_int_param_arriving_in_reserved_scratch_moves_out_on_entry() {
    let alloc = allocate_linear_scan::<TestIsa>(&binary_of_params(Type::I64, BinOp::Add));
    // the first lane is no scratch: that param stays, as on AArch64
    assert_eq!(alloc.of(ValueId(0)), Reg::Gpr(Gpr::X0));
    // crossing no call, b takes the first caller-saved register, which
    // the frame need not save
    let b = alloc.of(ValueId(1));
    assert_eq!(b, Reg::Gpr(TestIsa::CALLER_SAVED_SCRATCH[0]));
    assert_eq!(alloc.param_entry_moves, vec![(Reg::Gpr(Gpr::X10), b)]);
    let r = alloc.of(ValueId(2));
    assert!(!reserved(r), "return value parked in {r:?}");
}

#[test]
fn an_fp_param_arriving_in_reserved_scratch_moves_out_on_entry() {
    let alloc = allocate_linear_scan::<TestIsa>(&binary_of_params(Type::F64, BinOp::FAdd));
    assert_eq!(alloc.of(ValueId(0)), Reg::Fpr(Fpr::V0));
    let b = alloc.of(ValueId(1));
    assert!(!reserved(b), "{b:?}");
    assert_eq!(alloc.param_entry_moves, vec![(Reg::Fpr(Fpr::V17), b)]);
    let r = alloc.of(ValueId(2));
    assert!(!reserved(r), "return value parked in {r:?}");
}

#[test]
fn a_lone_return_value_skips_a_reserved_return_register() {
    // `fn f() -> i64 { 1 + 2 }`: AArch64 parks the sum in x0
    // (`ls_one_plus_two_returns_x0`); here it takes a pool register
    let func = Function {
        params: Vec::new(),
        values: vec![ValueInfo {
            ty: Type::I64,
            name: None,
        }],
        blocks: vec![Block {
            id: BlockId(0),
            insts: vec![Inst {
                result: Some(ValueId(0)),
                kind: InstKind::BinOp(BinOp::Add, Operand::ConstI64(1), Operand::ConstI64(2)),
                origin: None,
            }],
            term: Terminator::Ret(Some(Operand::Value(ValueId(0)))),
        }],
        ..binary_of_params(Type::I64, BinOp::Add)
    };
    let v = allocate_linear_scan::<TestIsa>(&func).of(ValueId(0));
    assert_ne!(v, Reg::Gpr(TestIsa::RET));
    assert!(
        matches!(v, Reg::Gpr(g) if TestIsa::CALLER_SAVED_SCRATCH.contains(&g)),
        "{v:?}"
    );
}

#[test]
fn arm64_keeps_its_params_in_their_lanes() {
    let alloc = allocate_linear_scan::<Arm64>(&binary_of_params(Type::I64, BinOp::Add));
    assert_eq!(alloc.of(ValueId(1)), Reg::Gpr(Gpr::X1));
    assert!(alloc.param_entry_moves.is_empty());
}

fn val(id: ValueId) -> Operand {
    Operand::Value(id)
}

fn add(f: &mut Function, b: BlockId, x: Operand, y: Operand) -> ValueId {
    f.append_inst(b, InstKind::BinOp(BinOp::Add, x, y), Type::I64, None)
}

fn call(f: &mut Function, b: BlockId) -> ValueId {
    f.append_inst(
        b,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
            Vec::new(),
        ),
        Type::I64,
        None,
    )
}

fn callee_saved(reg: Reg) -> bool {
    matches!(reg, Reg::Gpr(g) if TestIsa::CALLEE_SAVED_SCRATCH.contains(&g))
}

#[test]
fn two_params_arriving_in_reserved_scratch_both_move_out() {
    // `fn f(a, b, c) { a + b + c }`: b arrives in x10, c in x9
    let mut f = Function::new("f", Type::I64);
    let entry = f.add_block();
    let [a, b, c] = ["a", "b", "c"].map(|n| f.add_param(Type::I64, n));
    let ab = add(&mut f, entry, val(a), val(b));
    let r = add(&mut f, entry, val(ab), val(c));
    f.set_term(entry, Terminator::Ret(Some(val(r))));
    let alloc = allocate_linear_scan::<TestIsa>(&f);
    let (hb, hc) = (alloc.of(b), alloc.of(c));
    for h in [hb, hc] {
        assert!(!reserved(h), "{h:?}");
        assert_ne!(h, alloc.of(a));
    }
    assert_ne!(hb, hc);
    assert_eq!(
        alloc.param_entry_moves,
        vec![(Reg::Gpr(Gpr::X10), hb), (Reg::Gpr(Gpr::X9), hc)]
    );
}

/// `fn f(p0, .., p7) { p0 + .. + p7 }` reads every param: the reserved
/// ones, crossing no call, move to caller-saved registers in which no
/// param arrives, so no entry move overwrites another's source.
#[test]
fn a_reserved_param_moves_to_no_other_params_arrival_register() {
    let mut f = Function::new("f", Type::I64);
    let entry = f.add_block();
    let ps: Vec<ValueId> = (0..8).map(|_| f.add_param(Type::I64, "p")).collect();
    let mut acc = ps[0];
    for p in &ps[1..] {
        acc = add(&mut f, entry, val(acc), val(*p));
    }
    f.set_term(entry, Terminator::Ret(Some(val(acc))));
    let alloc = allocate_linear_scan::<TestIsa>(&f);
    for (src, dst) in &alloc.param_entry_moves {
        assert!(reserved(*src), "{src:?}");
        let arrival = |r: &Reg| TestIsa::ARG.iter().any(|g| Reg::Gpr(*g) == *r);
        assert!(
            !arrival(dst) && !reserved(*dst) && !callee_saved(*dst),
            "{dst:?}"
        );
    }
    assert_eq!(alloc.param_entry_moves.len(), 2);
}

/// `fn f(a, b) { a }`: b, in reserved scratch, is read nowhere and
/// moves nowhere.
#[test]
fn an_unread_reserved_param_takes_no_register() {
    let mut f = binary_of_params(Type::I64, BinOp::Add);
    f.blocks[0].insts.clear();
    f.blocks[0].term = Terminator::Ret(Some(Operand::Value(ValueId(0))));
    let alloc = allocate_linear_scan::<TestIsa>(&f);
    assert!(alloc.param_entry_moves.is_empty());
    assert_eq!(alloc.of(ValueId(1)), Reg::Gpr(Gpr::X10));
}

#[test]
fn a_reserved_param_crossing_a_call_moves_to_a_callee_saved_register() {
    // `fn f(a, b) { g() + b }`
    let mut f = Function::new("f", Type::I64);
    let entry = f.add_block();
    let _a = f.add_param(Type::I64, "a");
    let b = f.add_param(Type::I64, "b");
    let g = call(&mut f, entry);
    let r = add(&mut f, entry, val(g), val(b));
    f.set_term(entry, Terminator::Ret(Some(val(r))));
    let alloc = allocate_linear_scan::<TestIsa>(&f);
    let hb = alloc.of(b);
    assert!(callee_saved(hb), "{hb:?}");
    assert_eq!(alloc.param_entry_moves, vec![(Reg::Gpr(Gpr::X10), hb)]);
}

#[test]
fn a_reserved_param_spills_once_the_callee_saved_pool_is_used_up() {
    // `fn f(a, b) { g() + b }`
    let mut f = Function::new("f", Type::I64);
    let entry = f.add_block();
    let _a = f.add_param(Type::I64, "a");
    let b = f.add_param(Type::I64, "b");
    let g = call(&mut f, entry);
    let r = add(&mut f, entry, val(g), val(b));
    f.set_term(entry, Terminator::Ret(Some(val(r))));
    let alloc = allocate_linear_scan_reserving::<TestIsa>(
        &f,
        InlineSites::default(),
        TestIsa::CALLEE_SAVED_SCRATCH,
    );
    let hb = alloc.of(b);
    assert!(matches!(hb, Reg::SpillGpr(_)), "{hb:?}");
    assert_eq!(alloc.param_entry_moves, vec![(Reg::Gpr(Gpr::X10), hb)]);
}

#[test]
fn an_evicted_reserved_param_moves_into_its_spill_slot() {
    // `fn f(a, b) { t_k = a + k (k < 10); g(); sum(t_k) + b }`: b, read
    // last, has the furthest end when the callee-saved pool runs out
    let mut f = Function::new("f", Type::I64);
    let entry = f.add_block();
    let a = f.add_param(Type::I64, "a");
    let b = f.add_param(Type::I64, "b");
    let ts: Vec<ValueId> = (0..10)
        .map(|k| add(&mut f, entry, val(a), Operand::ConstI64(k)))
        .collect();
    call(&mut f, entry);
    let mut acc = ts[0];
    for t in &ts[1..] {
        acc = add(&mut f, entry, val(acc), val(*t));
    }
    let r = add(&mut f, entry, val(acc), val(b));
    f.set_term(entry, Terminator::Ret(Some(val(r))));
    let alloc = allocate_linear_scan::<TestIsa>(&f);
    let hb = alloc.of(b);
    assert!(matches!(hb, Reg::SpillGpr(_)), "{hb:?}");
    assert_eq!(
        alloc
            .param_entry_moves
            .iter()
            .find(|(src, _)| *src == Reg::Gpr(Gpr::X10)),
        Some(&(Reg::Gpr(Gpr::X10), hb)),
        "{:?}",
        alloc.param_entry_moves
    );
}

#[test]
fn a_return_value_crossing_a_call_skips_a_reserved_return_register() {
    // `fn f(a) { r = a + 1; g(); r }`
    let mut f = Function::new("f", Type::I64);
    let entry = f.add_block();
    let a = f.add_param(Type::I64, "a");
    let r = add(&mut f, entry, val(a), Operand::ConstI64(1));
    call(&mut f, entry);
    f.set_term(entry, Terminator::Ret(Some(val(r))));
    let hr = allocate_linear_scan::<TestIsa>(&f).of(r);
    assert!(callee_saved(hr), "{hr:?}");
}

#[test]
fn no_return_value_of_several_rets_takes_a_reserved_return_register() {
    // `fn f(a, b) { if (a < 2) return b + 1; return a + 2 }`
    let mut f = Function::new("f", Type::I64);
    let [entry, base, rec] = [f.add_block(), f.add_block(), f.add_block()];
    let a = f.add_param(Type::I64, "a");
    let b = f.add_param(Type::I64, "b");
    let lt = f.append_inst(
        entry,
        InstKind::ICmp(IPred::Slt, val(a), Operand::ConstI64(2)),
        Type::Bool,
        None,
    );
    f.set_term(
        entry,
        Terminator::CondBr {
            cond: val(lt),
            then_blk: base,
            else_blk: rec,
        },
    );
    let r1 = add(&mut f, base, val(b), Operand::ConstI64(1));
    f.set_term(base, Terminator::Ret(Some(val(r1))));
    let r2 = add(&mut f, rec, val(a), Operand::ConstI64(2));
    f.set_term(rec, Terminator::Ret(Some(val(r2))));
    let alloc = allocate_linear_scan::<TestIsa>(&f);
    for v in [b, r1, r2] {
        let h = alloc.of(v);
        assert!(!reserved(h), "{v:?} in {h:?}");
    }
}
