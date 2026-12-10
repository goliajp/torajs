use super::*;
use crate::ssa::GlobalTarget;
use crate::ssa::{ClassLayoutMeta, Function, MethodMetaSpec, Terminator, Type, VtableGlobal};

/// A function with one block whose instructions are `insts`.
fn body(name: &str, insts: Vec<InstKind>) -> Function {
    let mut f = Function::new(name, Type::Void);
    let b = f.add_block();
    for k in insts {
        f.append_inst(b, k, Type::Ptr, None);
    }
    f.set_term(b, Terminator::Ret(None));
    f
}

fn module(funcs: Vec<Function>) -> Module {
    Module {
        funcs,
        ..Module::default()
    }
}

fn call(i: u32) -> InstKind {
    InstKind::call(crate::ssa::CallTarget::post_settle(FuncId(i)), Vec::new())
}

#[test]
fn an_uncalled_body_goes_and_keeps_its_slot() {
    let mut m = module(vec![
        body("main", vec![call(1)]),
        body("used", Vec::new()),
        body("unused", vec![call(1)]),
    ]);
    let removed = prune_unreachable(&mut m, &[], &[]);
    assert_eq!(removed, vec![FuncId(2)]);
    assert_eq!(m.funcs.len(), 3);
    assert!(m.funcs[2].is_declaration());
    assert!(!m.funcs[1].is_declaration());
}

#[test]
fn address_names_and_aliases_are_edges() {
    let mut m = module(vec![
        body(
            "main",
            vec![
                InstKind::FnAddr(FuncId(1)),
                InstKind::BoxedEntryAddr(FuncId(2)),
                // a data global, whatever body shares its name
                InstKind::GlobalRef(GlobalTarget::Data(crate::ssa::DataId(0))),
                InstKind::GlobalRef(GlobalTarget::FnAddr(FuncId(4))),
                call(5),
            ],
        ),
        body("taken", Vec::new()),
        body("boxed", Vec::new()),
        body("named", Vec::new()),
        body("aliased", Vec::new()),
        // a declaration whose Mach-O symbol a body spells
        Function::new("spelled", Type::Void),
        body("_spelled", Vec::new()),
        body("dead", Vec::new()),
    ]);
    m.data_globals.push(crate::ssa::DataGlobal {
        name: "named".into(),
        ty: Type::I64,
        kind: crate::ssa::DataGlobalKind::Binding,
    });
    let live = reachable(&m, &[], &[]);
    assert_eq!(
        live,
        vec![true, true, true, false, true, false, true, false]
    );
}

#[test]
fn table_roots_survive_and_a_dropped_twin_goes() {
    let mut m = module(vec![
        body(
            "main",
            vec![InstKind::GlobalRef(GlobalTarget::Vtable("C".into()))],
        ),
        body("slot", Vec::new()),
        body("adapter", Vec::new()),
        body("twin", Vec::new()),
        body("kept", Vec::new()),
        body("___torajs_codegen_literal", Vec::new()),
    ]);
    m.vtable_globals.push(VtableGlobal {
        kind: crate::ssa::TableKind::Dispatch,
        class_name: "C".into(),
        fn_ids: vec![Some(FuncId(1)), None],
    });
    m.kept_fns.push(FuncId(4));
    m.class_layouts.push(ClassLayoutMeta {
        class_name: "C".into(),
        shown: None,
        child_offsets: Vec::new(),
        field_metadata: Vec::new(),
        is_named: true,
        is_generic: false,
        methods: vec![MethodMetaSpec {
            name: crate::ast::PropKey::from("m"),
            adapter_fid: FuncId(2),
            this_free: false,
            twin_adapter_fid: Some(FuncId(3)),
            twin_primary: false,
            declared_here: true,
            touches_private: false,
        }],
    });
    let externs = ["___torajs_codegen_literal"];
    assert!(reachable(&m, &[true], &externs).iter().all(|l| *l));
    let removed = prune_unreachable(&mut m, &[false], &externs);
    assert_eq!(removed, vec![FuncId(3)]);
}

#[test]
fn an_unnamed_vtable_roots_nothing_and_goes() {
    let mut m = module(vec![
        body(
            "main",
            vec![InstKind::GlobalRef(GlobalTarget::Vtable("Made".into()))],
        ),
        body("made_slot", Vec::new()),
        body("never_made_slot", Vec::new()),
        body("then_run", Vec::new()),
    ]);
    let table = |name: &str, slot: u32| VtableGlobal {
        kind: crate::ssa::TableKind::Dispatch,
        class_name: name.into(),
        fn_ids: vec![None, Some(FuncId(slot))],
    };
    m.vtable_globals.push(table("Made", 1));
    m.vtable_globals.push(table("NeverMade", 2));
    m.vtable_globals.push(VtableGlobal {
        kind: crate::ssa::TableKind::ThenTwins,
        ..table(crate::ssa::THEN_TWINS_TABLE, 3)
    });
    let removed = prune_unreachable(&mut m, &[], &[]);
    assert_eq!(removed, vec![FuncId(2)]);
    let left: Vec<&str> = (m.vtable_globals.iter())
        .map(|v| v.class_name.as_str())
        .collect();
    assert_eq!(left, vec!["Made", crate::ssa::THEN_TWINS_TABLE]);
}

#[test]
fn a_vtable_named_from_a_slot_body_is_reached_too() {
    let mut m = module(vec![
        body(
            "main",
            vec![InstKind::GlobalRef(GlobalTarget::Vtable("A".into()))],
        ),
        body(
            "a_slot",
            vec![InstKind::GlobalRef(GlobalTarget::Vtable("B".into()))],
        ),
        body("b_slot", Vec::new()),
    ]);
    for (class, slot) in [("A", 1), ("B", 2)] {
        m.vtable_globals.push(VtableGlobal {
            kind: crate::ssa::TableKind::Dispatch,
            class_name: class.into(),
            fn_ids: vec![Some(FuncId(slot))],
        });
    }
    assert!(reachable(&m, &[], &[]).iter().all(|l| *l));
}

#[test]
fn a_bound_declaration_reaches_its_body() {
    let mut m = module(vec![
        body("main", vec![call(1)]),
        Function::new("__vd_C__m", Type::Void),
        body("__cm_C__m", Vec::new()),
        body("__cm_D__m", Vec::new()),
    ]);
    m.vd_binds.push((FuncId(1), FuncId(2)));
    let live = reachable(&m, &[], &[]);
    assert_eq!(live, vec![true, false, true, false]);
}
