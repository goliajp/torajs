//! A closure called through `any` that stores its own fn-typed
//! parameter into an outer binding still takes its twin.

use crate::ast::{Ast, Stmt};

fn mono(src: &str) -> Ast {
    let tokens = crate::lexer::tokenize(src).expect("lex");
    let mut ast = crate::parser::parse(src, &tokens).expect("parse");
    crate::ast::lift_arrow_fns(&mut ast);
    let artifacts = crate::check::check_with_arity(&ast).expect("check");
    artifacts.5.mono_ast
}

fn twins(ast: &Ast) -> usize {
    (ast.stmts.iter())
        .filter(|s| matches!(s, Stmt::FnDecl { name, .. } if name.ends_with("$$anyws")))
        .count()
}

fn ann_of(ast: &Ast, binding: &str) -> Option<String> {
    let mut out = None;
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::LetDecl { name, type_ann, .. } = s
            && name == binding
        {
            out = type_ann.clone();
        }
    });
    out
}

const STORES_PARAM: &str = "function g(e: any): void {}
let keep = g;
const ex = (ok: (t: string) => void, no: (e: any) => void): void => { keep = no; ok(\"y\"); };
const f: any = ex;
f(g, g);
keep(1);
";

#[test]
fn the_binding_is_retyped_and_the_closure_twinned() {
    let ast = mono(STORES_PARAM);
    assert_eq!(ann_of(&ast, "keep").as_deref(), Some("any"));
    assert_eq!(twins(&ast), 1);
}

#[test]
fn a_closure_called_only_typed_keeps_the_binding_typed() {
    let src = STORES_PARAM.replace("const f: any = ex;\nf(g, g);", "ex(g, g);");
    let ast = mono(&src);
    assert_eq!(ann_of(&ast, "keep"), None);
    assert_eq!(twins(&ast), 0);
}
