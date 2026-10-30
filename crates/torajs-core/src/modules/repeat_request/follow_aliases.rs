//! References to a repeat's alias binding follow the export's own
//! binding.

use crate::ast::{Ast, Stmt};
use std::collections::HashSet;

/// §16.2.1 — an import binding is an indirect binding to the export's
/// own binding, not a copy of its value. The `const later = first`
/// that [`super::bind_repeat_decls`] leaves reads the export once: a `let`
/// the module later reassigns stays stale through it, and a requester
/// that runs before its provider (an import cycle) cannot call a
/// function through it — the `const` is not hoisted, the function
/// declaration is. Every reference to `later` that resolves to the
/// top level therefore follows `first` itself — site by site: a
/// reference under a frame that binds `later` is that frame's own
/// name, and one under a frame that binds `first` would be captured
/// by it, so both keep reading the `const`. A class keeps it
/// everywhere: its binding is not hoisted either, and a class
/// spelling also lives in type annotations this rewrite does not
/// reach.
pub(in crate::modules) fn follow_aliases(ast: &mut Ast, aliases: &[(String, String)]) {
    let classes: HashSet<&str> = ast
        .stmts
        .iter()
        .map(|s| match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner.as_ref(),
            other => other,
        })
        .filter_map(|s| match s {
            Stmt::ClassDecl { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    // A class's computed keys live only in the side tables (the
    // hidden-dependency census reaches them the same way).
    let side_stmts: Vec<Stmt> = ast
        .class_computed_keys
        .values()
        .map(|v| Stmt::Expr(*v))
        .chain(
            ast.class_computed_static_fields
                .iter()
                .map(|r| Stmt::Expr(r.2)),
        )
        .collect();
    let mut rewrites: Vec<(crate::ast::ExprId, &str)> = Vec::new();
    for (later, first) in aliases {
        if classes.contains(first.as_str()) {
            continue;
        }
        let also_free = std::slice::from_ref(first);
        for s in ast.stmts.iter().chain(side_stmts.iter()) {
            for eid in crate::ast::top_ref_sites(ast, s, later, also_free) {
                rewrites.push((eid, first.as_str()));
            }
        }
    }
    for (eid, first) in rewrites {
        match &mut ast.exprs[eid.0 as usize] {
            crate::ast::Expr::Ident(n) => *n = first.to_string(),
            crate::ast::Expr::New { class_name, .. } => *class_name = first.to_string(),
            _ => {}
        }
    }
}

/// Does anything but `name`'s own top-level function or lexical
/// declaration bind it — a nested scope, a class, an arrow's
/// parameter?
pub(in crate::modules) fn rebound(ast: &Ast, name: &str) -> bool {
    let in_stmts = ast.stmts.iter().any(|s| {
        let s = match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner,
            other => other,
        };
        match s {
            Stmt::FnDecl {
                name: n,
                params,
                body,
                ..
            } if n == name => {
                params.iter().any(|p| p.name == name)
                    || body.iter().any(|b| crate::ast::rebinds_in_stmt(b, name))
            }
            Stmt::LetDecl {
                name: n,
                is_var: false,
                ..
            } if n == name => false,
            other => crate::ast::rebinds_in_stmt(other, name),
        }
    });
    in_stmts
        || ast.exprs.iter().any(|e| {
            matches!(e, crate::ast::Expr::ArrowFn { params, body, .. }
                if params.iter().any(|p| p.name == name)
                    || body.iter().any(|s| crate::ast::rebinds_in_stmt(s, name)))
        })
}
