use std::collections::HashMap;

use super::super::preinfer::{closure_sites_and_sigs, env_caps, seeded_binds_for};
use crate::ast::{Ast, Param, Stmt};

/// The program after lifting, its closures pre-inferred against a top
/// level whose `h` and `g` publish `number`; with the further snapshots
/// taken. A call reads a local's return only where the local takes over
/// a published name.
fn preinferred(src: &str) -> (Ast, usize) {
    let tokens = crate::lexer::tokenize(src).expect("lexes");
    let mut ast = crate::parser::parse(src, &tokens).expect("parses");
    crate::ast::lift_arrow_fns(&mut ast);
    let mut sigs = HashMap::from([
        ("h".to_string(), "number".to_string()),
        ("g".to_string(), "number".to_string()),
    ]);
    let Ast {
        stmts,
        exprs,
        objlit_method_exprs,
        fn_expr_exprs,
        closure_argv_fns,
        recompile_requests,
        ..
    } = &mut ast;
    let (_, rounds) = closure_sites_and_sigs(
        stmts,
        exprs.as_slice(),
        &mut sigs,
        objlit_method_exprs,
        fn_expr_exprs,
        closure_argv_fns,
        &HashMap::new(),
        recompile_requests,
    );
    (ast, rounds)
}

/// The return of the lifted closure whose captures are exactly `caps`.
fn ret_capturing(ast: &Ast, caps: &[&str]) -> Option<String> {
    ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name,
            params,
            return_type,
            ..
        } if name.starts_with("__closure_") && env_caps(params).eq(caps.iter().copied()) => {
            return_type.clone()
        }
        _ => None,
    })
}

#[test]
fn a_capture_the_snapshot_misses_leaves_the_seeds() {
    let params = vec![Param {
        name: "__env".into(),
        type_ann: Some(crate::ast::type_ann::marker::env(&["x".into()])),
        default: None,
        is_rest: false,
    }];
    let top = HashMap::from([
        ("x".to_string(), "number".to_string()),
        ("y".to_string(), "number".to_string()),
    ]);
    let (none, no_seeds) = (HashMap::new(), HashMap::new());
    let seeded = seeded_binds_for("__closure_0", &params, (&top, &none, &no_seeds));
    assert!(!seeded.contains_key("x"));
    assert_eq!(seeded.get("y").map(String::as_str), Some("number"));
    let snap = HashMap::from([(
        "__closure_0".to_string(),
        HashMap::from([("x".to_string(), "string".to_string())]),
    )]);
    let seeded = seeded_binds_for("__closure_0", &params, (&top, &snap, &no_seeds));
    assert_eq!(seeded.get("x").map(String::as_str), Some("string"));
}

#[test]
fn every_capture_named_takes_no_further_snapshot() {
    let (ast, rounds) =
        preinferred("function o() { const n = 1; const g = () => n + 1; return g(); }\n");
    assert_eq!(rounds, 0);
    assert_eq!(ret_capturing(&ast, &["n"]).as_deref(), Some("number"));
}

#[test]
fn a_captured_closure_is_named_by_the_second_snapshot() {
    let (ast, rounds) =
        preinferred("function o() { const h = () => \"C\"; const g = () => h(); return g(); }\n");
    assert_eq!(rounds, 1);
    assert_eq!(ret_capturing(&ast, &["h"]).as_deref(), Some("string"));
}

#[test]
fn a_capture_chain_takes_a_round_per_link() {
    let src = "function o() { const h = () => \"C\"; const g = () => h(); \
               const k = () => g(); return k(); }\n";
    let (ast, rounds) = preinferred(src);
    assert_eq!(rounds, 2);
    assert_eq!(ret_capturing(&ast, &["g"]).as_deref(), Some("string"));
}

#[test]
fn another_function_s_parameter_of_the_name_never_types_a_capture() {
    let src = "function a(h: () => number) { return h() + 1; }\n\
               function o() { const h = () => \"C\"; const g = () => h(); return g(); }\n";
    let (ast, _) = preinferred(src);
    assert_eq!(ret_capturing(&ast, &["h"]).as_deref(), Some("string"));
}

#[test]
fn a_capture_no_snapshot_names_stays_any() {
    let src = "function a(x: number) { return x + 1; }\n\
               function o(x) { const g = () => x; return g(); }\n";
    let (ast, _) = preinferred(src);
    assert_eq!(ret_capturing(&ast, &["x"]).as_deref(), Some("any"));
}

/// What calling the function type `ret` answers.
fn called(ret: Option<String>) -> Option<String> {
    ret.as_deref()
        .and_then(crate::ast::type_ann::fnsig::call_ret)
        .map(str::to_string)
}

#[test]
fn a_returned_closure_value_follows_its_capture_past_the_first_round() {
    let src = "function o() { const h = () => \"C\"; const g = () => h(); \
               const k = () => g; return k()(); }\n";
    let (ast, rounds) = preinferred(src);
    assert_eq!(rounds, 2);
    assert_eq!(
        called(ret_capturing(&ast, &["g"])).as_deref(),
        Some("string")
    );
}

#[test]
fn a_closure_no_round_names_keeps_the_rounds_going_without_a_wrong_move() {
    let src = "function o(x) { const h = () => \"C\"; const g = () => h(); \
               const k = () => g; const z = () => x; z(); return k()(); }\n";
    let (ast, rounds) = preinferred(src);
    assert_eq!(rounds, 3);
    assert_eq!(
        called(ret_capturing(&ast, &["g"])).as_deref(),
        Some("string")
    );
    assert_eq!(ret_capturing(&ast, &["x"]).as_deref(), Some("any"));
}
