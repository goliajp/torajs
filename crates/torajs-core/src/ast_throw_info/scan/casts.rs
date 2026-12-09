use super::super::nullish::ANY;
use super::super::obj_cast::{Leaf, lit_has_any_member, lit_member_meets};
use super::Scan;
use crate::ast::type_ann::kw;
use crate::ast::{BinOp, Expr, ExprId};
use crate::check::Type;

impl Scan<'_> {
    /// Whether storing `value` into `target` casts: an `any` value into
    /// a slot of an object type or a binding `obj_slots` holds (an
    /// object or array annotation), or an object literal, laid out at
    /// the slot's declared type, with an `any` member that type gives
    /// such a slot (`obj_cast::lit_casts_member`).
    pub(crate) fn store_casts(&self, target: ExprId, value: ExprId) -> bool {
        use super::super::obj_cast::{class_field_ann, lit_casts_member, lit_into_binding_casts};
        let (ast, types) = (self.ast, self.expr_types);
        if types.get(&value) == Some(&Type::Any)
            && (super::super::obj_cast::object_ty(types.get(&target))
                || matches!(ast.get_expr(target), Expr::Ident(n) if self.obj_slots.contains(n)))
        {
            return true;
        }
        match ast.get_expr(target) {
            Expr::Ident(n) => lit_into_binding_casts(ast, types, (n, value), Leaf::Obj),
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
            if super::super::obj_cast::lit_arg_casts_member(
                self.ast, self.expr_types, (n, args), Leaf::Obj))
    }

    /// Whether the assertion `value as ann` casts: an `any` value
    /// asserted to an object or array type is cast or shared wherever
    /// it meets a slot of that type (`ssa_lower_any_cast::asserted`), or
    /// an object literal laid out at `ann` holds a member that casts.
    pub(crate) fn asserted_casts(&self, ann: &str, value: ExprId) -> bool {
        use super::super::obj_cast::{cast_binding_ann, lit_casts_member};
        (self.expr_types.get(&value) == Some(&Type::Any) && cast_binding_ann(self.ast, ann))
            || lit_casts_member(self.ast, self.expr_types, ann, value)
    }

    /// interim-shape-check: whether `eid` hands an `any` value to a
    /// slot the lowering tests for its cell tag (`obj_cast::cell`): a
    /// field, a binding or a global of a single-family heap type, a
    /// parameter of one, an object literal member laid
    /// out at one, or a `&&` / `||` / `??` of string type with an `any`
    /// right arm. A field and a literal member test a `Promise` too.
    pub(crate) fn cell_meets(&self, eid: ExprId) -> bool {
        use super::super::obj_cast::{cell_ann, cell_ty, class_field_ann, instance_field_ann};
        use super::super::obj_cast::{field_ty, lit_into_binding_casts};
        let (ast, types) = (self.ast, self.expr_types);
        let any = |e: &ExprId| types.get(e) == Some(&Type::Any);
        let lit = |ann: &str, v: ExprId| {
            lit_has_any_member(ast, types, v) && lit_member_meets(ast, types, ann, v, Leaf::Cell)
        };
        match ast.get_expr(eid) {
            Expr::Assign { target, value } => match ast.get_expr(*target) {
                Expr::Ident(n) => {
                    (any(value) && cell_ty(types.get(target), false))
                        || lit_into_binding_casts(ast, types, (n, *value), Leaf::Cell)
                }
                Expr::Member { obj, name } => {
                    // the checker types the field through its receiver, not the target;
                    // the field lookups scan the declarations, so the value goes first
                    let cell = || {
                        cell_ty(types.get(target), true)
                            || cell_ty(field_ty(types.get(obj), name), true)
                            || instance_field_ann(ast, types, *obj, name)
                                .is_some_and(|a| cell_ann(ast, &a, true))
                    };
                    let lit_field = || {
                        class_field_ann(ast, types, *obj, name)
                            .is_some_and(|a| lit_member_meets(ast, types, &a, *value, Leaf::Cell))
                    };
                    (any(value) && cell())
                        || (lit_has_any_member(ast, types, *value) && lit_field())
                }
                _ => false,
            },
            Expr::As { expr, ty_ann } => lit(ty_ann, *expr),
            Expr::Call { callee, args } => {
                let tested = |ps: &[Type]| {
                    (args.iter().zip(ps)).any(|(a, p)| any(a) && cell_ty(Some(p), false))
                };
                matches!(types.get(callee), Some(Type::Function(ps, _)) if tested(ps))
                    || matches!(ast.get_expr(*callee), Expr::Ident(n)
                        if super::super::obj_cast::lit_arg_casts_member(
                            ast, types, (n, args), Leaf::Cell))
            }
            Expr::BinOp {
                op: BinOp::LAnd | BinOp::LOr,
                left,
                right,
            }
            | Expr::Nullish {
                lhs: left,
                rhs: right,
            } => {
                let str_join = match types.get(&eid) {
                    Some(Type::Nullable(t, _)) => **t == Type::String,
                    t => t == Some(&Type::String),
                };
                // an `any` left arm widens the join to `any`: only the right one
                // settles into the string slot
                str_join && !any(left) && any(right)
            }
            _ => false,
        }
    }

    /// A binding takes the forms its init can answer, or the ones a
    /// written `T | null` / `T | undefined` says outright — the same
    /// split `record_binding_flags` makes.
    pub(super) fn declare(&mut self, name: &str, type_ann: Option<&str>, init: ExprId) {
        let mut f = self.form(init);
        if type_ann.is_some_and(crate::ast::type_ann::nullish::is_nullish_marker) {
            f |= ANY;
        }
        if type_ann == Some(kw::STRING) && matches!(self.expr_types.get(&init), Some(Type::Any)) {
            f |= ANY;
        }
        // an `any` initializer of an object-typed or array binding is cast
        let any_init = matches!(self.expr_types.get(&init), Some(Type::Any));
        if type_ann.is_some_and(|a| super::super::obj_cast::cast_binding_ann(self.ast, a)) {
            self.obj_slots.insert(name.to_string());
            self.direct |= any_init;
        }
        if let Some(a) = type_ann {
            let (ast, types) = (self.ast, self.expr_types);
            self.direct |= super::super::obj_cast::lit_casts_member(ast, types, a, init);
            // interim-shape-check: a literal member laid out at a tested slot
            self.cell_site |= lit_has_any_member(ast, types, init)
                && lit_member_meets(ast, types, a, init, Leaf::Cell);
        }
        // interim-shape-check: only a global's initializer tests an asserted `any`
        if let Expr::As { expr, ty_ann } = self.ast.get_expr(init) {
            self.cell_site |= self.fn_name.is_empty()
                && matches!(self.expr_types.get(expr), Some(Type::Any))
                && super::super::obj_cast::cell_ann(self.ast, ty_ann, false);
        }
        if f != 0 {
            self.nullish.insert(name.to_string(), f);
        } else {
            self.nullish.remove(name);
        }
        self.safe.remove(name);
    }

    pub(crate) fn object_lit(&mut self, fields: &[(crate::ast::PropKey, ExprId)]) {
        use super::super::{shapes, struct_read};
        for (k, e) in fields {
            self.direct |= shapes::spread_runs_getters(self.ast, self.expr_types, k, *e);
            // a spread copies its source's fields as the source's own reads
            // would take them
            let spread = crate::check_type_of_object_lit::spread_omit_set(k).is_some();
            self.direct |= spread && struct_read::struct_read_raises(self.cross, *e, None);
            self.expr(*e);
        }
    }
}
