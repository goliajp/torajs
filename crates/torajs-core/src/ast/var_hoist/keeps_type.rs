//! Which top-level `var` keeps a typed slot instead of the hoisted
//! `any` one: the escape hatches of [`super::desugar_var_hoist`].

use crate::ast::{Ast, Expr, ExprId};

/// Whether a `var` with this annotation and initializer keeps a typed
/// slot, read as a block-scoped `let` would be.
pub fn keeps_type(type_ann: Option<&str>, init: &Expr) -> bool {
    if type_ann.is_some() {
        // the declared type has no room for the pre-init undefined
        return true;
    }
    match init {
        // a function value boxed into `any` loses its signature, and
        // with it the direct call dispatch; after `lift_arrow_fns` a
        // capture-free one is a `__closure_N` name of a lifted FnDecl
        Expr::ArrowFn { .. } | Expr::Closure { .. } => true,
        Expr::Ident(n) if n.starts_with("__closure_") => true,
        // an array or object literal boxed into `any` reads its length
        // and fields through the dynamic lanes, which do not see a
        // typed layout
        Expr::Array(_) | Expr::ObjectLit { .. } => true,
        _ => false,
    }
}

/// [`keeps_type`]'s answer for a declaration read before the
/// generator expressions are hoisted: by the time the `var` hoist asks,
/// a `function*` expression is the `__genexpr_N` name of its hoisted
/// declaration, which keeps no type.
pub fn keeps_type_early(ast: &Ast, type_ann: Option<&str>, init: ExprId) -> bool {
    keeps_type(type_ann, ast.get_expr(init))
        && (type_ann.is_some() || !ast.gen_fn_exprs.contains_key(&init))
}
