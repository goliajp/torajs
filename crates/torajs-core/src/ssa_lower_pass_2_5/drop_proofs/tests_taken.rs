//! The buffer call of a leaf layout's shared release: dropped where the
//! module proves the buffer would refuse every cell it can be handed.

use super::inline::sites;
use crate::ast::PropKey;
use crate::ssa::{FuncId, Function, InstKind, Module, Operand, StructId, Terminator, Type};
use crate::ssa_lower::OBJ_CLASS_TAG_OFF;
use crate::ssa_lower_emit_drop_value::class_drop_fill::DropHooks;

/// Layout 0 `{s: string}` (a leaf), layout 1 `{o: layout 1}`. `main`
/// allocates a cell of `sid` (stamped with tag `sid + 1` when
/// `stamped`), boxes it into `any` when `boxed`, and hands it to the
/// buffer from a block of its own; with `widened` a cell of layout 1
/// may sit in a slot of layout 0. Settles the module; answers whether
/// the buffer call is still there.
fn buffer_call_kept(sid: u32, stamped: bool, boxed: bool, widened: bool) -> bool {
    let mut m = Module {
        struct_layouts: vec![
            vec![(PropKey::from("s"), Type::Str)],
            vec![(PropKey::from("o"), Type::Obj(StructId(1)))],
        ],
        ..Default::default()
    };
    for (name, param) in [
        ("__torajs_obj_alloc", Type::I64),
        ("__torajs_cycle_buffer", Type::Ptr),
    ] {
        let mut f = Function::new(name, Type::Void);
        f.add_param(param, "p");
        m.funcs.push(f);
    }
    let ty = Type::Obj(StructId(sid));
    let mut f = Function::new("main", Type::Void);
    let b = f.add_block();
    let [leg, after] = [(); 2].map(|_| f.add_block());
    let size = vec![Operand::ConstI64(32)];
    let c = Operand::Value(f.append_inst(
        b,
        InstKind::call(crate::ssa::CallTarget::post_settle(FuncId(0)), size),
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
    f.set_term(b, Terminator::Br(leg));
    f.append_void(
        leg,
        InstKind::call(crate::ssa::CallTarget::post_settle(FuncId(1)), vec![c]),
    );
    f.set_term(leg, Terminator::Br(after));
    f.set_term(after, Terminator::Ret(None));
    m.funcs.push(f);
    let found = sites(&m);
    assert_eq!(found.len(), usize::from(sid == 0));
    let hooks = DropHooks {
        hooks: Vec::new(),
        tags: (0..2).map(|s| (s, vec![s + 1])).collect(),
        class_sids: Default::default(),
        names: Default::default(),
    };
    let widens = if widened {
        vec![(StructId(1), StructId(0))]
    } else {
        Vec::new()
    };
    let flow = (vec![false; 2], widens, vec![false; m.funcs.len()]);
    let settled = super::settle(&mut m, &Default::default(), &hooks, flow, (&[], &found));
    assert!(settled.is_ok());
    !m.funcs[2].blocks[leg.0 as usize].insts.is_empty()
}

#[test]
fn a_sealed_leaf_drops_its_buffer_call() {
    assert!(!buffer_call_kept(0, true, false, false));
}

#[test]
fn the_buffer_call_stays_without_the_proof() {
    // a cell that reached the runtime may carry a bag; an allocation
    // that writes no tag of the sid leaves its cells unproven; a slot
    // of a leaf may hold a wider cell whose field reaches an object; a
    // field that reaches an object is no leaf
    for (sid, stamped, boxed, widened) in [
        (0, true, true, false),
        (0, false, false, false),
        (0, true, false, true),
        (1, true, false, false),
    ] {
        assert!(
            buffer_call_kept(sid, stamped, boxed, widened),
            "sid {sid} stamped {stamped} boxed {boxed} widened {widened}"
        );
    }
}
