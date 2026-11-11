//! A candidate declaration as the sweep sees it: its name, the
//! expressions only a side table holds, and the side-table entries that
//! go with it when it goes.

use crate::ast::{Ast, ExprId, Stmt};

pub(super) fn decl_name(s: &Stmt) -> Option<&str> {
    match s {
        Stmt::FnDecl { name, .. }
        | Stmt::LetDecl { name, .. }
        | Stmt::ClassDecl { name, .. }
        | Stmt::TypeDecl { name, .. } => Some(name.as_str()),
        _ => None,
    }
}

/// The expressions only a side table holds: a live class or object
/// reads them, so what they reference stays.
pub(super) fn side_table_exprs(ast: &Ast) -> Vec<ExprId> {
    (ast.speculative_cm_rewrites.values())
        .chain(ast.cm_this_static_calls.values())
        .chain(ast.objlit_computed_keys.values())
        .chain(ast.class_computed_keys.values())
        .copied()
        .chain(ast.class_computed_static_fields.iter().map(|r| r.2))
        .collect()
}

/// What a statement `live` drops leaves behind: a namespace binding's
/// entry, and the optional members a type declaration declared, so
/// lowering finds none of them to plan casts for.
pub(super) fn forget_dropped(ast: &mut Ast, live: &[bool]) {
    for (s, _) in ast.stmts.iter().zip(live).filter(|(_, l)| !**l) {
        match s {
            Stmt::LetDecl { name, .. } => {
                ast.namespace_bindings.remove(name);
            }
            Stmt::TypeDecl { name, .. } => {
                let optional = &mut ast.optional_members;
                optional.all.retain(|(owner, _)| owner != name);
                optional.plain.retain(|(owner, _)| owner != name);
            }
            _ => {}
        }
    }
}
