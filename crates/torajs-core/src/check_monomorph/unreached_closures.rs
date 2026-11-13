//! The lifted closures no lowered body can make.
//!
//! A closure's lifted body is a top-level declaration of its own, and
//! it lowers unless something says it never runs. A specialization
//! says so for the closures of the generic body it clones (their
//! clones replace them), but a generic function that is never
//! instantiated clones nothing: `export function f(x) { return
//! [x].map((k) => g(k)); }` with no call of `f` (a package module
//! whose export the program does not use) left the arrow lowering
//! with a call of the generic `g`, which has no instance either
//! ("unknown function `g`").
//!
//! Such a closure is made only where a body that never lowers makes
//! it, so it joins that body in the lower-side skip set; so does a
//! closure made only by such a closure. Every construction site of the
//! closure in the arena has to be one of those: a site anywhere else,
//! or one the walk below cannot place, keeps the closure.

use std::collections::{HashMap, HashSet};

use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::{Ast, Expr, ExprId, Stmt};

/// Extend `skip` with every lifted closure whose construction sites all
/// sit in the bodies of declarations in `skip`.
pub(super) fn skip_unreached(ast: &Ast, skip: &mut HashSet<String>) {
    let mut arena_sites: HashMap<&str, usize> = HashMap::new();
    for e in &ast.exprs {
        if let Expr::Closure { fn_name, .. } = e {
            *arena_sites.entry(fn_name.as_str()).or_default() += 1;
        }
    }
    // closure name → the declarations whose bodies make it, one per site
    let mut makers: HashMap<&str, Vec<&str>> = HashMap::new();
    for s in &ast.stmts {
        let Stmt::FnDecl { name, body, .. } = s else {
            continue;
        };
        for st in body {
            visit_stmt_exprs(st, &mut |e| closure_sites(ast, e, name, &mut makers));
        }
    }
    let lifted: Vec<&str> = (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::FnDecl { name, params, .. }
                if params.first().is_some_and(|p| p.name == "__env")
                    && !crate::ast::is_shell(name) =>
            {
                Some(name.as_str())
            }
            _ => None,
        })
        .collect();
    loop {
        let found: Vec<&str> = (lifted.iter().copied())
            .filter(|n| !skip.contains(*n))
            .filter(|n| {
                makers.get(n).is_some_and(|m| {
                    m.len() == arena_sites.get(n).copied().unwrap_or(0)
                        && m.iter().all(|d| skip.contains(*d))
                })
            })
            .collect();
        if found.is_empty() {
            return;
        }
        skip.extend(found.into_iter().map(str::to_string));
    }
}

/// Record `maker` for every closure site in the expression tree `e`.
fn closure_sites<'a>(
    ast: &'a Ast,
    e: ExprId,
    maker: &'a str,
    makers: &mut HashMap<&'a str, Vec<&'a str>>,
) {
    if let Expr::Closure { fn_name, .. } = ast.get_expr(e) {
        makers.entry(fn_name.as_str()).or_default().push(maker);
    }
    visit_expr_children(ast, e, &mut |c| closure_sites(ast, c, maker, makers));
}
