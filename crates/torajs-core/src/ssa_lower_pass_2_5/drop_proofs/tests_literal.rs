//! Hand-built modules of object literals: when a list built of fresh
//! literals is acyclic.

use super::acyclic::unbuffered;
use super::undef::Shared;
use crate::ast::PropKey;
use crate::ssa::{
    BlockId, FuncId, Function, InstKind, Module, Operand, StructId, Terminator, Type,
};
use crate::ssa_lower::OBJ_HEADER_SIZE;

const ALLOC: FuncId = FuncId(0);
const READS: FuncId = FuncId(1);
const NEXT: u64 = OBJ_HEADER_SIZE;

fn own() -> Type {
    Type::Obj(StructId(0))
}

/// Layout 0 `{next: 0}`; func 0 allocates, func 1 is a runtime entry
/// that reads a pointer, `main` is built by `body`. Answers whether
/// no cell of layout 0 can be buffered.
fn list_case(body: impl FnOnce(&mut Function, BlockId)) -> bool {
    let mut m = Module {
        struct_layouts: vec![vec![(PropKey::from("next"), own())]],
        ..Default::default()
    };
    for (name, param) in [
        ("__torajs_obj_alloc", Type::I64),
        ("__torajs_reads_ptr", Type::Ptr),
    ] {
        let mut f = Function::new(name, Type::Ptr);
        f.add_param(param, "p");
        m.funcs.push(f);
    }
    let mut f = Function::new("main", Type::Void);
    let b = f.add_block();
    body(&mut f, b);
    f.set_term(b, Terminator::Ret(None));
    m.funcs.push(f);
    let skip = vec![false; m.funcs.len()];
    unbuffered(&m, &Shared::new(&m, &skip), &Default::default(), 0)
}

/// `{ next }`: a fresh cell whose field is `next`.
fn lit(f: &mut Function, b: BlockId, next: Operand) -> Operand {
    let size = vec![Operand::ConstI64(40)];
    let c = Operand::Value(f.append_inst(b, InstKind::Call(ALLOC, size), own(), None));
    f.append_void(b, InstKind::Store(next, c, NEXT));
    c
}

fn slot(f: &mut Function, b: BlockId) -> Operand {
    Operand::Value(f.append_inst(b, InstKind::Alloca(own()), Type::Ptr, None))
}

fn load(f: &mut Function, b: BlockId, p: Operand, off: u64) -> Operand {
    Operand::Value(f.append_inst(b, InstKind::Load(own(), p, off), own(), None))
}

#[test]
fn a_list_built_by_fresh_literals_and_walked_is_unbuffered() {
    assert!(list_case(|f, b| {
        // head = { next: head }, twice; then p = head; p = p.next
        let head = slot(f, b);
        f.append_void(b, InstKind::Store(Operand::ConstPtrNull, head, 0));
        for _ in 0..2 {
            let h = load(f, b, head, 0);
            let c = lit(f, b, h);
            f.append_void(b, InstKind::Store(c, head, 0));
        }
        let p = slot(f, b);
        let h = load(f, b, head, 0);
        f.append_void(b, InstKind::Store(h, p, 0));
        let at = load(f, b, p, 0);
        let next = load(f, b, at, NEXT);
        f.append_void(b, InstKind::Store(next, p, 0));
    }));
}

#[test]
fn a_field_read_off_a_fresh_cell_may_be_a_private_cell() {
    // a.next = c.next, with c.next = b and b.next = a: a ring
    assert!(!list_case(|f, b| {
        let a = lit(f, b, Operand::ConstPtrNull);
        let bb = lit(f, b, a);
        let c = lit(f, b, bb);
        let x = load(f, b, c, NEXT);
        f.append_void(b, InstKind::Store(x, a, NEXT));
    }));
    // a.next = b.next, with b.next = a: a points at itself
    assert!(!list_case(|f, b| {
        let a = lit(f, b, Operand::ConstPtrNull);
        let bb = lit(f, b, a);
        let x = load(f, b, bb, NEXT);
        f.append_void(b, InstKind::Store(x, a, NEXT));
    }));
}

#[test]
fn a_cell_stored_after_another_is_no_longer_fresh() {
    // b.next = a; a.next = b
    assert!(!list_case(|f, b| {
        let a = lit(f, b, Operand::ConstPtrNull);
        let bb = lit(f, b, Operand::ConstPtrNull);
        f.append_void(b, InstKind::Store(a, bb, NEXT));
        f.append_void(b, InstKind::Store(bb, a, NEXT));
    }));
    // c.next = c
    assert!(!list_case(|f, b| {
        let c = lit(f, b, Operand::ConstPtrNull);
        f.append_void(b, InstKind::Store(c, c, NEXT));
    }));
}

/// `b.next = x`, where `x` is read back from a slot that a fresh `a`
/// (or else a published cell, the parameter) was stored in, and `b`,
/// allocated first, was stored in a slot of its own (so it is private
/// but not fresh).
fn through_slot_into_a_used_cell(x_is_a: bool) -> bool {
    list_case(|f, b| {
        let param = Operand::Value(f.add_param(own(), "p"));
        let bb = lit(f, b, Operand::ConstPtrNull);
        let keep = slot(f, b);
        f.append_void(b, InstKind::Store(bb, keep, 0));
        let a = lit(f, b, Operand::ConstPtrNull);
        let s = slot(f, b);
        let held = if x_is_a { a } else { param };
        f.append_void(b, InstKind::Store(held, s, 0));
        let x = load(f, b, s, 0);
        f.append_void(b, InstKind::Store(x, bb, NEXT));
    })
}

#[test]
fn a_slot_that_may_hold_a_private_cell_reads_back_as_one() {
    assert!(through_slot_into_a_used_cell(false));
    assert!(!through_slot_into_a_used_cell(true));
}

#[test]
fn a_private_cell_goes_only_into_a_slot_whose_address_stays_home() {
    for escapes in [false, true] {
        let ok = list_case(|f, b| {
            let s = slot(f, b);
            if escapes {
                f.append_inst(b, InstKind::Call(READS, vec![s]), Type::Ptr, None);
            }
            let a = lit(f, b, Operand::ConstPtrNull);
            f.append_void(b, InstKind::Store(a, s, 0));
        });
        assert_eq!(ok, !escapes, "escapes: {escapes}");
    }
}
