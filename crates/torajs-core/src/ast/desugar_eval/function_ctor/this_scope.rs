//! Whose `this` a dynamic function's parsed text reads. The arena tail
//! the parse appended holds every `Expr::This` of the assembled text at
//! every depth, but only the ones in the synthesized function's OWN
//! scope bind to its thisArg: a nested function declaration, function
//! expression or object-literal method binds its own (§10.2.1.2), while
//! an arrow is transparent (§8.3.4).
//!
//! The judgement is a scope walk, cross-checked against the flat scan:
//! every `this` of the tail must be reached either from the function's
//! own scope or from inside a nested owner. A `this` neither walk
//! reaches (a class member, a parameter default, a node shape the walk
//! does not descend into) counts as the function's own — the
//! conservative side, which keeps the caller's existing handling.

use std::collections::HashSet;

use super::super::super::desugar_async_sm_this::owns_this;
use super::super::super::desugar_with::walk;
use super::super::super::{Ast, Expr, ExprId, Stmt};

/// Whether the synthesized function `decl` (parsed into the arena from
/// `arena_before` on) reads a `this` of its own scope.
pub(super) fn reads_own_this(decl: &Stmt, ast: &Ast, arena_before: usize) -> bool {
    let Stmt::FnDecl { body, .. } = decl else {
        return true;
    };
    let mut seen = Seen::default();
    seen.stmts(body, true, ast);
    if seen.own {
        return true;
    }
    ast.exprs[arena_before..]
        .iter()
        .enumerate()
        .any(|(k, e)| matches!(e, Expr::This) && !seen.nested.contains(&(arena_before + k)))
}

#[derive(Default)]
struct Seen {
    own: bool,
    nested: HashSet<usize>,
}

impl Seen {
    fn stmts(&mut self, stmts: &[Stmt], own: bool, ast: &Ast) {
        for s in stmts {
            self.stmt(s, own, ast);
        }
    }

    fn stmt(&mut self, s: &Stmt, own: bool, ast: &Ast) {
        if let Stmt::FnDecl { body, .. } = s {
            self.stmts(body, false, ast);
            return;
        }
        for e in walk::stmt_exprs(s) {
            self.expr(e, own, ast);
        }
        for c in walk::stmt_children_ref(s) {
            self.stmt(c, own, ast);
        }
    }

    fn expr(&mut self, eid: ExprId, own: bool, ast: &Ast) {
        match ast.get_expr(eid) {
            Expr::This if own => self.own = true,
            Expr::This => {
                self.nested.insert(eid.0 as usize);
            }
            Expr::ArrowFn { body, .. } => {
                let inner = own && !owns_this(ast, eid);
                self.stmts(body, inner, ast);
            }
            _ => {
                for c in walk::expr_children(ast, eid) {
                    self.expr(c, own, ast);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::rewrite_function_ctors;
    use crate::ast::{Ast, Expr, Stmt};
    use crate::lexer::tokenize;
    use crate::parser::parse;

    /// Run the dynamic-function desugar on `src`: whether the call
    /// resolved to a landed declaration, and how many `globalThis`
    /// reads the parse tail holds afterwards.
    fn land(src: &str) -> (bool, usize) {
        let tokens = tokenize(src).expect("tokenize");
        let mut ast: Ast = parse(src, &tokens).expect("parse");
        let before = ast.exprs.len();
        rewrite_function_ctors(&mut ast);
        let landed = ast
            .stmts
            .iter()
            .any(|s| matches!(s, Stmt::FnDecl { name, .. } if name == "__dynfn_0"));
        let globals = ast.exprs[before..]
            .iter()
            .filter(|e| matches!(e, Expr::Ident(n) if n == "globalThis"))
            .count();
        (landed, globals)
    }

    #[test]
    fn nested_function_this_is_not_the_dynamic_functions() {
        assert_eq!(
            land("Function(\"function f(){this.p1=1;};return f\");\n"),
            (true, 0)
        );
        let expr = "Function(\"var k = function(){ return this.w }; return k\");\n";
        assert_eq!(land(expr), (true, 0));
        assert_eq!(
            land("Function(\"return { m() { return this } }\");\n"),
            (true, 0)
        );
    }

    #[test]
    fn own_this_keeps_the_existing_handling() {
        assert_eq!(land("Function(\"return this\");\n"), (true, 1));
        assert_eq!(land("Function(\"return (() => this)()\");\n"), (true, 1));
        assert_eq!(
            land("Function(\"'use strict'; return this\");\n"),
            (true, 0)
        );
        let mixed = "Function(\"function f(){ return this }; return this\");\n";
        assert_eq!(land(mixed), (false, 0));
    }
}
