use std::borrow::Cow;
use std::collections::HashMap;

use super::unshadowed_sigs;
use crate::ast::{Ast, Param, Stmt, infer_return_ann};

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

#[test]
fn a_call_of_the_declaration_reads_its_return() {
    assert_eq!(
        ret_of("function h(x: number): number { return x; }\nfunction o() { return h(1); }\n"),
        Some("number".to_string())
    );
}

#[test]
fn a_local_arrow_of_the_name_is_not_the_declaration() {
    let src = "function h(x: number): number { return x; }\n\
               function o() { const h = () => \"L\"; return h(); }\n";
    assert_eq!(ret_of(src), None);
}

#[test]
fn a_nested_declaration_of_the_name_is_not_the_declaration() {
    let src = "function h(x: number): number { return x; }\n\
               function o() { function h() { return \"N\"; } return h(); }\n";
    assert_eq!(ret_of(src), None);
}

#[test]
fn a_parameter_of_the_name_is_not_the_declaration() {
    let src = "function h(x: number): number { return x; }\n\
               function o(h: () => string) { return h(); }\n";
    assert_eq!(ret_of(src), None);
}

#[test]
fn a_declaration_in_an_inner_block_also_leaves_the_table() {
    let src = "function h(x: number): number { return x; }\n\
               function o(c: boolean) { if (c) { let h = 1; } return h(2); }\n";
    assert_eq!(ret_of(src), None);
}

#[test]
fn a_capture_of_the_name_leaves_the_table() {
    let params = vec![Param {
        name: "__env".into(),
        type_ann: Some(crate::ast::type_ann::marker::env(&["g".into(), "h".into()])),
        default: None,
        is_rest: false,
    }];
    let s = sigs();
    let got = unshadowed_sigs(&[], &params, &s);
    assert!(matches!(got, Cow::Owned(_)));
    assert!(!got.contains_key("h"));
}

#[test]
fn a_body_binding_no_published_name_borrows_the_table() {
    let ast = parse("function o() { const k = 1; for (const v of [1]) {} return k; }\n");
    let (params, body) = decl(&ast, "o");
    let s = sigs();
    assert!(matches!(
        unshadowed_sigs(body, params, &s),
        Cow::Borrowed(_)
    ));
}

#[test]
fn a_catch_and_a_loop_variable_bind_the_name() {
    let s = sigs();
    for src in [
        "function o() { try { return 1; } catch (h) { return 2; } }\n",
        "function o() { for (const h of [1]) {} return 1; }\n",
    ] {
        let ast = parse(src);
        let (params, body) = decl(&ast, "o");
        assert!(
            !unshadowed_sigs(body, params, &s).contains_key("h"),
            "{src}"
        );
    }
}
