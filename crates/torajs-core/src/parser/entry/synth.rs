//! Helper source the compiler writes, parsed into the program's arena.
//!
//! Every span a parse records indexes the text it parsed, and every
//! span consumer slices `Ast::fn_text`: the entry's text, with each
//! imported module's appended. A helper's text is neither, so its
//! spans would cut real program text — an annotation range inside a
//! module function's span erases those bytes from its toString, an
//! expression or declaration span slices someone else's characters.
//! What the helper parse records is therefore dropped or reset to the
//! `(0, 0)` "no user source" sentinel, and the helper's functions
//! answer the native form. A builtin name the helper reads is the
//! realm's (`Ast::synth_global_refs`), never a program binding of it.

use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::globals_table::is_shadowable_global;
use crate::lexer::Span;

/// Parse `src` into `ast`'s arena and answer its statements, taken off
/// the end of `ast.stmts`; on an error nothing the parse appended
/// stays behind.
pub(crate) fn parse_synth_source(ast: &mut Ast, src: &str) -> Result<Vec<Stmt>, String> {
    let tokens = crate::lexer::tokenize(src)?;
    let stmt_base = ast.stmts.len();
    let expr_base = ast.exprs.len();
    let type_ann_base = ast.type_ann_spans.len();
    let strict_base = ast.strict_code_spans.len();
    let parsed = crate::parser::parse_into(src, &tokens, ast);
    ast.type_ann_spans.truncate(type_ann_base);
    ast.strict_code_spans.truncate(strict_base);
    for sp in &mut ast.expr_spans[expr_base..] {
        *sp = Span { start: 0, end: 0 };
    }
    let mut stmts = ast.stmts.split_off(stmt_base);
    parsed?;
    for s in &mut stmts {
        crate::modules::splice::clear_injected_spans(s);
    }
    // the helper's builtin names are the realm's intrinsics, wherever
    // it lands and whatever the program binds those names to
    for i in expr_base..ast.exprs.len() {
        if let Expr::Ident(n) | Expr::New { class_name: n, .. } = &ast.exprs[i]
            && is_shadowable_global(n)
        {
            ast.synth_global_refs.insert(ExprId(i as u32));
        }
    }
    Ok(stmts)
}

/// [`parse_synth_source`] for a helper that must be declared before
/// any statement of the program runs or names it.
pub(crate) fn prepend_synth_source(ast: &mut Ast, src: &str) -> Result<(), String> {
    let stmts = parse_synth_source(ast, src)?;
    ast.stmts.splice(0..0, stmts);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER: &str =
        "function user(a: number, b: number): number {\n  return a * b + a - b;\n}\n";
    const HELPER: &str = "\nfunction __h(x: any, y: any): any {\n  return x;\n}\nclass __K {\n  m(z: any): any {\n    return z;\n  }\n}\n";

    fn user_ast() -> Ast {
        let tokens = crate::lexer::tokenize(USER).unwrap();
        let mut ast = crate::parser::parse(USER, &tokens).unwrap();
        ast.source = USER.to_string();
        ast
    }

    #[test]
    fn helper_spans_leave_the_program_text_alone() {
        let mut ast = user_ast();
        let Stmt::FnDecl { span: user, .. } = ast.stmts[0] else {
            unreachable!()
        };
        let before = ast.fn_source(user);
        let types = ast.type_ann_spans.len();
        let strict = ast.strict_code_spans.len();
        let exprs = ast.exprs.len();
        prepend_synth_source(&mut ast, HELPER).unwrap();
        assert_eq!(ast.type_ann_spans.len(), types);
        assert_eq!(ast.strict_code_spans.len(), strict);
        let zero = Span { start: 0, end: 0 };
        assert!(ast.expr_spans[exprs..].iter().all(|s| *s == zero));
        let Stmt::FnDecl { name, span, .. } = &ast.stmts[0] else {
            unreachable!()
        };
        assert_eq!((name.as_str(), *span), ("__h", zero));
        assert_eq!(ast.fn_source(user), before);
        assert_eq!(before, "function user(a, b) {\n  return a * b + a - b;\n}");
    }

    #[test]
    fn a_failed_helper_parse_leaves_nothing_behind() {
        let mut ast = user_ast();
        let (stmts, types) = (ast.stmts.len(), ast.type_ann_spans.len());
        assert!(parse_synth_source(&mut ast, "function __bad(x: any) {").is_err());
        assert_eq!((ast.stmts.len(), ast.type_ann_spans.len()), (stmts, types));
    }
}
