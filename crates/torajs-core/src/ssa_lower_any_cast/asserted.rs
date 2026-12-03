//! An `any` value asserted into an object layout, cast where it
//! meets a binding or a return of that layout.

use crate::ast::{ExprId, type_ann::marker};
use crate::ssa::{Operand, Type};

impl crate::ssa_lower::LowerCtx<'_> {
    /// An `any` value asserted to an object type or an array of them
    /// (`JSON.parse(s) as P[]`) meeting a slot of that layout: the
    /// slot's readers read fields at the layout's offsets, which a plain
    /// object (a parse result) does not have, so the value is cast as an
    /// annotated slot casts it. A plain object is copied by the cast, so
    /// a value something else may hold is cast only where the slot's own
    /// annotation `slot_ann`, the same type, already casts it; a value
    /// nothing else holds ([`fresh_value`]) is cast anywhere, the copy
    /// unobservable. The assertion converts nothing,
    /// so `null` and `undefined` pass in the slot's own spelling of
    /// them. `None` when `init` is no such assertion. The cast holds a
    /// stake of its own; the caller settles `op`'s.
    pub(crate) fn cast_asserted_any(
        &mut self,
        init: ExprId,
        ty: Type,
        op: Operand,
        slot_ann: Option<&str>,
    ) -> Option<Operand> {
        let crate::ast::Expr::As { expr, ty_ann } = self.ast.get_expr(init) else {
            return None;
        };
        if marker::is_nonnull(ty_ann)
            || self.operand_ty(&op) != Type::Any
            || !matches!(self.expr_types.get(expr), Some(crate::check::Type::Any))
            || slot_ann.is_some_and(|a| a.trim() != ty_ann.trim())
            || !(slot_ann.is_some() || fresh_value(self.ast, *expr))
        {
            return None;
        }
        let ann = ty_ann.clone();
        let admitting =
            crate::ast::type_ann::nullish::add_nullish(&ann, crate::check::Nullish::Both);
        use crate::ssa_lower_checked_cast::CastSlot;
        let v = match ty {
            Type::Obj(sid) if self.casts_obj_slot(&ann) => {
                self.checked_cast_obj(op, sid, &admitting, CastSlot::Cast)?
            }
            Type::Arr(id)
                if self.arr_layouts[id.0 as usize] != Type::Any
                    && self.casts_obj_arr_slot(ty, &ann) =>
            {
                let site = crate::ssa_lower_checked_cast::site_line(CastSlot::Cast, &ann);
                self.emit_plan_cast(op, ty, &admitting, &site)
            }
            _ => return None,
        };
        crate::boundary_census::note_ty("K14", self.f.name.as_str(), Some(init), ty);
        Some(v)
    }

    /// A declaration's `any` initializer meeting its slot of type `ty`:
    /// an assertion into an object layout is cast
    /// ([`Self::cast_asserted_any`]), an `Array<Any>` decoded into a
    /// typed array (`maybe_arr_any_to_typed`). The second half says
    /// whether the binding now owns a value of its own.
    pub(crate) fn any_init_into_slot(
        &mut self,
        init: ExprId,
        ty: Type,
        init_val: Operand,
        slot_ann: Option<&str>,
    ) -> (Operand, bool) {
        match self.cast_asserted_any(init, ty, init_val, slot_ann) {
            Some(v) => {
                self.release_owned_temp(init, &init_val);
                (v, true)
            }
            None => {
                crate::ssa_lower_stmt_let_decl::maybe_arr_any_to_typed(self, ty, init, init_val)
            }
        }
    }
}

/// Whether `eid` evaluates to a value nothing else holds yet: a literal,
/// a `new` of a named class, or a `JSON.parse` result. Any other call
/// may answer a value its callee keeps (`cache.get(k)`, `xs.find(f)`),
/// whose other holders see a write through the assertion only on the
/// value itself, not on a copy.
pub(crate) fn fresh_value(ast: &crate::ast::Ast, eid: ExprId) -> bool {
    use crate::ast::Expr;
    match ast.get_expr(crate::ssa_lower_return_borrow::peel_passthrough(ast, eid)) {
        Expr::New { .. } | Expr::ObjectLit { .. } | Expr::Array(_) => true,
        Expr::Call { callee, .. } => matches!(ast.get_expr(*callee),
            Expr::Member { obj, name } if name == "parse"
                && matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "JSON")),
        _ => false,
    }
}
