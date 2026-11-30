//! The fields a generator's lifted locals become, as the readers of a
//! unit's class rows and of its lint see them.

use torajs_core::ast::{Ast, PropKey, Stmt};
use torajs_core::{lexer, parser};

use crate::surface::Surface;

const SRC: &str = "export function* g(n: number) {
  const typed: number[] = [n];
  const guessed = \"s\" + n;
  yield typed[0];
  yield guessed;
}
";

fn prelude(src: &str) -> Ast {
    let tokens = lexer::tokenize(src).expect("fixture lexes");
    let mut ast = parser::parse(src, &tokens).expect("fixture parses");
    ast.source = src.to_string();
    ast.warm_newline_cache();
    super::super::run_ast_prelude(&mut ast).expect("prelude");
    ast
}

fn field_ann(ast: &Ast, class: &str, key: &str) -> String {
    torajs_core::ast::toplevel_stmts_flat(ast)
        .into_iter()
        .find_map(|s| match s {
            Stmt::ClassDecl { name, fields, .. } | Stmt::TypeDecl { name, fields, .. }
                if name == class =>
            {
                fields
                    .iter()
                    .find(|(n, _)| *n == *key)
                    .map(|(_, a)| a.clone())
            }
            _ => None,
        })
        .expect("the state class declares the field")
}

#[test]
fn a_lifted_local_keeps_its_slot_type_and_stays_off_the_unannotated_fields() {
    let ast = prelude(SRC);
    let class = "__Gen%g";
    assert_eq!(field_ann(&ast, class, "typed"), "number[]");
    assert_eq!(field_ann(&ast, class, "guessed"), "string");
    let key = |f: &str| (class.to_string(), PropKey::from(f));
    let marks = &ast.field_modifiers;
    assert!(marks.lifted_annotated.contains(&key("typed")));
    assert!(!marks.lifted_annotated.contains(&key("guessed")));
    // the class rows and the lint read the fields the source writes with
    // no type: a state class is none of them
    assert!(!(marks.unannotated.iter()).any(|(c, _)| c == class));
    let surface = Surface::parse(&[SRC]).expect("the source parses");
    assert!(surface.classes().all(|s| !matches!(
        s,
        Stmt::ClassDecl { name, .. } if name.starts_with("__Gen%")
    )));
}
