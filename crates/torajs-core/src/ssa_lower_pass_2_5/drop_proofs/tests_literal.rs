//! Hand-built modules of object literals: when a list built of fresh
//! literals is acyclic, and which inline drop tests a leaf shape
//! settles.

use super::acyclic::unbuffered;
use super::inline::{leaf_layout, sites};
use super::undef::Shared;
use crate::ast::PropKey;
use crate::ssa::{
    BinOp, BlockId, FuncId, Function, IPred, InstKind, Module, Operand, StructId, Terminator, Type,
};
use crate::ssa_lower::{OBJ_CLASS_TAG_OFF, OBJ_HEADER_SIZE, OBJ_PROPS_OFF};
use crate::ssa_lower_emit_drop_value::class_drop_fill::DropHooks;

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
    let c = Operand::Value(f.append_inst(
        b,
        InstKind::Call(crate::ssa::CallTarget::post_settle(ALLOC), size),
        own(),
        None,
    ));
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
                f.append_inst(
                    b,
                    InstKind::Call(crate::ssa::CallTarget::post_settle(READS), vec![s]),
                    Type::Ptr,
                    None,
                );
            }
            let a = lit(f, b, Operand::ConstPtrNull);
            f.append_void(b, InstKind::Store(a, s, 0));
        });
        assert_eq!(ok, !escapes, "escapes: {escapes}");
    }
}

/// Layout 0 `{n: i64}` (a leaf), layout 1 `{o: 0}`. `main` allocates a
/// cell of `sid` (stamped with tag `sid + 1` when `stamped`), boxes it
/// into `any` when `boxed`, and drops it inline: the bag test and its
/// one-call leg, then the buffer-flag test and its deferral. Settles
/// the module; answers the bag test's branch and else block, and the
/// flag test's branch.
fn leaf_case(sid: u32, stamped: bool, boxed: bool) -> (Operand, BlockId, BlockId, Operand) {
    let mut m = Module {
        struct_layouts: vec![
            vec![(PropKey::from("n"), Type::I64)],
            vec![(PropKey::from("o"), own())],
        ],
        ..Default::default()
    };
    for (name, param) in [
        ("__torajs_obj_alloc", Type::I64),
        ("__torajs_obj_props_drop_slow", Type::Ptr),
        ("__torajs_obj_drop_sized", Type::Ptr),
    ] {
        let mut f = Function::new(name, Type::Void);
        f.add_param(param, "p");
        m.funcs.push(f);
    }
    let ty = Type::Obj(StructId(sid));
    let mut f = Function::new("main", Type::Void);
    let b = f.add_block();
    let [leg, test, defer, free, after] = [(); 5].map(|_| f.add_block());
    let size = vec![Operand::ConstI64(40)];
    let c = Operand::Value(f.append_inst(
        b,
        InstKind::Call(crate::ssa::CallTarget::post_settle(ALLOC), size),
        ty,
        None,
    ));
    if stamped {
        let tag = Operand::ConstI64(sid as i64 + 1);
        f.append_void(b, InstKind::Store(tag, c, OBJ_CLASS_TAG_OFF));
    }
    if boxed {
        f.append_inst(b, InstKind::BoxAny(4, c), Type::Any, None);
    }
    let bag = f.append_inst(
        b,
        InstKind::Load(Type::Ptr, c, OBJ_PROPS_OFF),
        Type::Ptr,
        None,
    );
    let has = InstKind::ICmp(IPred::Ne, Operand::Value(bag), Operand::ConstPtrNull);
    let cond = Operand::Value(f.append_inst(b, has, Type::Bool, None));
    let (then_blk, else_blk) = (leg, test);
    f.set_term(
        b,
        Terminator::CondBr {
            cond,
            then_blk,
            else_blk,
        },
    );
    f.append_void(
        leg,
        InstKind::Call(crate::ssa::CallTarget::post_settle(FuncId(1)), vec![c]),
    );
    f.set_term(leg, Terminator::Br(test));
    let word = f.append_inst(test, InstKind::Load(Type::I32, c, 4), Type::I32, None);
    let flag = Operand::ConstI32(((torajs_abi::FLAG_BUFFERED as u32) << 16) as i32);
    let bit = InstKind::BinOp(BinOp::And, Operand::Value(word), flag);
    let bit = Operand::Value(f.append_inst(test, bit, Type::I32, None));
    let ne = InstKind::ICmp(IPred::Ne, bit, Operand::ConstI32(0));
    let cond = Operand::Value(f.append_inst(test, ne, Type::Bool, None));
    let (then_blk, else_blk) = (defer, free);
    f.set_term(
        test,
        Terminator::CondBr {
            cond,
            then_blk,
            else_blk,
        },
    );
    let black = Operand::ConstI32(!((torajs_abi::COLOR_MASK as u32) << 16) as i32);
    let w = f.append_inst(
        defer,
        InstKind::BinOp(BinOp::And, Operand::Value(word), black),
        Type::I32,
        None,
    );
    f.append_void(defer, InstKind::Store(Operand::Value(w), c, 4));
    f.set_term(defer, Terminator::Br(after));
    f.append_void(
        free,
        InstKind::Call(crate::ssa::CallTarget::post_settle(FuncId(2)), vec![c]),
    );
    f.set_term(free, Terminator::Br(after));
    f.set_term(after, Terminator::Ret(None));
    m.funcs.push(f);
    let found = sites(&m);
    assert_eq!(found.len(), 2);
    let hooks = DropHooks {
        hooks: Vec::new(),
        tags: (0..2).map(|s| (s, vec![s + 1])).collect(),
        class_sids: Default::default(),
        names: Default::default(),
    };
    let flow = (vec![false; 2], Vec::new(), vec![false; m.funcs.len()]);
    let settled = super::settle(&mut m, &Default::default(), &hooks, flow, (&[], &found));
    assert!(settled.is_ok());
    let main = &m.funcs[3];
    let term = |blk: BlockId| match &main.blocks[blk.0 as usize].term {
        Terminator::CondBr { cond, else_blk, .. } => (*cond, *else_blk),
        _ => unreachable!(),
    };
    let ((bag_cond, bag_else), (flag_cond, _)) = (term(b), term(test));
    (bag_cond, bag_else, free, flag_cond)
}

#[test]
fn only_a_layout_of_scalars_and_strings_is_a_leaf() {
    let m = Module {
        struct_layouts: vec![
            vec![
                (PropKey::from("n"), Type::I64),
                (PropKey::from("s"), Type::Str),
            ],
            vec![(PropKey::from("o"), own())],
            vec![(PropKey::from("a"), Type::Any)],
        ],
        ..Default::default()
    };
    let leaf: Vec<bool> = (0..3).map(|s| leaf_layout(&m, s)).collect();
    assert_eq!(leaf, [true, false, false]);
}

#[test]
fn a_sealed_leaf_shape_settles_both_inline_tests() {
    let no = Operand::ConstBool(false);
    // a leaf the factory stamped: neither a bag nor the buffer
    let (bag, _, _, flag) = leaf_case(0, true, false);
    assert_eq!((bag, flag), (no, no));
    // a field that reaches an object, or a cell no tag names: the
    // buffer-flag test stays
    for (sid, stamped) in [(1, true), (0, false)] {
        let (bag, _, _, flag) = leaf_case(sid, stamped, false);
        assert_eq!(bag, no, "sid {sid} stamped {stamped}");
        assert_ne!(flag, no, "sid {sid} stamped {stamped}");
    }
}

#[test]
fn an_exposed_leaf_shape_skips_the_flag_test_only_without_a_bag() {
    let no = Operand::ConstBool(false);
    let (bag, bag_else, free, flag) = leaf_case(0, true, true);
    assert!(bag != no && flag != no);
    assert_eq!(bag_else, free);
    // a shape that may reach an object keeps the flag test on both sides
    let (_, bag_else, free, _) = leaf_case(1, true, true);
    assert_ne!(bag_else, free);
}
