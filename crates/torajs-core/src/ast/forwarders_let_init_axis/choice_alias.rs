//! The `const` aliases a function-value choice may read through
//! (`const fp: F = inc; c ? fp : g`): a name a function body binds
//! once, by a `const`, holds its initializer's pointer.

use super::FnSigSnapshot;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use std::collections::HashSet;

/// The declarations a `const` alias stands for where a choice reads
/// that alias as an arm (`const a: F = half; c ? a : mk()()`): the join
/// turns the arm into its function's cell, so the forwarder has to
/// exist. Keyed by name across the program; a spare forwarder is never
/// called.
pub(crate) fn choice_alias_targets(ast: &Ast, fn_sigs: &FnSigSnapshot) -> HashSet<String> {
    let leaves = |e: ExprId| crate::ast_closure_param_tag_member::passthrough_leaves(ast, e);
    let mut arms: HashSet<&str> = HashSet::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        let choice = matches!(
            e,
            Expr::Ternary { .. }
                | Expr::Nullish { .. }
                | Expr::BinOp {
                    op: crate::ast::BinOp::LAnd | crate::ast::BinOp::LOr,
                    ..
                }
        );
        if choice {
            for leaf in leaves(ExprId(i as u32)) {
                if let Expr::Ident(n) = ast.get_expr(leaf) {
                    arms.insert(n);
                }
            }
        }
    }
    let mut out = HashSet::new();
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::LetDecl {
            mutable: false,
            name,
            init,
            ..
        } = s
            && arms.contains(name.as_str())
        {
            for leaf in leaves(*init) {
                if let Expr::Ident(f) = ast.get_expr(leaf)
                    && fn_sigs.contains_key(f)
                {
                    out.insert(f.clone());
                }
            }
        }
        crate::ast_closure_param_tag::push_child_stmts(s, &mut stack);
    }
    out
}

/// The initializer of `n` when `body` binds that name exactly once, by
/// a `const`: every read of `n` in the body that reaches a local
/// reaches it, and it never changes. A binding of the name anywhere
/// else in the body (a nested function's, a block's) leaves it open.
pub(crate) fn const_alias_init(body: &[Stmt], n: &str) -> Option<ExprId> {
    let mut stack: Vec<&Stmt> = body.iter().collect();
    let mut found: Option<ExprId> = None;
    let mut binds = 0;
    while let Some(s) = stack.pop() {
        match s {
            Stmt::LetDecl {
                mutable,
                name,
                init,
                ..
            } if name == n => {
                binds += 1;
                found = (!*mutable).then_some(*init);
            }
            Stmt::FnDecl { name, params, .. }
                if name == n || params.iter().any(|p| p.name == n) =>
            {
                binds += 2
            }
            Stmt::ClassDecl { name, .. } if name == n => binds += 2,
            Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. }
                if var_name == n =>
            {
                binds += 2
            }
            Stmt::Try {
                catch_param: Some(c),
                ..
            } if c == n => binds += 2,
            _ => {}
        }
        crate::ast_closure_param_tag::push_child_stmts(s, &mut stack);
    }
    found.filter(|_| binds == 1)
}
