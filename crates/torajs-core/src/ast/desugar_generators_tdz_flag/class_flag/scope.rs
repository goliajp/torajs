//! Which statements bind the class's name again, hiding the module's
//! class from the scope they stand in.

use crate::ast::Stmt;
use crate::ast::desugar_with::walk::stmt_children_ref;

/// Whether the statement declares `name` in the scope it stands in.
pub(super) fn declares(s: &Stmt, name: &str) -> bool {
    match s {
        Stmt::LetDecl {
            name: n,
            is_var: false,
            ..
        }
        | Stmt::UsingDecl { name: n, .. }
        | Stmt::ClassDecl { name: n, .. }
        | Stmt::FnDecl { name: n, .. } => n == name,
        Stmt::Multi(v) => v.iter().any(|s| declares(s, name)),
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => declares(inner, name),
        _ => false,
    }
}

/// Whether a `var` of `name` stands anywhere in the function body,
/// outside the functions and classes nested in it.
pub(super) fn var_binds(body: &[Stmt], name: &str) -> bool {
    fn one(s: &Stmt, name: &str) -> bool {
        matches!(s, Stmt::LetDecl { name: n, is_var: true, .. } if n == name)
            || stmt_children_ref(s).into_iter().any(|c| one(c, name))
    }
    body.iter().any(|s| one(s, name))
}
