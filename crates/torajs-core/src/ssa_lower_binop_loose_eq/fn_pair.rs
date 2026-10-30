//! `==` / `!=` between two function values (§7.2.14). A function is an
//! object, so two of them compare as `===` does (step 1 →
//! IsStrictlyEqual: identity); a nullable function slot adds steps 2-3,
//! where null and undefined loose-equal each other although `===` tells
//! them apart.

use crate::ast::BinOp as AstBinOp;
use crate::ssa::{BinOp as SsaBinOp, IPred, InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

pub(super) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    op: AstBinOp,
    (a, a_ty): (Operand, Type),
    (b, b_ty): (Operand, Type),
) -> Option<Operand> {
    let fn_repr = |t: &Type| matches!(t, Type::FnSig(_) | Type::Closure(_));
    if !fn_repr(&a_ty) || !fn_repr(&b_ty) {
        return None;
    }
    let same = match crate::ssa_lower_binop_inner_strict_eq::try_lower(ctx, AstBinOp::Eq, a, b) {
        Some(v) => v,
        None => ctx.cmp(IPred::Eq, a, b),
    };
    let a_nullish = nullish(ctx, a, a_ty);
    let b_nullish = nullish(ctx, b, b_ty);
    let both = bool_op(ctx, SsaBinOp::And, a_nullish, b_nullish);
    let eq = bool_op(ctx, SsaBinOp::Or, same, both);
    Some(match op {
        AstBinOp::LooseNeq => bool_op(ctx, SsaBinOp::Xor, eq, Operand::ConstBool(true)),
        _ => eq,
    })
}

/// The slot holds null (NULL) or undefined (its type's undefined cell).
fn nullish(ctx: &mut LowerCtx<'_>, v: Operand, ty: Type) -> Operand {
    let is_null = ctx.cmp(IPred::Eq, v, Operand::ConstPtrNull);
    match ctx.str_undef_sentinel_for(ty) {
        Some(cell) => {
            let is_undef = ctx.cmp(IPred::Eq, v, cell);
            bool_op(ctx, SsaBinOp::Or, is_null, is_undef)
        }
        None => is_null,
    }
}

fn bool_op(ctx: &mut LowerCtx<'_>, op: SsaBinOp, x: Operand, y: Operand) -> Operand {
    let v = InstKind::BinOp(op, x, y);
    Operand::Value(ctx.f.append_inst(ctx.cur_block, v, Type::Bool, None))
}
