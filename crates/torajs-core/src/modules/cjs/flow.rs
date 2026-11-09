//! Which string literals of some code a `require(<expr>)` in it may
//! name, the candidates [`super::collect`] tries as requests.
//!
//! - every literal that reads as a path (`./x`, `../x`, `/x`): it names
//!   a file only relative to this code's directory, so a literal of
//!   that shape is a request the code may make however it is spelled
//!   into the call (an array mapped over, a lookup table);
//! - a package name only where it flows into a call's argument: a
//!   literal inside the argument, or inside a value that a declaration
//!   or an assignment anywhere in the code gives a name the argument
//!   reads, transitively. Names are matched by spelling, not by scope.
//!   Any other literal (`"react"` in a message, `"name"` as a key) is
//!   not looked up in `node_modules`, so its package is not built in.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use super::dynamic::is_path;
use crate::ast::desugar_async_sm_walk::visit_expr_children;
use crate::ast::{Ast, Expr, ExprId, Stmt};

/// The candidates of the code whose expressions are `exprs` and whose
/// statements are `stmts`, for the `require(<expr>)` calls at `calls`;
/// each once, paths first.
pub(super) fn strings(
    ast: &Ast,
    exprs: Range<usize>,
    stmts: &[Stmt],
    calls: &[usize],
) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut push = |s: &str| {
        if seen.insert(s.to_string()) {
            out.push(s.to_string());
        }
    };
    for e in &ast.exprs[exprs.clone()] {
        if let Expr::String(s) = e
            && let Some(s) = s.as_str()
            && is_path(s)
        {
            push(s);
        }
    }
    let values = values_by_name(ast, exprs, stmts);
    let mut todo: Vec<ExprId> = (calls.iter())
        .filter_map(|&at| match &ast.exprs[at] {
            Expr::Call { args, .. } => args.first().copied(),
            _ => None,
        })
        .collect();
    let mut visited = HashSet::new();
    let mut names = HashSet::new();
    while let Some(e) = todo.pop() {
        if !visited.insert(e) {
            continue;
        }
        match ast.get_expr(e) {
            Expr::String(s) => {
                if let Some(s) = s.as_str() {
                    push(s);
                }
            }
            Expr::Ident(n) if names.insert(n.as_str()) => {
                todo.extend(values.get(n).into_iter().flatten());
            }
            _ => {}
        }
        visit_expr_children(ast, e, &mut |c| todo.push(c));
    }
    out
}

/// Each name's initializers and assigned values in the code, by
/// spelling: the declarations of its statements and of every function
/// body among `exprs`, and the assignments among `exprs`.
fn values_by_name(ast: &Ast, exprs: Range<usize>, stmts: &[Stmt]) -> HashMap<String, Vec<ExprId>> {
    let mut by: HashMap<String, Vec<ExprId>> = HashMap::new();
    let mut decl = |s: &Stmt| {
        if let Stmt::LetDecl { name, init, .. } = s {
            by.entry(name.clone()).or_default().push(*init);
        }
    };
    crate::ast::walk_stmts(stmts, &mut decl);
    for e in &ast.exprs[exprs.clone()] {
        if let Expr::ArrowFn { body, .. } = e {
            crate::ast::walk_stmts(body, &mut decl);
        }
    }
    for e in &ast.exprs[exprs] {
        if let Expr::Assign { target, value } = e
            && let Expr::Ident(n) = ast.get_expr(*target)
        {
            by.entry(n.clone()).or_default().push(*value);
        }
    }
    by
}
