use crate::ast::{Ast, Expr, ExprId, mark_tdz_reads};
use crate::lexer::tokenize;
use crate::parser::parse;

fn marked(src: &str) -> Ast {
    let tokens = tokenize(src).expect("tokenize");
    let mut ast = parse(src, &tokens).expect("parse");
    mark_tdz_reads(&mut ast);
    ast
}

/// How many bare reads spell `name`.
fn reads(ast: &Ast, name: &str) -> usize {
    ast.exprs
        .iter()
        .filter(|e| matches!(e, Expr::Ident(n) if n == name))
        .count()
}

/// Whether every read spelling `name` carries the dead-zone mark.
fn all_marked(ast: &Ast, name: &str) -> bool {
    ast.exprs
        .iter()
        .enumerate()
        .filter(|(_, e)| matches!(e, Expr::Ident(n) if n == name))
        .all(|(i, _)| ast.tdz_reads.contains(&ExprId(i as u32)))
}

#[test]
fn a_nested_dead_read_stops_reaching_the_outer_function() {
    let ast = marked(
        "function h(x: number): number { return x / 2; }
         function g() { { const r = h(1); const h = () => 2; return r; } }",
    );
    assert_eq!(reads(&ast, "h"), 0);
    assert_eq!(reads(&ast, "h_tdz0"), 1);
    assert!(all_marked(&ast, "h_tdz0"));
    assert_eq!(ast.renamed_binding_display["h_tdz0"], "h");
}

#[test]
fn a_top_level_dead_read_is_respelled_too() {
    let ast = marked("console.log(a); const a = 5; console.log(a);");
    assert_eq!(reads(&ast, "a_tdz0"), 1);
    assert!(all_marked(&ast, "a_tdz0"));
    assert_eq!(reads(&ast, "a"), 1);
}

#[test]
fn write_targets_keep_their_binding() {
    let ast = marked("function g() { a = 1; a++; const b = a + 1; let a = 0; return a + b; }");
    assert_eq!(reads(&ast, "a_tdz0"), 1);
    assert_eq!(reads(&ast, "a"), 3);
}

#[test]
fn every_read_of_one_name_shares_one_spelling() {
    let ast = marked("function g() { const r = [k, k]; const k = 1; return r; }");
    assert_eq!(reads(&ast, "k_tdz0"), 2);
    assert_eq!(ast.renamed_binding_display.len(), 1);
}

#[test]
fn a_spelling_the_program_uses_is_not_taken() {
    let ast =
        marked("const h_tdz0 = 1; function g() { const r = h; const h = 2; return r + h_tdz0; }");
    assert_eq!(reads(&ast, "h_tdz1"), 1);
    assert_eq!(reads(&ast, "h_tdz0"), 1);
}

#[test]
fn a_program_without_dead_reads_is_untouched() {
    let src = "function h(x: number): number { return x; }
               function g() { const h = () => 2; return h(); }
               console.log(g(), h(1));";
    let tokens = tokenize(src).expect("tokenize");
    let parsed = parse(src, &tokens).expect("parse");
    let ast = marked(src);
    assert!(ast.tdz_reads.is_empty());
    assert_eq!(parsed.exprs, ast.exprs);
    assert!(ast.renamed_binding_display.is_empty());
}
