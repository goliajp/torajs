use super::let_init_choice_wraps;
use crate::ast::{Ast, Stmt};

fn ast_of(src: &str) -> Ast {
    let tokens = crate::lexer::tokenize(src).expect("lexes");
    let mut ast = crate::parser::parse(src, &tokens).expect("parses");
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    ast
}

/// The wrap of the binding `f`: its leaves' targets and the rest flag.
fn wrap(src: &str) -> Option<(Vec<String>, bool)> {
    let ast = ast_of(src);
    let (fn_sigs, _, _) = crate::ast::forwarders_object::snapshot_fn_sigs(&ast);
    let refs = crate::ast_refs::toplevel_binding_refs(&ast);
    let s = (ast.stmts.iter())
        .find(|s| matches!(s, Stmt::LetDecl { name, .. } if name == "f"))
        .expect("binds f");
    let w = let_init_choice_wraps(&ast, s, &refs, &fn_sigs)?;
    assert_eq!(w.binding, "f");
    Some((w.leaves.into_iter().map(|(_, t)| t).collect(), w.is_rest))
}

const DECLS: &str = "function fa(x: number): number { return x; }\n\
                     function fb(x: number): number { return x + 1; }\n\
                     function fs(x: string): number { return 1; }\n\
                     function f2(x: number, y: number): number { return x; }\n\
                     function ra(...xs: number[]): number { return 1; }\n\
                     function rb(...xs: number[]): number { return 2; }\n\
                     const c = process.argv.length < 99;\n";

fn src(bind: &str, read: &str) -> String {
    format!("{DECLS}{bind}\n{read}\n")
}

const READ: &str = "function rd() { return f(1); }";

#[test]
fn a_choice_of_like_declarations_read_from_a_body_wraps_each() {
    let got = wrap(&src("const f = c ? fa : fb;", READ));
    assert_eq!(got, Some((vec!["fa".into(), "fb".into()], false)));
}

#[test]
fn a_nested_choice_and_a_comma_wrap_their_leaves() {
    let got = wrap(&src("const f = c ? fa : c ? fb : fa;", READ)).expect("wraps");
    assert_eq!(got.0.len(), 3);
    assert_eq!(
        wrap(&src("const f = (0, fa);", READ)),
        Some((vec!["fa".into()], false))
    );
}

#[test]
fn a_mutable_binding_wraps_too() {
    assert!(wrap(&src("let f = c ? fa : fb;", READ)).is_some());
}

#[test]
fn a_binding_no_body_reads_stays() {
    assert_eq!(
        wrap(&src("const f = c ? fa : fb;", "console.log(f(1));")),
        None
    );
}

#[test]
fn a_binding_read_through_an_alias_wraps() {
    let read = "const g = f;\nfunction rd() { return g(1); }";
    assert!(wrap(&src("const f = c ? fa : fb;", read)).is_some());
}

#[test]
fn var_stays() {
    assert_eq!(wrap(&src("var f = c ? fa : fb;", READ)), None);
}

#[test]
fn written_signatures_that_differ_stay() {
    assert_eq!(wrap(&src("const f = c ? fa : fs;", READ)), None);
    assert_eq!(wrap(&src("const f = c ? fa : f2;", READ)), None);
    assert_eq!(wrap(&src("const f = c ? fa : ra;", READ)), None);
}

#[test]
fn a_leaf_that_is_no_function_stays() {
    assert_eq!(wrap(&src("const f = c ? fa : 1;", READ)), None);
    assert_eq!(wrap(&src("const f = c ? fa : fa || fb;", READ)), None);
}

#[test]
fn a_choice_without_a_declaration_leaf_has_nothing_to_wrap() {
    let bind = "const f = c ? (x: number): number => x : (x: number): number => x;";
    assert_eq!(wrap(&src(bind, READ)), None);
}

#[test]
fn a_declaration_beside_a_like_closure_or_binding_wraps() {
    let bind = "const f = c ? fa : (x: number): number => x;";
    assert_eq!(wrap(&src(bind, READ)), Some((vec!["fa".into()], false)));
    let bind = "const a = (x: number): number => x;\nconst f = c ? fa : a;";
    assert_eq!(wrap(&src(bind, READ)), Some((vec!["fa".into()], false)));
    let bind = "const a = (s: string): number => 1;\nconst f = c ? fa : (s: string): number => 1;";
    assert_eq!(wrap(&src(bind, READ)), None);
}

#[test]
fn rest_declarations_wrap_as_variadic() {
    let got = wrap(&src("const f = c ? ra : rb;", READ));
    assert_eq!(got, Some((vec!["ra".into(), "rb".into()], true)));
}

#[test]
fn an_annotation_the_declarations_spell_wraps() {
    let bind = "const f: (x: number) => number = c ? fa : fb;";
    assert!(wrap(&src(bind, READ)).is_some());
}

#[test]
fn an_annotation_the_declarations_do_not_spell_stays() {
    let bind = "const f: (x: string) => number = c ? fa : fb;";
    assert_eq!(wrap(&src(bind, READ)), None);
    let bind = "const f: (...xs: number[]) => number = c ? ra : rb;";
    assert_eq!(wrap(&src(bind, READ)), None);
    let bind = "const f: number = c ? 1 : 2;";
    assert_eq!(wrap(&src(bind, READ)), None);
}
