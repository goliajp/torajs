use super::super::{SlotKey, analyze};
use crate::ast::{Ast, Expr, ExprId};
use crate::{lexer, parser};
use std::collections::HashMap;

/// Whether the product of every call to `.method(..)` in `src` reaches
/// an `any` slot, in source order.
fn product_escapes(src: &str, method: &str) -> Vec<bool> {
    let tokens = lexer::tokenize(src).expect("lex");
    let mut ast = parser::parse(src, &tokens).expect("parse");
    crate::ast::lift_arrow_fns(&mut ast);
    let (_, types) = crate::check::check_with_types(&ast).expect("check");
    let t = analyze(
        &ast,
        &HashMap::new(),
        &HashMap::new(),
        &types,
        &HashMap::new(),
    );
    calls_to(&ast, method)
        .into_iter()
        .map(|eid| t.slot_escapes_any(&SlotKey::Anon(eid.0)))
        .collect()
}

fn calls_to(ast: &Ast, method: &str) -> Vec<ExprId> {
    (0..ast.exprs.len() as u32)
        .map(ExprId)
        .filter(|&eid| match ast.get_expr(eid) {
            Expr::Call { callee, .. } => {
                matches!(ast.get_expr(*callee), Expr::Member { name, .. } if name == method)
            }
            _ => false,
        })
        .collect()
}

#[test]
fn split_product_joins_its_holder() {
    let src = "const s: string = \"a,b\";\nconst n: string[] = s.split(\",\");\nconst u: any = n;\nconsole.log(u);";
    assert_eq!(product_escapes(src, "split"), vec![true]);
}

#[test]
fn split_product_stays_narrow_without_an_any_holder() {
    let src = "const s: string = \"a,b\";\nconst n: string[] = s.split(\",\");\nconsole.log(n[0]);";
    assert_eq!(product_escapes(src, "split"), vec![false]);
}

#[test]
fn object_keys_and_values_products_join_their_holders() {
    let src = "const o = { a: 1, b: 2 };\nconst k: string[] = Object.keys(o);\nconst v: number[] = Object.values(o);\nconst u: any = k;\nconst w: any = v;\nconsole.log(u, w);";
    assert_eq!(product_escapes(src, "keys"), vec![true]);
    assert_eq!(product_escapes(src, "values"), vec![true]);
}

#[test]
fn map_product_joins_its_holder() {
    let src = "const b: number[] = [1, 2];\nconst n: number[] = b.map((x: number): number => x * 2);\nconst u: any = n;\nconsole.log(u);";
    assert_eq!(product_escapes(src, "map"), vec![true]);
}

#[test]
fn regexp_separator_split_is_no_fresh_product() {
    let src = "const s: string = \"a1b\";\nconst n: string[] = s.split(/\\d/);\nconst u: any = n;\nconsole.log(u);";
    assert_eq!(product_escapes(src, "split"), vec![false]);
}

#[test]
fn split_on_a_string_literal_joins_its_holder() {
    let src = "function main() {\n  const n: string[] = \"a,b\".split(\",\");\n  const u: any = n;\n  console.log(u);\n}\nmain();";
    assert_eq!(product_escapes(src, "split"), vec![true]);
}

/// Whether each named parameter's class is f64, in the order given.
fn params_f64(src: &str, params: &[(&str, &str)]) -> Vec<bool> {
    let tokens = lexer::tokenize(src).expect("lex");
    let mut ast = parser::parse(src, &tokens).expect("parse");
    crate::ast::lift_arrow_fns(&mut ast);
    let (_, types) = crate::check::check_with_types(&ast).expect("check");
    let t = analyze(
        &ast,
        &HashMap::new(),
        &HashMap::new(),
        &types,
        &HashMap::new(),
    );
    params
        .iter()
        .map(|(f, p)| t.slot_is_f64(&SlotKey::Param((*f).into(), (*p).into())))
        .collect()
}

// The bound read goes through the walk's key for the product, the
// unbound one through the read-only lookup's; both must land in the
// same class.
#[test]
fn object_values_unbound_read_agrees_with_the_bound_one() {
    let src = "const o = { a: 1.5, b: 2.25 };\nfunction bound(x: number) { console.log(x); }\nfunction unbound(x: number) { console.log(x); }\nconst v = Object.values(o);\nbound(v[0]);\nunbound(Object.values(o)[0]);";
    assert_eq!(
        params_f64(src, &[("bound", "x"), ("unbound", "x")]),
        vec![true, true]
    );
}

#[test]
fn object_values_unbound_slice_read_agrees_with_the_bound_one() {
    let src = "const o = { a: 0.1, b: 7 };\nfunction bound(x: number) { console.log(x); }\nfunction unbound(x: number) { console.log(x); }\nconst v = Object.values(o).slice(0);\nbound(v[0]);\nunbound(Object.values(o).slice(0)[0]);";
    assert_eq!(
        params_f64(src, &[("bound", "x"), ("unbound", "x")]),
        vec![true, true]
    );
}
