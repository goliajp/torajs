//! Which builtin names a program binds, and which of those bindings a
//! rename would show.

use std::collections::HashSet;

use super::watched;
use crate::ast::desugar_with::walk::stmt_children_ref;
use crate::ast::{Ast, Expr, Param, StaticInit, Stmt};

/// The builtin global names some declaration in the program binds: a
/// `let` / `const` / `var` / `using`, a function, a class, a
/// parameter, a catch parameter, a loop variable or an import.
pub(super) fn shadowing_names(ast: &Ast) -> HashSet<String> {
    let mut out = HashSet::new();
    binders_in(&ast.stmts, &mut out);
    for e in &ast.exprs {
        if let Expr::ArrowFn { params, body, .. } = e {
            params_in(params, &mut out);
            binders_in(body, &mut out);
        }
    }
    out
}

fn add(out: &mut HashSet<String>, name: &str) {
    if watched(name) {
        out.insert(name.to_string());
    }
}

fn params_in(params: &[Param], out: &mut HashSet<String>) {
    for p in params {
        add(out, &p.name);
    }
}

fn binders_in(stmts: &[Stmt], out: &mut HashSet<String>) {
    for s in stmts {
        match s {
            Stmt::LetDecl { name, .. } | Stmt::UsingDecl { name, .. } => add(out, name),
            Stmt::FnDecl {
                name, params, body, ..
            } => {
                add(out, name);
                params_in(params, out);
                binders_in(body, out);
            }
            Stmt::ClassDecl {
                name,
                ctor,
                methods,
                static_methods,
                static_init,
                ..
            } => {
                add(out, name);
                if let Some(c) = ctor {
                    params_in(&c.params, out);
                    binders_in(&c.body, out);
                }
                for m in methods.iter().chain(static_methods.iter()) {
                    params_in(&m.params, out);
                    binders_in(&m.body, out);
                }
                for si in static_init {
                    if let StaticInit::Block(b) = si {
                        binders_in(b, out);
                    }
                }
            }
            Stmt::Try {
                catch_param: Some(p),
                ..
            } => add(out, p),
            Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. } => {
                add(out, var_name)
            }
            Stmt::ImportDecl {
                default,
                namespace,
                named,
                ..
            } => {
                for n in default.iter().chain(namespace.iter()) {
                    add(out, n);
                }
                for (n, alias) in named {
                    add(out, alias.as_deref().unwrap_or(n));
                }
            }
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => binders_in(std::slice::from_ref(inner.as_ref()), out),
            _ => {}
        }
        for c in stmt_children_ref(s) {
            binders_in(std::slice::from_ref(c), out);
        }
    }
}

/// A binding of `name` whose rename some reader would see: a named
/// function or class expression's own name (its `name` and the body's
/// self-reference come from the one spelling), an export list naming
/// it (the exported name is the spelling), or a closure capture
/// carrying it by name.
pub(super) fn pinned(ast: &Ast, name: &str) -> bool {
    ast.fn_expr_self_names.values().any(|n| n == name)
        || ast
            .class_expr_display_names
            .iter()
            .any(|(k, v)| v == name && !ast.class_expr_inferred_names.contains(k))
        || ast.exprs.iter().any(|e| match e {
            Expr::Closure { captures, .. } => captures.iter().any(|c| c == name),
            _ => false,
        })
        || exports_name(&ast.stmts, name)
}

fn exports_name(stmts: &[Stmt], name: &str) -> bool {
    stmts.iter().any(|s| match s {
        Stmt::ExportDecl { named, .. } => named.iter().any(|(n, _)| n == name),
        Stmt::Multi(v) => exports_name(v, name),
        _ => false,
    })
}
