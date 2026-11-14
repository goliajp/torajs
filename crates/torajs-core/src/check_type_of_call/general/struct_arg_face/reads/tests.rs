use super::reads_only;
use crate::ast::{Ast, Stmt};
use crate::check::Type;

fn ast_of(src: &str) -> Ast {
    let tokens = crate::lexer::tokenize(src).unwrap();
    crate::parser::parse(src, &tokens).unwrap()
}

/// `reads_only` of `f`'s parameter `o`, read through `{ b: { k: number } }`.
fn reads(src: &str) -> bool {
    let ast = ast_of(src);
    let face = Type::struct_of(vec![(
        "b".into(),
        Type::struct_of(vec![("k".into(), Type::Number)]),
    )]);
    let body = ast
        .stmts
        .iter()
        .find_map(|s| match s {
            Stmt::FnDecl { name, body, .. } if name == "f" => Some(body),
            _ => None,
        })
        .expect("a function f");
    reads_only(&ast, body, "o", &face)
}

#[test]
fn member_reads_are_reads() {
    assert!(reads(
        "function f(o: { b: { k: number } }): number { return o.b.k + 1; }"
    ));
    assert!(reads(
        "function f(o: { b: { k: number } }): boolean { return o.b.k > 0 && o.b.k < 9; }"
    ));
}

#[test]
fn or_of_the_parameter_hands_it_on() {
    assert!(!reads(
        "type B = { b: { k: number } };
         const kept: B[] = [];
         const d: B = { b: { k: 0 } };
         function f(o: B): void { kept.push(o || d); }"
    ));
}

#[test]
fn and_of_the_parameter_returns_it() {
    assert!(!reads(
        "type B = { b: { k: number } };
         function f(o: B): B { return o && o; }"
    ));
}

#[test]
fn or_assign_of_the_parameter_stores_it() {
    assert!(!reads(
        "type B = { b: { k: number } };
         let x: B | undefined = undefined;
         function f(o: B): void { x ||= o; }"
    ));
}

#[test]
fn and_of_a_struct_field_hands_it_on() {
    assert!(!reads(
        "type K = { k: number };
         const kept: K[] = [];
         function f(o: { b: K }): void { kept.push(o.b && o.b); }"
    ));
}
