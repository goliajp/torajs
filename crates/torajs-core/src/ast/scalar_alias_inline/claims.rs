//! The other claims on a type alias's name, which decide whether
//! inlining the alias reads the same at every use site.

use std::collections::{HashMap, HashSet};

use crate::ast::{Ast, Expr, Stmt};

/// Every other claim on a name: how many type declarations (aliases,
/// interfaces, classes) anywhere spell it, whether a type parameter
/// anywhere does, whether a top-level value binding does (an enum's
/// object sits beside its alias there). A value inside a function
/// lives in the other namespace; the one way an annotation names a
/// value, a `typeof` query, is not a position the inline rewrites.
#[derive(Default)]
pub(in crate::ast) struct Claims {
    pub(in crate::ast) type_decls: HashMap<String, usize>,
    pub(in crate::ast) type_params: HashSet<String>,
    pub(in crate::ast) values: HashSet<String>,
}

impl Claims {
    pub(in crate::ast) fn collect(ast: &Ast) -> Self {
        let mut c = Claims::default();
        c.list(&ast.stmts);
        for e in &ast.exprs {
            if let Expr::ArrowFn { body, .. } = e {
                c.list(body);
            }
        }
        for s in crate::ast::toplevel_stmts_flat(ast) {
            let s = match s {
                Stmt::ExportDecl {
                    inner: Some(inner), ..
                } => inner.as_ref(),
                s => s,
            };
            if let Stmt::ClassDecl { name, .. }
            | Stmt::FnDecl { name, .. }
            | Stmt::LetDecl { name, .. }
            | Stmt::UsingDecl { name, .. } = s
            {
                c.values.insert(name.clone());
            }
        }
        c
    }

    fn list(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => self.stmt(inner),
            Stmt::TypeDecl {
                name, type_params, ..
            } => {
                *self.type_decls.entry(name.clone()).or_default() += 1;
                self.type_params.extend(type_params.iter().cloned());
            }
            Stmt::ClassDecl {
                name,
                type_params,
                ctor,
                methods,
                static_methods,
                ..
            } => {
                *self.type_decls.entry(name.clone()).or_default() += 1;
                self.type_params.extend(type_params.iter().cloned());
                if let Some(ctor) = ctor {
                    self.list(&ctor.body);
                }
                for m in methods.iter().chain(static_methods.iter()) {
                    self.type_params.extend(m.type_params.iter().cloned());
                    self.list(&m.body);
                }
            }
            Stmt::FnDecl { type_params, .. } => {
                self.type_params.extend(type_params.iter().cloned());
            }
            _ => {}
        }
        crate::ast::stmt_nested_lists::for_each_nested_list(s, &mut |inner| self.list(inner));
    }
}
