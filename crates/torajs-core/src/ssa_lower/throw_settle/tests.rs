use std::collections::{HashMap, HashSet};
use std::panic::Location;

use super::{Inputs, settle};
use crate::ssa::throw_ledger::{CheckKind, SettleScope};
use crate::ssa::{
    BlockId, CallTarget, FnTable, FuncId, Function, GlobalTarget, IPred, InstKind, Module, Operand,
    RuntimeStatic, Terminator, Type,
};
use crate::ssa_lower::throw_calls::Predicted;

/// A body of one block: a `ThrowSignal` before the return when `raises`.
fn leaf(name: &str, raises: bool) -> Function {
    let mut f = Function::new(name, Type::Void);
    let b = f.add_block();
    if raises {
        f.append_void(b, InstKind::ThrowSignal);
    }
    f.set_term(b, Terminator::Ret(None));
    f
}

/// A probe and its branch after the calls in `b`, as a pending check
/// emits them; answers the clear side.
fn pending(f: &mut Function, b: BlockId, callee: FuncId) -> BlockId {
    let (before, insts) = (f.blocks.len(), f.blocks[b.0 as usize].insts.len());
    let p = f.append_inst(
        b,
        InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::ThrowActive)),
        Type::Ptr,
        None,
    );
    let v = f.append_inst(
        b,
        InstKind::Load(Type::I64, Operand::Value(p), 0),
        Type::I64,
        None,
    );
    let ne = InstKind::ICmp(IPred::Ne, Operand::Value(v), Operand::ConstI64(0));
    let c = f.append_inst(b, ne, Type::Bool, None);
    let clear = f.add_block();
    let throw = f.add_block();
    let cond = Operand::Value(c);
    let term = Terminator::CondBr {
        cond,
        then_blk: throw,
        else_blk: clear,
    };
    f.set_term(b, term);
    f.append_void(throw, InstKind::ThrowSignal);
    f.set_term(throw, Terminator::Ret(None));
    let kind = CheckKind {
        always: false,
        today: false,
        via_kernel: false,
        unresolved: false,
    };
    let callees = vec![crate::ssa::Callee::Fn(callee)];
    let site = Location::caller();
    f.record_check((b, before, insts), callees, String::new(), kind, site);
    clear
}

/// `caller` calls `quiet` and then `loud`, a pending check after each.
fn module() -> Module {
    let mut m = Module::default();
    m.funcs.push(leaf("quiet", false));
    m.funcs.push(leaf("loud", true));
    let mut f = Function::new("caller", Type::Void);
    let mut b = f.add_block();
    for g in [FuncId(0), FuncId(1)] {
        f.call_user(b, g, Vec::new(), None).group.take();
        b = pending(&mut f, b, g);
    }
    f.set_term(b, Terminator::Ret(None));
    m.funcs.push(f);
    m
}

fn run(m: &mut Module) -> u64 {
    let predicted = Predicted::new(HashSet::new(), false);
    let table = FnTable::default();
    let retargets = HashMap::new();
    let inputs = Inputs {
        predicted: &predicted,
        fn_table: &table,
        retargets: &retargets,
    };
    settle(m, inputs).issues
}

fn probes(f: &Function) -> usize {
    let insts = f.blocks.iter().flat_map(|b| b.insts.iter());
    insts
        .filter(|i| matches!(&i.kind, InstKind::GlobalRef(_)))
        .count()
}

#[test]
fn a_check_after_a_body_that_cannot_raise_leaves_and_its_throw_side_goes() {
    let _on = SettleScope::on();
    let mut m = module();
    let before = m.funcs[2].blocks.len();
    assert_eq!(probes(&m.funcs[2]), 2);
    assert_eq!(run(&mut m), 0);
    let f = &m.funcs[2];
    assert!(f.throw_ledger.is_none());
    // the check after `loud` stays; the one after `quiet` is gone with
    // its throw side, and its clear side is merged back into its block
    assert_eq!(probes(f), 1);
    assert!(matches!(f.blocks[0].term, Terminator::CondBr { .. }));
    assert_eq!(f.blocks.len(), before - 2);
}

/// The three instructions of a probe in `b`.
fn probe(f: &mut Function, b: BlockId) -> Operand {
    let p = f.append_inst(
        b,
        InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::ThrowActive)),
        Type::Ptr,
        None,
    );
    let v = f.append_inst(
        b,
        InstKind::Load(Type::I64, Operand::Value(p), 0),
        Type::I64,
        None,
    );
    let ne = InstKind::ICmp(IPred::Ne, Operand::Value(v), Operand::ConstI64(0));
    Operand::Value(f.append_inst(b, ne, Type::Bool, None))
}

fn mark(f: &mut Function, b: BlockId, name: &str) {
    f.append_inst(
        b,
        InstKind::GlobalRef(GlobalTarget::Data(name.into())),
        Type::Ptr,
        None,
    );
}

/// `quiet()` in bb0, a slot hoisted into the entry later, an `if`
/// whose then side calls `quiet()` again and then yields, and a return.
/// With `checks`, a pending check follows the first call and a fused
/// handler's rethrow (its throw side holding a check of its own) the
/// second, as lowering emits them.
fn shaped(checks: bool) -> Function {
    let mut f = Function::new("f", Type::Void);
    let b0 = f.add_block();
    f.call_user(b0, FuncId(0), Vec::new(), None).group.take();
    let mut cur = b0;
    if checks {
        let start = (b0, f.blocks.len(), f.blocks[0].insts.len());
        let cond = probe(&mut f, b0);
        let clear = f.add_block();
        let throw = f.add_block();
        let term = Terminator::CondBr {
            cond,
            then_blk: throw,
            else_blk: clear,
        };
        f.set_term(b0, term);
        // a slot the throw side asked the entry for
        let slot = f.append_inst(b0, InstKind::Alloca(Type::I64), Type::Ptr, None);
        let store = InstKind::Store(Operand::ConstI64(0), Operand::Value(slot), 0);
        f.append_void(throw, store);
        f.append_void(throw, InstKind::ThrowSignal);
        f.set_term(throw, Terminator::Ret(None));
        record(&mut f, start);
        cur = clear;
    }
    mark(&mut f, b0, "slot");
    let (then, join) = (f.add_block(), f.add_block());
    let cond = Operand::ConstBool(true);
    let term = Terminator::CondBr {
        cond,
        then_blk: then,
        else_blk: join,
    };
    f.set_term(cur, term);
    f.call_user(then, FuncId(0), Vec::new(), None).group.take();
    let mut cur = then;
    if checks {
        let start = (then, f.blocks.len(), f.blocks[then.0 as usize].insts.len());
        let cond = probe(&mut f, then);
        let raise = f.add_block();
        let next = f.add_block();
        let term = Terminator::CondBr {
            cond,
            then_blk: raise,
            else_blk: next,
        };
        f.set_term(then, term);
        mark(&mut f, raise, "rethrow");
        let cond = probe(&mut f, raise);
        let (normal, thrown) = (f.add_block(), f.add_block());
        let term = Terminator::CondBr {
            cond,
            then_blk: thrown,
            else_blk: normal,
        };
        f.set_term(raise, term);
        f.append_void(thrown, InstKind::ThrowSignal);
        f.set_term(thrown, Terminator::Ret(None));
        f.set_term(normal, Terminator::Br(next));
        record(&mut f, start);
        cur = next;
    }
    mark(&mut f, cur, "yield");
    f.set_term(cur, Terminator::Br(join));
    f.set_term(join, Terminator::Ret(None));
    f
}

fn record(f: &mut Function, start: (BlockId, usize, usize)) {
    let kind = CheckKind {
        always: false,
        today: false,
        via_kernel: false,
        unresolved: false,
    };
    let callees = vec![crate::ssa::Callee::Fn(FuncId(0))];
    f.record_check(start, callees, String::new(), kind, Location::caller());
}

/// Each block's instructions (the entry's sorted) and terminator, with
/// the values left out.
fn shape(f: &Function) -> Vec<(Vec<String>, String)> {
    let text = |k: &InstKind| match k {
        InstKind::GlobalRef(s) => s.legacy_name().into_owned(),
        k => format!("{k:?}"),
    };
    let mut out: Vec<(Vec<String>, String)> = (f.blocks.iter())
        .map(|b| {
            (
                b.insts.iter().map(|i| text(&i.kind)).collect(),
                format!("{:?}", b.term),
            )
        })
        .collect();
    out[0].0.sort();
    out
}

#[test]
fn a_dropped_check_leaves_its_blocks_as_if_never_emitted() {
    let _on = SettleScope::on();
    let mut m = Module::default();
    m.funcs.push(leaf("quiet", false));
    m.funcs.push(shaped(true));
    assert_eq!(m.funcs[1].blocks.len(), 9);
    assert_eq!(run(&mut m), 0);
    let off = shaped(false);
    assert_eq!(shape(&m.funcs[1]), shape(&off));
}

#[test]
fn a_call_the_ledger_never_declared_is_reported() {
    let _on = SettleScope::on();
    let mut m = module();
    let stray = InstKind::call(CallTarget::post_settle(FuncId(1)), Vec::new());
    let inst = crate::ssa::Inst {
        result: None,
        kind: stray,
        origin: None,
    };
    m.funcs[2].blocks[0].insts.insert(0, inst);
    assert!(run(&mut m) > 0);
}

#[test]
fn the_clear_side_of_a_check_is_not_its_throw_side() {
    let _on = SettleScope::on();
    let mut f = Function::new("f", Type::Void);
    let at = f.add_block();
    f.call_user(at, FuncId(0), Vec::new(), None).group.take();
    // the fused handler's rethrow makes its raise block before the block
    // the code after the check continues in
    let (before, insts) = (f.blocks.len(), f.blocks[0].insts.len());
    let raise = f.add_block();
    let next = f.add_block();
    let cond = Operand::ConstBool(true);
    let term = Terminator::CondBr {
        cond,
        then_blk: raise,
        else_blk: next,
    };
    f.set_term(at, term);
    f.set_term(raise, Terminator::Br(next));
    let kind = CheckKind {
        always: false,
        today: true,
        via_kernel: false,
        unresolved: false,
    };
    let callees = vec![crate::ssa::Callee::Fn(FuncId(0))];
    f.record_check(
        (at, before, insts),
        callees,
        String::new(),
        kind,
        Location::caller(),
    );
    assert!(f.pending_throw_side(raise.0 as usize));
    assert!(!f.pending_throw_side(next.0 as usize));
    assert!(!f.pending_throw_side(at.0 as usize));
}
