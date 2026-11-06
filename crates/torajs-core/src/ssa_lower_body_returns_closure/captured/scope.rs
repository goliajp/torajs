//! Where a name read at one point of a function is declared.

use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::stmt_nested_lists::for_each_nested_list;
use crate::ast::{Ast, ExprId, Stmt};

/// The `let` / `const` declarations of `n` in the innermost block of
/// `list` that both encloses `at` and declares `n`; `None` when no
/// such block does.
pub(super) fn lexical_decls<'a>(
    ast: &Ast,
    list: &'a [Stmt],
    at: ExprId,
    n: &str,
) -> Option<Vec<&'a Stmt>> {
    // a `Multi` groups the declarations of one statement in this block
    let lexical = |s: &'a Stmt, out: &mut Vec<&'a Stmt>| {
        let group = match s {
            Stmt::Multi(g) => g.as_slice(),
            _ => std::slice::from_ref(s),
        };
        out.extend(
            group
                .iter()
                .filter(|d| matches!(d, Stmt::LetDecl { name, is_var: false, .. } if name == n)),
        );
    };
    let mut here = Vec::new();
    let mut entered = false;
    for s in list {
        lexical(s, &mut here);
        if entered || matches!(s, Stmt::FnDecl { .. }) || !stmt_contains(ast, s, at) {
            continue;
        }
        entered = true;
        let mut inner = None;
        for_each_nested_list(s, &mut |l| {
            if inner.is_none() && l.iter().any(|t| stmt_contains(ast, t, at)) {
                inner = lexical_decls(ast, l, at, n);
            }
        });
        if inner.is_some() {
            return inner;
        }
        // a `for (let …)` head scopes over the loop's body
        if let Stmt::For { init: Some(i), .. } = s {
            let mut head = Vec::new();
            lexical(i, &mut head);
            if !head.is_empty() {
                return Some(head);
            }
        }
    }
    (!here.is_empty()).then_some(here)
}

pub(super) fn each_expr(ast: &Ast, eid: ExprId, f: &mut dyn FnMut(ExprId)) {
    f(eid);
    visit_expr_children(ast, eid, &mut |c| each_expr(ast, c, f));
}

fn stmt_contains(ast: &Ast, s: &Stmt, at: ExprId) -> bool {
    let mut found = false;
    visit_stmt_exprs(s, &mut |e| {
        if !found {
            each_expr(ast, e, &mut |x| found |= x == at);
        }
    });
    found
}

/// The `var` declarations of `n` anywhere in `body`.
pub(super) fn var_decls<'a>(body: &'a [Stmt], n: &str) -> Vec<&'a Stmt> {
    let mut out = Vec::new();
    for_each_let(body, &mut |s| {
        if matches!(s, Stmt::LetDecl { name, is_var: true, .. } if name == n) {
            out.push(s);
        }
    });
    out
}

/// Every statement of `body`, nested blocks included, outside nested functions.
pub(super) fn for_each_let<'a>(body: &'a [Stmt], f: &mut dyn FnMut(&'a Stmt)) {
    for s in body {
        if matches!(s, Stmt::FnDecl { .. }) {
            continue;
        }
        f(s);
        for_each_nested_list(s, &mut |inner| for_each_let(inner, f));
    }
}
