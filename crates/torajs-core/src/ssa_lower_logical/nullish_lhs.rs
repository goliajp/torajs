//! S138 — the statically-falsy lhs of `&&` / `||`: a lhs typed
//! `Type::Null` / `Type::Undefined` (literal `null`, `undefined`, or a
//! call returning Null) decides the short-circuit at compile time per
//! §13.13. The lhs is still lowered for its side-effects (a call
//! returning null); `lhs && rhs` returns it and skips rhs entirely,
//! `lhs || rhs` is rhs. Pairs with check.rs's nullish-lhs LAnd / LOr
//! arms so the result type matches, except that the checker types the
//! whole `&&` Any when the rhs is Any: the lhs value then boxes by its
//! own type, so a void call's `undefined` does not wear the null tag.

use crate::ast::ExprId;
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;

impl LowerCtx<'_> {
    /// The value of `left && right` (`and`) or `left || right` when
    /// `left` is statically nullish, else `None`.
    pub(super) fn lower_nullish_lhs_logic(
        &mut self,
        eid: ExprId,
        left: ExprId,
        right: ExprId,
        and: bool,
    ) -> Option<Operand> {
        if !matches!(
            self.expr_types.get(&left),
            Some(crate::check::Type::Null) | Some(crate::check::Type::Undefined)
        ) {
            return None;
        }
        if and {
            let a = self.lower_expr(left);
            if self.result_is_any(eid) && self.operand_ty(&a) != Type::Any {
                return Some(self.box_to_any_from_expr(left, a));
            }
            return Some(a);
        }
        let _ = self.lower_expr(left);
        Some(self.lower_expr(right))
    }
}
