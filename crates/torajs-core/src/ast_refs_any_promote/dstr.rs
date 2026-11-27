//! The destructuring-load and top-level-init lookups the any-promotion
//! verdict reads, moved out of [`super`] whole.

use crate::ast::{Ast, Expr, ExprId};

/// A read off a destructuring source temp the parser minted
/// (`parser/destr_emit`), bare or as the loaded arm of its default
/// ternary.
pub(super) fn is_dstr_load(ast: &Ast, init: ExprId) -> bool {
    const SRC_TEMPS: [&str; 4] = [
        "__ary_src_",
        "__destr_src_",
        "__nested_destr_",
        "__rest_destr_",
    ];
    // The element recipe keeps the load in the THEN arm (`in range &&
    // defined ? load : default`), the field recipe in the ELSE arm
    // (`load === undefined ? default : load`).
    if let Expr::Ternary {
        then_branch,
        else_branch,
        ..
    } = ast.get_expr(init)
    {
        return is_dstr_load(ast, *then_branch) || is_dstr_load(ast, *else_branch);
    }
    let load = init;
    // An object pattern over a plain identifier reads that identifier
    // directly (no temp); the parser marks every such field load.
    if ast.dstr_default_member_loads.contains(&load) {
        return true;
    }
    let (Expr::Index { obj, .. } | Expr::Member { obj, .. }) = ast.get_expr(load) else {
        return false;
    };
    matches!(ast.get_expr(*obj), Expr::Ident(n) if SRC_TEMPS.iter().any(|p| n.starts_with(p)))
}

/// The init of the top-level (non-`var`) let named `n`, when there is
/// exactly one such declaration in the flat top-level view.
pub(super) fn toplevel_let_init(ast: &Ast, n: &str) -> Option<ExprId> {
    let mut found: Option<ExprId> = None;
    for s in crate::ast::toplevel_stmts_flat(ast) {
        if let crate::ast::Stmt::LetDecl {
            name,
            init,
            is_var: false,
            ..
        } = s
            && name == n
        {
            if found.is_some() {
                return None;
            }
            found = Some(*init);
        }
    }
    found
}
