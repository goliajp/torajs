use super::*;
use crate::ssa::{
    ClassLayoutMeta, FnNameEntry, Function, MethodMetaSpec, PinFact, SigId, StringId, StructId,
    SuspendFn, SuspendRuntime, Terminator, Type, VtableGlobal,
};

fn body(name: &str, insts: Vec<InstKind>) -> Function {
    let mut f = Function::new(name, Type::Void);
    let b = f.add_block();
    for k in insts {
        f.append_inst(b, k, Type::Ptr, None);
    }
    f.set_term(b, Terminator::Ret(None));
    f
}

fn decl(name: &str) -> Function {
    Function::new(name, Type::Void)
}

fn module(funcs: Vec<Function>) -> Module {
    Module {
        funcs,
        ..Module::default()
    }
}

fn call(i: u32) -> InstKind {
    InstKind::Call(FuncId(i), Vec::new())
}

/// [`compact_declarations`], answering the removed names.
fn compact(m: &mut Module, keep: &[&str]) -> Vec<String> {
    let mut removed = Vec::new();
    let n = compact_declarations(m, keep, |f| removed.push(f.name.into()));
    assert_eq!(n, removed.len());
    removed
}

fn names(m: &Module) -> Vec<&str> {
    m.funcs.iter().map(|f| f.name.as_str()).collect()
}

fn insts(m: &Module, f: usize) -> Vec<InstKind> {
    m.funcs[f].blocks[0]
        .insts
        .iter()
        .map(|i| i.kind.clone())
        .collect()
}

#[test]
fn an_unnamed_declaration_goes_and_a_call_follows_its_callee() {
    let mut m = module(vec![
        decl("__torajs_unused"),
        decl("__torajs_used"),
        body("main", vec![call(1)]),
    ]);
    let removed = compact(&mut m, &[]);
    assert_eq!(removed, ["__torajs_unused"]);
    assert_eq!(names(&m), ["__torajs_used", "main"]);
    assert_eq!(insts(&m, 1), [call(0)]);
}

#[test]
fn addresses_and_aliases_are_renumbered() {
    let mut m = module(vec![
        decl("gone0"),
        decl("taken"),
        decl("gone1"),
        decl("boxed"),
        decl("aliased"),
        decl("named"),
        body(
            "main",
            vec![
                InstKind::FnAddr(FuncId(1)),
                InstKind::BoxedEntryAddr(FuncId(3)),
                InstKind::GlobalRef("__torajs_boxed_4".into()),
                InstKind::GlobalRef("named".into()),
                // not the link's spelling of index 1: not an alias
                InstKind::GlobalRef("__torajs_fn_01".into()),
            ],
        ),
    ]);
    let removed = compact(&mut m, &[]);
    assert_eq!(removed, ["gone0", "gone1"]);
    assert_eq!(names(&m), ["taken", "boxed", "aliased", "named", "main"]);
    assert_eq!(
        insts(&m, 4),
        [
            InstKind::FnAddr(FuncId(0)),
            InstKind::BoxedEntryAddr(FuncId(1)),
            InstKind::GlobalRef("__torajs_boxed_2".into()),
            InstKind::GlobalRef("named".into()),
            InstKind::GlobalRef("__torajs_fn_01".into()),
        ]
    );
}

#[test]
fn every_side_table_keeps_its_function_and_follows_it() {
    // one dropped declaration ahead of each held id
    let held = [
        "drop_fn",
        "kept",
        "hold",
        "fn_name",
        "slot",
        "wrapper",
        "resume",
        "drop",
        "trace",
        "links",
        "await_p",
        "await_d",
        "ret",
        "throw",
        "alloc",
        "free",
        "adapter",
        "twin",
        "cluster",
        "entry",
        "quiet",
        "inner",
        "pin_entry",
        "pin_body",
        "scalar",
    ];
    let mut funcs = Vec::new();
    for h in held {
        funcs.push(decl(&format!("gone_{h}")));
        funcs.push(decl(h));
    }
    let mut m = module(funcs);
    let id = |h: &str| FuncId(2 * held.iter().position(|x| *x == h).unwrap() as u32 + 1);
    m.class_drop_fns.push(id("drop_fn"));
    m.kept_fns.push(id("kept"));
    m.call_holds.push((id("hold"), Vec::new()));
    m.fn_name_globals.push(FnNameEntry {
        fn_id: id("fn_name"),
        name: crate::ast::PropKey::from("f"),
        name_sid: StringId(0),
        arity: 0,
        src_sid: None,
        src_len: 0,
    });
    m.vtable_globals.push(VtableGlobal {
        class_name: "C".into(),
        fn_ids: vec![None, Some(id("slot"))],
    });
    m.suspend_fns.push(SuspendFn {
        wrapper: id("wrapper"),
        resume: id("resume"),
        drop: id("drop"),
        trace: id("trace"),
        traced_params: Vec::new(),
        desc_sym: "d".into(),
        size_placeholder: 0,
        nparams: 0,
        ret_repr: 0,
    });
    m.suspend_runtime = Some(SuspendRuntime {
        trace_links: id("links"),
        visit_sig: SigId(0),
        await_promise: id("await_p"),
        await_direct: id("await_d"),
        ret: id("ret"),
        throw: id("throw"),
        obj_alloc: id("alloc"),
        obj_drop_sized: id("free"),
    });
    m.class_layouts.push(ClassLayoutMeta {
        class_name: "C".into(),
        shown: None,
        child_offsets: Vec::new(),
        field_metadata: Vec::new(),
        is_named: true,
        is_generic: false,
        methods: vec![MethodMetaSpec {
            name: crate::ast::PropKey::from("m"),
            adapter_fid: id("adapter"),
            this_free: false,
            twin_adapter_fid: Some(id("twin")),
            twin_primary: false,
            declared_here: true,
            touches_private: false,
        }],
    });
    m.pins.push(PinFact {
        sid: StructId(0),
        field_off: 0,
        arr: crate::ssa::ArrId(0),
        cluster: vec![id("cluster")],
        entries: vec![id("entry")],
        direct_only: true,
        quiet: vec![id("quiet")],
        scalars: Vec::new(),
    });
    m.pin_regs.inner.push(id("inner"));
    m.pin_regs
        .entries
        .push((id("pin_entry"), id("pin_body"), 8));
    m.pin_regs.scalars.push((id("scalar"), 1));

    let removed = compact(&mut m, &[]);
    assert_eq!(removed.len(), held.len());
    assert!(removed.iter().all(|n| n.starts_with("gone_")));
    assert_eq!(names(&m), held);
    let now = |h: &str| FuncId(held.iter().position(|x| *x == h).unwrap() as u32);
    assert_eq!(m.class_drop_fns, [now("drop_fn")]);
    assert_eq!(m.kept_fns, [now("kept")]);
    assert_eq!(m.call_holds[0].0, now("hold"));
    assert_eq!(m.fn_name_globals[0].fn_id, now("fn_name"));
    assert_eq!(m.vtable_globals[0].fn_ids, [None, Some(now("slot"))]);
    let s = &m.suspend_fns[0];
    assert_eq!(
        [s.wrapper, s.resume, s.drop, s.trace],
        ["wrapper", "resume", "drop", "trace"].map(now)
    );
    let r = m.suspend_runtime.unwrap();
    assert_eq!(
        [
            r.trace_links,
            r.await_promise,
            r.await_direct,
            r.ret,
            r.throw,
            r.obj_alloc,
            r.obj_drop_sized
        ],
        [
            "links", "await_p", "await_d", "ret", "throw", "alloc", "free"
        ]
        .map(now)
    );
    let meth = &m.class_layouts[0].methods[0];
    assert_eq!(
        (meth.adapter_fid, meth.twin_adapter_fid),
        (now("adapter"), Some(now("twin")))
    );
    let p = &m.pins[0];
    assert_eq!(
        (&p.cluster[..], &p.entries[..], &p.quiet[..]),
        (
            &[now("cluster")][..],
            &[now("entry")][..],
            &[now("quiet")][..]
        )
    );
    assert_eq!(m.pin_regs.inner, [now("inner")]);
    assert_eq!(m.pin_regs.entries, [(now("pin_entry"), now("pin_body"), 8)]);
    assert_eq!(m.pin_regs.scalars, [(now("scalar"), 1)]);
}

#[test]
fn a_kept_name_stays_unnamed() {
    let mut m = module(vec![
        decl("__torajs_str_concat"),
        decl("__torajs_other"),
        decl("__torajs_obj_alloc"),
        body("main", Vec::new()),
    ]);
    let removed = compact(&mut m, &["__torajs_obj_alloc", "__torajs_str_concat"]);
    assert_eq!(removed, ["__torajs_other"]);
    assert_eq!(
        names(&m),
        ["__torajs_str_concat", "__torajs_obj_alloc", "main"]
    );
}

#[test]
fn nothing_to_drop_leaves_the_module_as_it_was() {
    let mut m = module(vec![
        decl("callee"),
        body("main", vec![call(0), InstKind::FnAddr(FuncId(2))]),
        body("uncalled", Vec::new()),
    ]);
    m.kept_fns.push(FuncId(2));
    let before = format!("{m:?}");
    assert!(compact(&mut m, &[]).is_empty());
    assert_eq!(format!("{m:?}"), before);
}

#[test]
fn bodies_stay_in_order_whether_named_or_not() {
    let mut m = module(vec![
        body("a", Vec::new()),
        decl("x"),
        body("b", vec![call(0)]),
        decl("y"),
        body("main", vec![call(2)]),
    ]);
    compact(&mut m, &[]);
    assert_eq!(names(&m), ["a", "b", "main"]);
    assert_eq!(insts(&m, 1), [call(0)]);
    assert_eq!(insts(&m, 2), [call(1)]);
}

#[test]
fn a_bound_declaration_and_its_body_are_renumbered() {
    let mut m = module(vec![
        decl("gone"),
        decl("__vd_C__m"),
        body("__cm_C__m", Vec::new()),
        body("main", vec![call(1)]),
    ]);
    m.vd_binds.push((FuncId(1), FuncId(2)));
    assert_eq!(compact(&mut m, &[]), ["gone"]);
    assert_eq!(m.vd_binds, [(FuncId(0), FuncId(1))]);
    assert_eq!(insts(&m, 2), [call(0)]);
}

#[test]
fn diagnostics_answer_the_removed_names() {
    let mut m = module(vec![decl("__torajs_gone"), body("main", Vec::new())]);
    set_diag(true);
    compact(&mut m, &[]);
    let seen = (was_removed("__torajs_gone"), was_removed("main"));
    set_diag(false);
    assert_eq!(seen, (true, false));
    assert!(!was_removed("__torajs_gone"));
}
