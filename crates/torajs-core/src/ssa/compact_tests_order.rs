//! Compaction: order, kept names, bound declarations, diagnostics.

use super::*;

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
