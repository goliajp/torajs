//! Arms the checker joined to an object type: both store the pointer
//! itself in the result slot, unboxed.

use crate::ast::ExprId;
use crate::check::Type as T;
use crate::ssa::{BlockId, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// A class instance against `null`: the checker joins it to
/// Nullable(ClassRef), not Any (only Number / Boolean / Struct widen,
/// check_type_compare), and a nullable class slot holds the null
/// pointer natively, as `let v: C | null = null` does. Boxing it here
/// handed an Any to the `C | null` binding, which stored the box bits:
/// `v === null` never held for the null arm and the next member read
/// dereferenced the box.
fn class_or_null(
    ctx: &LowerCtx<'_>,
    eid: ExprId,
    (tt, et): (Type, Type),
    (then_null, else_null): (bool, bool),
) -> Option<Type> {
    if then_null == else_null || !matches!(ctx.expr_types.get(&eid), Some(T::Nullable(_, _))) {
        return None;
    }
    let res = if then_null { et } else { tt };
    matches!(res, Type::Obj(_)).then_some(res)
}

/// A `null` arm against a pointer arm the join takes the repr of: a
/// class instance ([`class_or_null`]), or a callable after the `null`
/// (`c ? null : inc`), whose zero is null as the reverse order already
/// has it. The `null` arm takes the slot's spelling
/// ([`nullish_arm_word`]). Answers the arm values and the slot's repr.
pub(super) fn null_against_pointer(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    (then_val, else_val): (Operand, Operand),
    (then_end, else_end): (&mut BlockId, &mut BlockId),
    (then_null, else_null): (bool, bool),
) -> Option<(Operand, Operand, Type)> {
    let (tt, et) = (ctx.operand_ty(&then_val), ctx.operand_ty(&else_val));
    let res = class_or_null(ctx, eid, (tt, et), (then_null, else_null))
        .or_else(|| (then_null && matches!(et, Type::FnSig(_) | Type::Closure(_))).then_some(et))?;
    Some(if then_null {
        (
            nullish_arm_word(ctx, then_end, res, then_val),
            else_val,
            res,
        )
    } else {
        (
            then_val,
            nullish_arm_word(ctx, else_end, res, else_val),
            res,
        )
    })
}

/// A conditional in a declared position whose arms the checker typed
/// as the declared object type (`check_assignable` `declared_join`):
/// `c ? undefined : new Sq()` under `Shape | undefined`, or two
/// unrelated classes under an interface, or `c ? new Map() : undefined`
/// under `Map | undefined`. Each arm is a pointer of a type that spells
/// undefined with a cell, or a nullish literal; the slot takes the
/// pointer as it is, an
/// `undefined` arm as the width's undefined cell (`null` is the null
/// pointer already). Answers the arm values and the slot's repr — the
/// first object arm's; every reader goes by the declared type, which
/// both pointers satisfy. A function against a nullish arm (`c ? f :
/// undefined`, which the checker joins to `F | undefined` in any
/// position) takes the function arm's repr the same way, whose
/// undefined cell is the one an optional `F` parameter tests for.
pub(super) fn declared(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    (then_val, else_val): (Operand, Operand),
    (then_end, else_end): (&mut BlockId, &mut BlockId),
    (then_branch, else_branch): (ExprId, ExprId),
) -> Option<(Operand, Operand, Type)> {
    let inner = match ctx.expr_types.get(&eid)? {
        T::Nullable(t, _) => &**t,
        t => t,
    };
    let callable = matches!(inner, T::Function(..));
    if !crate::ssa_lower_nullable_guard::spells_undef_with_generic_cell(inner) {
        return None;
    }
    let (bt, be) = (
        ctx.expr_types.get(&then_branch)?,
        ctx.expr_types.get(&else_branch)?,
    );
    if bt == be {
        return None;
    }
    let nullish = |t: &T| matches!(t, T::Undefined | T::Null);
    let (then_nullish, else_nullish) = (nullish(bt), nullish(be));
    let (then_undef, else_undef) = (*bt == T::Undefined, *be == T::Undefined);
    let (tt, et) = (ctx.operand_ty(&then_val), ctx.operand_ty(&else_val));
    let arm_fits = |nullish: bool, ty: &Type| {
        nullish
            || if callable {
                matches!(ty, Type::FnSig(_) | Type::Closure(_))
            } else {
                ty.spells_undef_with_generic_cell()
            }
    };
    if !arm_fits(then_nullish, &tt) || !arm_fits(else_nullish, &et) {
        return None;
    }
    let res = match (then_nullish, else_nullish) {
        // two pointers of a family other than an object's may be laid
        // out apart, and the slot reads one layout
        (false, false) if !callable && !matches!((tt, et), (Type::Obj(_), Type::Obj(_))) => {
            return None;
        }
        (false, _) => tt,
        (true, false) => et,
        (true, true) => return None,
    };
    let undef_arm = |ctx: &mut LowerCtx<'_>, end: &mut BlockId| {
        ctx.cur_block = *end;
        let cell = ctx
            .str_undef_sentinel_for(res)
            .expect("an object or function slot spells undefined with a cell");
        *end = ctx.cur_block;
        cell
    };
    let then_val = if then_nullish && tt == Type::Any {
        nullish_arm_word(ctx, then_end, res, then_val)
    } else if then_undef {
        undef_arm(ctx, then_end)
    } else {
        then_val
    };
    let else_val = if else_nullish && et == Type::Any {
        nullish_arm_word(ctx, else_end, res, else_val)
    } else if else_undef {
        undef_arm(ctx, else_end)
    } else {
        else_val
    };
    Some((then_val, else_val, res))
}

/// A nullish arm `v` joining a pointer slot of type `res`, at the end
/// of its own block. Read off a boxed container (`t[0]` of a `[null]`
/// tuple) it is the box, which the slot takes in its own spelling;
/// any other nullish arm is that spelling already.
pub(super) fn nullish_arm_word(
    ctx: &mut LowerCtx<'_>,
    end: &mut BlockId,
    res: Type,
    v: Operand,
) -> Operand {
    if ctx.operand_ty(&v) != Type::Any {
        return v;
    }
    ctx.cur_block = *end;
    let w = crate::ssa_lower_assign_slot_fit::any_into_pointer_slot(ctx, res, v);
    *end = ctx.cur_block;
    w
}
