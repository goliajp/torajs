//! The top-level names a frame around a site rebinds — the ones a
//! pass that pre-binds the top level must not pre-bind there.

use super::chains_by_arrow;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use std::collections::HashMap;

/// `globals` less the names in `shadow`.
pub(in crate::ast) fn not_rebound(globals: &[String], shadow: &[String]) -> Vec<String> {
    globals
        .iter()
        .filter(|g| !shadow.contains(g))
        .cloned()
        .collect()
}

/// The subset of `globals` the frames around each function expression
/// bind — the names `lift_arrow_fns` must not pre-bind for it.
pub(in crate::ast) fn shadowed_globals_by_arrow(
    ast: &Ast,
    globals: &[String],
) -> HashMap<ExprId, Vec<String>> {
    let mut out = chains_by_arrow(ast, &[&ast.stmts]);
    let top = top_builtin_rebinds(ast);
    if !top.is_empty() {
        for (i, e) in ast.exprs.iter().enumerate() {
            if matches!(e, Expr::ArrowFn { .. }) {
                out.entry(ExprId(i as u32))
                    .or_default()
                    .extend(top.iter().cloned());
            }
        }
    }
    out.retain(|_, chain| {
        let mut hit: Vec<String> = globals
            .iter()
            .filter(|g| chain.contains(g))
            .cloned()
            .collect();
        std::mem::swap(chain, &mut hit);
        !chain.is_empty()
    });
    out
}

/// The built-in global names (`fs`, `Math`, …) a top-level lexical or
/// `var` declaration rebinds (`const fs = […]`, `var fs = […]`): the
/// program's own binding, which every function expression captures as
/// it does any other top-level binding. A top-level function or class
/// keeps its global home. A source file is a module, or CommonJS code
/// run inside a function, never a classic script's global scope, so a
/// `var` of `NaN`, `Infinity` or `undefined` is its own binding too.
fn top_builtin_rebinds(ast: &Ast) -> Vec<String> {
    let mut names = Vec::new();
    super::list_names_but_classes(&ast.stmts, &mut names);
    crate::ast::free_vars_hoisted_names::hoist_var_names(&ast.stmts, &mut names);
    names.retain(|n| {
        crate::ast::free_vars_globals::GLOBAL_NAMES.contains(&n.as_str())
            && !ast
                .stmts
                .iter()
                .any(|s| matches!(s, Stmt::FnDecl { name, .. } if name == n))
    });
    names
}
