use super::super::{SlotKey, WidthTable, analyze};
use crate::ast::{Ast, ExprId, Stmt};
use crate::{lexer, parser};
use std::collections::HashMap;

fn table(src: &str) -> (Ast, WidthTable) {
    let tokens = lexer::tokenize(src).expect("lex");
    let ast = parser::parse(src, &tokens).expect("parse");
    let t = analyze(
        &ast,
        &HashMap::new(),
        &HashMap::new(),
        &HashMap::new(),
        &HashMap::new(),
    );
    (ast, t)
}

/// The initializers of every `let` named `n`, in source order.
fn inits(ast: &Ast, n: &str) -> Vec<ExprId> {
    let mut out = Vec::new();
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::LetDecl { name, init, .. } = s
            && name == n
        {
            out.push(*init);
        }
    });
    out
}

#[test]
fn sibling_blocks_key_apart() {
    let (ast, t) = table(
        "function f(n: number): number {\n  let s: number = 0;\n  { let i: number = 1; s = s + i; }\n  { let i: number = 0.5; s = s + i; }\n  return s;\n}\nconsole.log(f(1));",
    );
    let ids = inits(&ast, "i");
    assert_eq!(ids.len(), 2);
    let k = |id: ExprId| t.decl_key("f", "i", id);
    assert!(matches!(k(ids[0]), SlotKey::Decl(..)));
    assert!(!t.slot_is_f64(&k(ids[0])));
    assert!(t.slot_is_f64(&k(ids[1])));
    // the name's own key joins both declarations
    assert!(t.slot_is_f64(&SlotKey::Local("f".into(), "i".into())));
}

#[test]
fn param_spelling_stays_joined() {
    let (ast, t) = table(
        "function f(i: number): number {\n  let s: number = 0;\n  { let i: number = 1; s = s + i; }\n  { let i: number = 0.5; s = s + i; }\n  return s;\n}\nconsole.log(f(2));",
    );
    for id in inits(&ast, "i") {
        assert!(matches!(t.decl_key("f", "i", id), SlotKey::Local(..)));
    }
}

#[test]
fn lone_declaration_keeps_its_name_key() {
    let (ast, t) = table(
        "function f(): number {\n  let s: number = 0;\n  { let i: number = 0.5; s = s + i; }\n  return s;\n}\nconsole.log(f());",
    );
    let ids = inits(&ast, "i");
    assert!(matches!(t.decl_key("f", "i", ids[0]), SlotKey::Local(..)));
}

#[test]
fn for_of_binding_keeps_the_name_joined() {
    let (ast, t) = table(
        "function f(xs: number[]): number {\n  let s: number = 0;\n  { let v: number = 1; s = s + v; }\n  { let v: number = 0.5; s = s + v; }\n  for (const v of xs) s = s + v;\n  return s;\n}\nconsole.log(f([1]));",
    );
    for id in inits(&ast, "v") {
        assert!(matches!(t.decl_key("f", "v", id), SlotKey::Local(..)));
    }
}

#[test]
fn default_before_a_case_binds_for_the_later_clause() {
    let (ast, t) = table(
        "function f(k: number): number {\n  let s: number = 0;\n  { let i: number = 3; s = s + i; }\n  switch (k) {\n    default:\n      let i: number = 2;\n    case 1:\n      i = i + 0.5;\n      s = s + i;\n  }\n  return s;\n}\nconsole.log(f(0));",
    );
    let ids = inits(&ast, "i");
    assert_eq!(ids.len(), 2);
    assert!(!t.slot_is_f64(&t.decl_key("f", "i", ids[0])));
    // the case after the default writes the default's binding
    assert!(t.slot_is_f64(&t.decl_key("f", "i", ids[1])));
}
