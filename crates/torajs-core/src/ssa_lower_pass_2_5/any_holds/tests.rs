use super::*;
use crate::ssa::{BlockId, Terminator};

fn module() -> Module {
    Module {
        struct_layouts: vec![Vec::new(), Vec::new()],
        ..Default::default()
    }
}

fn push(m: &mut Module, f: Function) -> FuncId {
    let id = FuncId(m.funcs.len() as u32);
    m.funcs.push(f);
    id
}

fn cell(f: &mut Function, entry: BlockId, sid: u32) -> Operand {
    Operand::Value(f.append_inst(
        entry,
        InstKind::AllocaBytes(32),
        Type::Obj(StructId(sid)),
        None,
    ))
}

fn boxed(f: &mut Function, entry: BlockId, tag: i64, v: Operand) -> Operand {
    Operand::Value(f.append_inst(entry, InstKind::BoxAny(tag, v), Type::Any, None))
}

#[test]
fn a_widened_parameter_holds_what_every_call_site_boxes() {
    let mut m = module();
    let mut callee = Function::new("ctor", Type::Void);
    let p = callee.add_param(Type::Any, "l");
    let entry = callee.add_block();
    let slot = callee.append_inst(entry, InstKind::Alloca(Type::Any), Type::Ptr, None);
    callee.append_void(
        entry,
        InstKind::Store(Operand::Value(p), Operand::Value(slot), 0),
    );
    let read = callee.append_inst(
        entry,
        InstKind::Load(Type::Any, Operand::Value(slot), 0),
        Type::Any,
        None,
    );
    callee.set_term(entry, Terminator::Ret(None));
    let ctor = push(&mut m, callee);
    let mut caller = Function::new("f", Type::Void);
    let entry = caller.add_block();
    let c = cell(&mut caller, entry, 1);
    let b = boxed(&mut caller, entry, BOX_HEAP, c);
    caller.append_void(
        entry,
        InstKind::call(crate::ssa::CallTarget::post_settle(ctor), vec![b]),
    );
    let n = boxed(&mut caller, entry, BOX_NULL, Operand::ConstI64(0));
    caller.append_void(
        entry,
        InstKind::call(crate::ssa::CallTarget::post_settle(ctor), vec![n]),
    );
    caller.set_term(entry, Terminator::Ret(None));
    push(&mut m, caller);
    let holds = AnyHolds::of(&m);
    assert_eq!(
        holds.eval(ctor, &Operand::Value(read)),
        Holds::Cells(vec![StructId(1)])
    );
}

/// What an adapter nobody references hands on reaches no
/// parameter; once something takes its address, it does.
#[test]
fn an_unreferenced_adapter_reaches_no_parameter() {
    let mut m = module();
    let mut callee = Function::new("ctor", Type::Void);
    let p = callee.add_param(Type::Any, "l");
    callee.add_block();
    let ctor = push(&mut m, callee);
    let mut adapter = Function::new("__boxed_ctor", Type::Void);
    let entry = adapter.add_block();
    let num = boxed(&mut adapter, entry, 2, Operand::ConstI64(7));
    adapter.append_void(
        entry,
        InstKind::call(crate::ssa::CallTarget::post_settle(ctor), vec![num]),
    );
    adapter.set_term(entry, Terminator::Ret(None));
    let a = push(&mut m, adapter);
    let mut caller = Function::new("f", Type::Void);
    let entry = caller.add_block();
    let c = cell(&mut caller, entry, 1);
    let b = boxed(&mut caller, entry, BOX_HEAP, c);
    caller.append_void(
        entry,
        InstKind::call(crate::ssa::CallTarget::post_settle(ctor), vec![b]),
    );
    caller.set_term(entry, Terminator::Ret(None));
    push(&mut m, caller);
    let holds = AnyHolds::of(&m);
    assert!(holds.is_dead(a));
    assert_eq!(
        holds.eval(ctor, &Operand::Value(p)),
        Holds::Cells(vec![StructId(1)])
    );
    let mut taker = Function::new("g", Type::Void);
    let entry = taker.add_block();
    taker.append_inst(entry, InstKind::FnAddr(a), Type::Ptr, None);
    taker.set_term(entry, Terminator::Ret(None));
    push(&mut m, taker);
    let holds = AnyHolds::of(&m);
    assert!(!holds.is_dead(a));
    assert_eq!(holds.eval(ctor, &Operand::Value(p)), Holds::Unknown);
}

#[test]
fn an_address_taken_or_uncalled_function_holds_anything() {
    let mut m = module();
    let mut taken = Function::new("g", Type::Void);
    let p = taken.add_param(Type::Any, "x");
    taken.add_block();
    let g = push(&mut m, taken);
    let mut lone = Function::new("h", Type::Void);
    let q = lone.add_param(Type::Any, "x");
    lone.add_block();
    let h = push(&mut m, lone);
    let mut caller = Function::new("f", Type::Void);
    let entry = caller.add_block();
    caller.append_inst(entry, InstKind::FnAddr(g), Type::Ptr, None);
    let n = boxed(&mut caller, entry, BOX_NULL, Operand::ConstI64(0));
    caller.append_void(
        entry,
        InstKind::call(crate::ssa::CallTarget::post_settle(g), vec![n]),
    );
    caller.set_term(entry, Terminator::Ret(None));
    push(&mut m, caller);
    let holds = AnyHolds::of(&m);
    assert_eq!(holds.eval(g, &Operand::Value(p)), Holds::Unknown);
    assert_eq!(holds.eval(h, &Operand::Value(q)), Holds::Unknown);
}

#[test]
fn a_function_a_table_holds_is_address_taken() {
    let mut m = module();
    let mut row = Function::new("__cm_C__m", Type::Void);
    let p = row.add_param(Type::Any, "x");
    row.add_block();
    let fid = push(&mut m, row);
    let mut caller = Function::new("f", Type::Void);
    let entry = caller.add_block();
    let n = boxed(&mut caller, entry, BOX_NULL, Operand::ConstI64(0));
    caller.append_void(
        entry,
        InstKind::call(crate::ssa::CallTarget::post_settle(fid), vec![n]),
    );
    caller.set_term(entry, Terminator::Ret(None));
    push(&mut m, caller);
    assert_eq!(
        AnyHolds::of(&m).eval(fid, &Operand::Value(p)),
        Holds::none()
    );
    m.vtable_globals.push(crate::ssa::VtableGlobal {
        kind: crate::ssa::TableKind::Dispatch,
        class_name: "C".into(),
        fn_ids: vec![None, Some(fid)],
    });
    assert_eq!(
        AnyHolds::of(&m).eval(fid, &Operand::Value(p)),
        Holds::Unknown
    );
}

#[test]
fn a_slot_behind_a_bare_pointer_is_not_folded() {
    let mut m = module();
    let mut f = Function::new("f", Type::Void);
    let entry = f.add_block();
    let bx = f.append_inst(
        entry,
        InstKind::call(crate::ssa::CallTarget::post_settle(FuncId(0)), vec![]),
        Type::Ptr,
        None,
    );
    let n = boxed(&mut f, entry, BOX_NULL, Operand::ConstI64(0));
    f.append_void(entry, InstKind::Store(n, Operand::Value(bx), 0));
    let read = f.append_inst(
        entry,
        InstKind::Load(Type::Any, Operand::Value(bx), 0),
        Type::Any,
        None,
    );
    f.set_term(entry, Terminator::Ret(None));
    let fid = push(&mut m, f);
    assert_eq!(
        AnyHolds::of(&m).eval(fid, &Operand::Value(read)),
        Holds::Unknown
    );
}

#[test]
fn a_box_of_a_non_cell_and_a_foreign_call_are_unknown() {
    let mut m = module();
    let mut f = Function::new("f", Type::Void);
    let entry = f.add_block();
    let num = boxed(&mut f, entry, 2, Operand::ConstI64(7));
    let call = f.append_inst(
        entry,
        InstKind::call(crate::ssa::CallTarget::post_settle(FuncId(0)), vec![]),
        Type::Any,
        None,
    );
    f.set_term(entry, Terminator::Ret(None));
    let fid = push(&mut m, f);
    let holds = AnyHolds::of(&m);
    assert_eq!(holds.eval(fid, &num), Holds::Unknown);
    assert_eq!(holds.eval(fid, &Operand::Value(call)), Holds::Unknown);
}

/// The runtime declares about a thousand functions, most of them
/// with `any` params, and a small program calls a handful: what
/// the analysis keeps must not grow with the declarations.
#[test]
fn declarations_add_nothing_to_the_tables() {
    let mut m = module();
    for i in 0..1000 {
        let mut d = Function::new(format!("__torajs_decl_{i}"), Type::Any);
        d.add_unnamed_param(Type::Any);
        push(&mut m, d);
    }
    let mut f = Function::new("f", Type::Void);
    let p = f.add_param(Type::Any, "x");
    let entry = f.add_block();
    f.append_void(
        entry,
        InstKind::call(
            crate::ssa::CallTarget::post_settle(FuncId(0)),
            vec![Operand::Value(p)],
        ),
    );
    f.set_term(entry, Terminator::Ret(None));
    push(&mut m, f);
    let holds = AnyHolds::of(&m);
    assert_eq!(holds.params.len(), 1);
    let kept = |t: &FnFacts| t.params.len() + t.stores.len();
    assert_eq!(holds.facts.iter().map(kept).sum::<usize>(), 1);
}
