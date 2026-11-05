//! Every type name the program spells, at any depth: a name the hoist
//! makes up must not be one of them, or a reference to it, wherever it
//! is read, would resolve to the wrong declaration or be captured by a
//! type parameter declared further in.

use std::collections::HashSet;

use crate::ast::stmt_nested_lists::for_each_nested_list;
use crate::ast::{Ast, Expr, StaticInit, Stmt};

/// The names of every type and class declaration and of every type
/// parameter (of functions, methods, classes, types and interfaces).
pub(super) fn program_type_names(ast: &Ast, stmts: &[Stmt]) -> HashSet<String> {
    let mut out = HashSet::new();
    names_in(stmts, &mut out);
    for e in &ast.exprs {
        if let Expr::ArrowFn { body, .. } = e {
            names_in(body, &mut out);
        }
    }
    out
}

fn names_in(stmts: &[Stmt], out: &mut HashSet<String>) {
    for s in stmts {
        match s {
            Stmt::FnDecl { type_params, .. } => out.extend(type_params.iter().cloned()),
            Stmt::TypeDecl {
                name, type_params, ..
            } => {
                out.insert(name.clone());
                out.extend(type_params.iter().cloned());
            }
            Stmt::ClassDecl {
                name,
                type_params,
                ctor,
                methods,
                static_methods,
                static_init,
                ..
            } => {
                out.insert(name.clone());
                out.extend(type_params.iter().cloned());
                if let Some(c) = ctor {
                    names_in(&c.body, out);
                }
                for m in methods.iter().chain(static_methods.iter()) {
                    out.extend(m.type_params.iter().cloned());
                    names_in(&m.body, out);
                }
                for si in static_init {
                    if let StaticInit::Block(b) = si {
                        names_in(b, out);
                    }
                }
            }
            Stmt::ExportDecl { inner: Some(i), .. } => names_in(std::slice::from_ref(&**i), out),
            _ => {}
        }
        for_each_nested_list(s, &mut |l| names_in(l, out));
    }
}
