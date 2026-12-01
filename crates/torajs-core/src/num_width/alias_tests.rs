use super::*;
use crate::{lexer, parser};

fn cyclic(src: &str) -> HashSet<String> {
    let tokens = lexer::tokenize(src).expect("lex");
    let ast = parser::parse(src, &tokens).expect("parse");
    cyclic_alias_names(&ast)
}

#[test]
fn self_referential_alias_is_cyclic() {
    let c = cyclic("type Item = { v: number; next: Item | null };");
    assert!(c.contains("Item"));
}

#[test]
fn step_alias_is_nominal_but_not_cyclic() {
    let src = "type __step_g = { value: number; done: boolean };";
    let tokens = lexer::tokenize(src).expect("lex");
    let ast = parser::parse(src, &tokens).expect("parse");
    assert!(nominal_alias_names(&ast).contains("__step_g"));
    assert!(cyclic_alias_names(&ast).is_empty());
}

#[test]
fn acyclic_alias_is_not() {
    let c = cyclic("type P = { x: number };\ntype Q = { p: P | null };");
    assert!(c.is_empty());
}

#[test]
fn mutual_recursion_marks_both() {
    let c = cyclic("type A = { x: number; b: B | null };\ntype B = { y: number; a: A | null };");
    assert!(c.contains("A") && c.contains("B"));
}

#[test]
fn array_face_cycle_detected() {
    let c = cyclic("type Tree = { w: number; kids: Tree[] };");
    assert!(c.contains("Tree"));
}

#[test]
fn named_ref_spellings() {
    assert_eq!(named_ref("Item"), Some(("Item", 0)));
    assert_eq!(named_ref("Item | null"), Some(("Item", 0)));
    assert_eq!(named_ref("null | Item"), Some(("Item", 0)));
    assert_eq!(named_ref("Item[]"), Some(("Item", 1)));
    assert_eq!(named_ref("Item[][]"), Some(("Item", 2)));
    // parser normal form for `T | null`
    assert_eq!(named_ref("__null(Item)"), Some(("Item", 0)));
    assert_eq!(named_ref("__undef(Item[])"), Some(("Item", 1)));
    assert_eq!(named_ref("__nullish(Item)[]"), Some(("Item", 1)));
    assert_eq!(named_ref("A | B"), None);
    assert_eq!(named_ref("{ x: Item }"), None);
    assert_eq!(named_ref("__fn(A)->(B)"), None);
    assert_eq!(named_ref("number"), Some(("number", 0)));
}
