use super::Scan;
use crate::ast::{Expr, ExprId};

impl Scan<'_> {
    /// Whether storing `value` into `target` casts into an object
    /// layout: an `any` value into a slot of an object type, or an
    /// object literal, laid out at the slot's declared type, with an
    /// `any` member that type gives an object type
    /// (`obj_cast::lit_casts_member`).
    pub(crate) fn store_casts(&self, target: ExprId, value: ExprId) -> bool {
        use super::super::obj_cast::{class_field_ann, lit_casts_member, lit_into_binding_casts};
        let (ast, types) = (self.ast, self.expr_types);
        if types.get(&value) == Some(&crate::check::Type::Any)
            && (super::super::obj_cast::object_ty(types.get(&target))
                || matches!(ast.get_expr(target), Expr::Ident(n) if self.obj_slots.contains(n)))
        {
            return true;
        }
        match ast.get_expr(target) {
            Expr::Ident(n) => lit_into_binding_casts(ast, types, n, value),
            Expr::Member { obj, name } => class_field_ann(ast, types, *obj, name)
                .is_some_and(|a| lit_casts_member(ast, types, &a, value)),
            _ => false,
        }
    }

    /// Whether a call through `callee` passes an object literal laid
    /// out at a parameter's declared type with an `any` member that
    /// type gives an object type (`obj_cast::lit_arg_casts_member`).
    pub(crate) fn args_cast(&self, callee: ExprId, args: &[ExprId]) -> bool {
        matches!(self.ast.get_expr(callee), Expr::Ident(n)
            if super::super::obj_cast::lit_arg_casts_member(self.ast, self.expr_types, n, args))
    }
}
