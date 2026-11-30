//! The per-expression types a documentation page reads off the
//! program's declarations.

use std::collections::HashMap;

use crate::ast::{Ast, ExprId};
use crate::check::Type;

/// The per-expression types as a declaration keeps them: a union or
/// a dictionary with its members (`expr_types` holds the `any` its
/// value travels as), every other type as `expr_types` has it; a call
/// typed by its callee's declared return.
pub(crate) fn collect_decl_types(ast: &Ast) -> HashMap<ExprId, Type> {
    let c = super::fixpoint::check_declared(ast);
    let mut types = c.expr_types;
    types.extend(c.unions.types);
    // a call of a top-level function declared to return a union or a
    // dictionary is recorded as the `any` its value travels as
    for (eid, t) in types.iter_mut() {
        if *t == Type::Any
            && let crate::ast::Expr::Call { callee, .. } = ast.get_expr(*eid)
            && let crate::ast::Expr::Ident(f) = ast.get_expr(*callee)
            && let Some(Type::Function(_, ret)) = c.globals.get(f)
            && ret.has_lane_fold()
            && !c.generic_type_params.contains_key(f)
        {
            *t = (**ret).clone();
        }
    }
    types
}
