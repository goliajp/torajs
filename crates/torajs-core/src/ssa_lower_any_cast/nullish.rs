//! `undefined` and `null` asserted into a nullable type. The assertion
//! converts nothing, yet the checker's answer for the cast is the
//! target type, so a consumer that picks the value's spelling by the
//! checker type (`undefined` boxes as ANY_UNDEF, a heap slot takes its
//! undefined cell) can no longer tell. The cast is the last place both
//! halves are in hand, so it hands out the target's own spelling.

use crate::ast::ExprId;
use crate::ssa::{Operand, Type};

/// Which of the two nullish values an expression is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NullishValue {
    Undefined,
    Null,
}

impl crate::ssa_lower::LowerCtx<'_> {
    /// `e` is the value `undefined` or `null`: by the checker's type, or
    /// the global `undefined` spelled out. A call typed `Void` and the
    /// `__undef_slot__` marker are not included: their lowered operand
    /// is already shaped for the slot they stand in.
    pub(crate) fn nullish_value(&self, e: ExprId) -> Option<NullishValue> {
        match self.expr_types.get(&e) {
            Some(crate::check::Type::Undefined) => return Some(NullishValue::Undefined),
            Some(crate::check::Type::Null) => return Some(NullishValue::Null),
            _ => {}
        }
        let spelled = matches!(self.ast.get_expr(e), crate::ast::Expr::Ident(n) if n == "undefined")
            && !self.locals.contains_key("undefined");
        spelled.then_some(NullishValue::Undefined)
    }

    /// The SSA type a value stored under annotation `ann` takes, and the
    /// undefined cell that type spells `undefined` with, if it has one.
    /// A function annotation resolves to a bare function address, but a
    /// stored function is a refcounted `Closure`, which is what the slot
    /// holds.
    pub(crate) fn stored_undef_cell(&mut self, ann: &str) -> Option<(Type, Option<Operand>)> {
        let ty = match self.try_resolve_type_ann(Some(ann))? {
            Type::FnSig(sig) => Type::Closure(sig),
            t => t,
        };
        Some((ty, self.str_undef_sentinel_for(ty)))
    }

    /// `inner as ty_ann` where `inner` is `undefined` or `null` and the
    /// checker answered the cast with a nullable type: the value in the
    /// target's own spelling. `None` keeps the operand as lowered: every
    /// other target (`unknown`, a bare `number`, an object type, a type
    /// parameter), an annotation that does not resolve, and an F64 slot,
    /// which spells `undefined` but has no `null`.
    pub(crate) fn nullish_cast(
        &mut self,
        eid: ExprId,
        inner: ExprId,
        ty_ann: &str,
        inner_op: Operand,
    ) -> Option<Operand> {
        let value = self.nullish_value(inner)?;
        if !matches!(
            self.expr_types.get(&eid),
            Some(crate::check::Type::Nullable(..))
        ) {
            return None;
        }
        match self.stored_undef_cell(ty_ann)? {
            (Type::Any, _) => Some(self.box_to_any_from_expr(inner, inner_op)),
            (_, Some(cell)) if value == NullishValue::Undefined => Some(cell),
            _ => None,
        }
    }
}
