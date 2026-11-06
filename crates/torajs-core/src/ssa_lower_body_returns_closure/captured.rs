//! A lifted closure returning one of its captures (`const h = () => f`).
//!
//! The lifted body has no declaration of the captured name, so the
//! body-local predicates cannot see what the slot holds. The binding
//! lives in the scope that creates the closure, and its repr there
//! decides: a slot holding a cell (a closure literal, `null` /
//! `undefined` or no initializer, an `any` box, or a copy of one of
//! those) hands the cell back, which a fn-sig return would
//! `call_indirect` as a code address and leave without a boxed adapter.

use std::collections::HashSet;

use super::stmt_returns_closure;
use crate::ast::{Ast, Expr, Param, Stmt};
use crate::ssa_lower_closure_captures::{ClosureScan, collect_closure_captures_in_stmt};

/// Does the lifted closure `name` return a capture whose binding, in
/// the scope creating the closure, holds the cell repr of a callable?
pub(crate) fn body_returns_cell_capture(
    ast: &Ast,
    name: &str,
    params: &[Param],
    body: &[Stmt],
) -> bool {
    if !params.first().is_some_and(|p| p.name == "__env") {
        return false;
    }
    let mut seen = HashSet::new();
    let cells = cell_captures(ast, name, params, body, &mut seen);
    !cells.is_empty() && body.iter().any(|s| stmt_returns_closure(ast, s, &cells))
}

/// The captures of the lifted closure `name` (minus the names its own
/// body binds) whose binding in the creating scope holds a cell.
fn cell_captures(
    ast: &Ast,
    name: &str,
    params: &[Param],
    body: &[Stmt],
    seen: &mut HashSet<String>,
) -> HashSet<String> {
    if !seen.insert(name.to_string()) {
        return HashSet::new();
    }
    let Some(captures) = ast.exprs.iter().find_map(|e| match e {
        Expr::Closure { fn_name, captures } if fn_name == name => Some(captures),
        _ => None,
    }) else {
        return HashSet::new();
    };
    let mut own: HashSet<&str> = params.iter().map(|p| p.name.as_str()).collect();
    collect_lets(body, &mut |s| {
        if let Stmt::LetDecl { name, .. } = s {
            own.insert(name.as_str());
        }
    });
    let free: Vec<&String> = captures
        .iter()
        .filter(|c| !own.contains(c.as_str()))
        .collect();
    if free.is_empty() {
        return HashSet::new();
    }
    let scope = creating_scope(ast, name);
    free.into_iter()
        .filter(|c| binds_cell(ast, scope, c, seen, &mut HashSet::new()))
        .cloned()
        .collect()
}

/// The parameters and body of the function that constructs the lifted
/// closure `name`; the top-level statements when no function does.
fn creating_scope<'a>(ast: &'a Ast, name: &str) -> (Option<&'a str>, &'a [Param], &'a [Stmt]) {
    for s in &ast.stmts {
        let Stmt::FnDecl {
            name: fname,
            params,
            body,
            ..
        } = s
        else {
            continue;
        };
        let mut scan = ClosureScan::default();
        for b in body {
            collect_closure_captures_in_stmt(ast, b, &mut scan);
        }
        if scan.fn_names.iter().any(|n| n == name) {
            return (Some(fname.as_str()), params, body);
        }
    }
    (None, &[], &ast.stmts)
}

/// Does `n`, bound in `scope`, hold a cell? A capture of a lifted
/// creator answers through that creator's own scope.
fn binds_cell(
    ast: &Ast,
    scope: (Option<&str>, &[Param], &[Stmt]),
    n: &str,
    seen: &mut HashSet<String>,
    visiting: &mut HashSet<String>,
) -> bool {
    let (fname, params, body) = scope;
    if !visiting.insert(n.to_string()) {
        return false;
    }
    if let Some(p) = params.iter().find(|p| p.name == n) {
        return p.type_ann.as_deref() == Some("any");
    }
    let mut decls: Vec<&Stmt> = Vec::new();
    collect_lets(body, &mut |s| {
        if matches!(s, Stmt::LetDecl { name, .. } if name == n) {
            decls.push(s);
        }
    });
    if decls.is_empty() {
        return match fname {
            Some(f) if params.first().is_some_and(|p| p.name == "__env") => {
                cell_captures(ast, f, params, body, seen).contains(n)
            }
            _ => false,
        };
    }
    decls.into_iter().any(|s| {
        let Stmt::LetDecl { type_ann, init, .. } = s else {
            return false;
        };
        if type_ann.as_deref() == Some("any") {
            return true;
        }
        match ast.get_expr(*init) {
            Expr::Closure { .. } | Expr::Null | Expr::Uninit => true,
            Expr::Ident(x) if x == "undefined" => true,
            Expr::Ident(x) => binds_cell(ast, scope, x, seen, visiting),
            _ => false,
        }
    })
}

/// Visit every statement of `body` that may be a `let`, nested blocks
/// included, without entering a nested function.
fn collect_lets<'a>(body: &'a [Stmt], f: &mut dyn FnMut(&'a Stmt)) {
    for s in body {
        if matches!(s, Stmt::FnDecl { .. }) {
            continue;
        }
        f(s);
        crate::ast::stmt_nested_lists::for_each_nested_list(s, &mut |inner| collect_lets(inner, f));
    }
}
