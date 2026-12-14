//! The `Object.assign` targets whose named properties live in a bag
//! beside the cell, not in a layout the compiler knows: a function,
//! a RegExp, a Date, a Map, a Set, a Promise, a weak
//! collection. The checker and the lowering name the same set.

use crate::ast::ExprId;
use crate::check::Type as CheckType;
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;

pub(crate) fn checks_as_bag_target(ty: &CheckType) -> bool {
    matches!(
        ty,
        CheckType::RegExp
            | CheckType::Function(..)
            | CheckType::Date
            | CheckType::Map(..)
            | CheckType::Set
            | CheckType::Promise(_)
            | CheckType::WeakMap
            | CheckType::WeakSet
    )
}

pub(super) fn is_bag_target(ty: &Type) -> bool {
    matches!(
        ty,
        Type::RegExp
            | Type::FnSig(_)
            | Type::Closure(_)
            | Type::Date
            | Type::Map
            | Type::Set
            | Type::Promise
            | Type::WeakMap
            | Type::WeakSet
    )
}

/// The any view of a bag target; a bare function is viewed as its
/// function object.
pub(super) fn bag_view(ctx: &mut LowerCtx<'_>, eid: ExprId, target: Operand) -> Operand {
    if matches!(ctx.operand_ty(&target), Type::FnSig(_)) {
        ctx.box_to_any_from_expr(eid, target)
    } else {
        ctx.box_to_any(target)
    }
}
