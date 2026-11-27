use std::collections::HashMap;

use super::ScopedSigs;
use crate::ast::{Ast, Param, Stmt, infer_return_ann, infer_return_ann_seeded};

fn parse(src: &str) -> Ast {
    let tokens = crate::lexer::tokenize(src).expect("lexes");
    crate::parser::parse(src, &tokens).expect("parses")
}

fn decl<'a>(ast: &'a Ast, name: &str) -> (&'a [Param], &'a [Stmt]) {
    ast.stmts
        .iter()
        .find_map(|s| match s {
            Stmt::FnDecl {
                name: n,
                params,
                body,
                ..
            } if n == name => Some((params.as_slice(), body.as_slice())),
            _ => None,
        })
        .expect("declared")
}

/// The top-level `h` publishes `number`, as the main loop does.
fn sigs() -> HashMap<String, String> {
    HashMap::from([("h".to_string(), "number".to_string())])
}

/// The sniffed return of `o` in `src`.
fn ret_of(src: &str) -> Option<String> {
    let ast = parse(src);
    let (params, body) = decl(&ast, "o");
    infer_return_ann(&ast.exprs, body, params, &sigs())
}

fn some(s: &str) -> Option<String> {
    Some(s.to_string())
}

#[test]
fn a_call_of_the_declaration_reads_its_return() {
    assert_eq!(ret_of("function o() { return h(1); }\n"), some("number"));
}

#[test]
fn a_local_of_the_name_answers_its_own_return() {
    let src = "function o() { const h: () => string = k; return h(); }\n";
    assert_eq!(ret_of(src), some("string"));
}

#[test]
fn a_block_local_answers_inside_the_block_only() {
    let inside = "function o() { { const h: () => string = k; return h(); } }\n";
    assert_eq!(ret_of(inside), some("string"));
    let after = "function o() { { const h: () => string = k; } return h(4); }\n";
    assert_eq!(ret_of(after), some("number"));
}

#[test]
fn a_var_in_a_block_answers_for_the_whole_body() {
    let src = "function o(c: boolean) { if (c) { var h: () => string = k; } return h(); }\n";
    assert_eq!(ret_of(src), some("string"));
}

#[test]
fn a_parameter_of_the_name_answers_its_annotation() {
    let src = "function o(h: () => string) { return h(); }\n";
    assert_eq!(ret_of(src), some("string"));
}

#[test]
fn a_binding_the_sniff_cannot_name_is_not_the_declaration() {
    assert_eq!(ret_of("function o() { const h = k; return h(); }\n"), None);
    assert_eq!(ret_of("function o(h) { return h(); }\n"), None);
    for src in [
        "function o() { try { throw 1; } catch (h) { return h(); } }\n",
        "function o(fs: (() => string)[]) { for (const h of fs) { return h(); } return \"n\"; }\n",
    ] {
        assert_eq!(ret_of(src), None, "{src}");
    }
}

/// `__env(g|h)` with `h` typed by `seeds`.
fn capture_ret(seeds: &HashMap<String, String>) -> Option<String> {
    let ast = parse("function o() { return h(); }\n");
    let (_, body) = decl(&ast, "o");
    let params = vec![Param {
        name: "__env".into(),
        type_ann: Some(crate::ast::type_ann::marker::env(&["g".into(), "h".into()])),
        default: None,
        is_rest: false,
    }];
    infer_return_ann_seeded(&ast.exprs, body, &params, seeds, &sigs())
}

#[test]
fn a_capture_answers_off_its_seed_and_nothing_without_one() {
    let seeds = HashMap::from([("h".to_string(), "__fn()->(string)".to_string())]);
    assert_eq!(capture_ret(&seeds), some("string"));
    assert_eq!(capture_ret(&HashMap::new()), None);
}

#[test]
fn an_empty_table_takes_no_binding() {
    let empty = HashMap::new();
    let params = vec![Param {
        name: "h".into(),
        type_ann: Some("__cls()->(string)".into()),
        default: None,
        is_rest: false,
    }];
    let s = ScopedSigs::new(&empty, &params, &HashMap::new());
    assert!(std::ptr::eq(s.view(), &empty));
    assert!(s.shadowed().is_empty());
}

#[test]
fn a_body_binding_no_published_name_borrows_the_table() {
    let ast = parse("function o(k: number) { const n = 1; for (const v of [1]) {} return n; }\n");
    let (params, body) = decl(&ast, "o");
    let base = sigs();
    let mut s = ScopedSigs::new(&base, params, &HashMap::new());
    let mut binds = HashMap::new();
    super::super::let_binds::collect(&ast.exprs, body, &mut binds, &mut s);
    assert!(std::ptr::eq(s.view(), &base));
    assert!(s.shadowed().is_empty());
}

#[test]
fn leaving_a_list_restores_the_outer_view() {
    let base = sigs();
    let mut s = ScopedSigs::new(&base, &[], &HashMap::new());
    let binds = HashMap::from([("h".to_string(), "__fn()->(string)".to_string())]);
    s.enter();
    s.bind("h", &binds);
    assert_eq!(s.view().get("h").map(String::as_str), Some("string"));
    s.leave();
    assert!(std::ptr::eq(s.view(), &base));
    assert!(s.shadowed().contains("h"));
}
