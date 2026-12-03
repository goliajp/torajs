use super::super::super::{SlotKey, analyze};
use crate::{lexer, parser};
use std::collections::HashMap;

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
    (params.iter())
        .map(|(f, p)| t.slot_is_f64(&SlotKey::Param((*f).into(), (*p).into())))
        .collect()
}

const FNS: &str = "function f(x: number) { console.log(x); }\nfunction g(x: number) { console.log(x); }\nfunction h(v: number, k: number) { console.log(v, k); }\n";

#[test]
fn set_constructor_entries_reach_the_foreach_parameter() {
    let src = format!(
        "{FNS}new Set([3, -0.5]).forEach(f);\nconst s: Set<number> = new Set([3, 4]);\ns.forEach(g);"
    );
    assert_eq!(params_f64(&src, &[("f", "x"), ("g", "x")]), [true, false]);
}

#[test]
fn map_constructor_pairs_keep_keys_and_values_apart() {
    let src =
        format!("{FNS}const m: Map<number, number> = new Map([[1.5, 10], [2, 3]]);\nm.forEach(h);");
    assert_eq!(params_f64(&src, &[("h", "v"), ("h", "k")]), [false, true]);
}

#[test]
fn a_container_argument_hands_over_its_widths() {
    let src = format!(
        "{FNS}const a: Map<number, number> = new Map();\na.set(2, 2.5);\nnew Map(a).forEach(f);\nconst xs: number[] = [3, 4];\nnew Set(xs).forEach(g);"
    );
    assert_eq!(params_f64(&src, &[("f", "x"), ("g", "x")]), [true, false]);
}

#[test]
fn iterator_arguments_are_followed_to_their_source() {
    let src = format!(
        "{FNS}const m: Map<number, number> = new Map([[1, 10], [2, 2.5]]);\nconst n: Map<number, number> = new Map([[1, 10], [2, 3]]);\nnew Set(m.values()).forEach(f);\nnew Set(n.values()).forEach(g);"
    );
    assert_eq!(params_f64(&src, &[("f", "x"), ("g", "x")]), [true, false]);
}

#[test]
fn an_untracked_iterable_widens_the_elements() {
    let src = format!("{FNS}const it: any = [1];\nnew Set(it).forEach(f);\nnew Set().forEach(g);");
    assert_eq!(params_f64(&src, &[("f", "x"), ("g", "x")]), [true, false]);
}
