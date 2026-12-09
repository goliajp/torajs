//! The mixed-arm widen wedges `lower` applies once both arms have
//! lowered (module doc of `ssa_lower_ternary`).

use super::arm_box::{box_arm, fn_cell_join, settle_pair};
use super::{checker_join, object_join};
use crate::ast::ExprId;
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;

/// The two trailing bools flag a branch whose value was NaN-boxed
/// or copied out of a view here — the value is fresh, so that branch is
/// owned by construction regardless of the source expression's
/// shape. `box_to_any` transfers one reference into the
/// box, so a borrow-shape branch takes +1
/// before boxing — without it the box stole the source binding's
/// stake and the owned-join release turned that into a double-dec.
///
/// `then_end` / `else_end` are IN-OUT: a widen that boxes through an
/// expr-aware lane can OPEN BLOCKS (`box_f64_or_undef` splits into
/// undef/num/merge for a possibly-sentinel F64 — the typed-arr OOB
/// read), leaving the boxed value defined in a NEW tail block. The
/// caller's Store/Br must land on that tail — writing them on the
/// stale end used to overwrite the box's own CondBr and orphan the
/// merge block (regalloc "ValueId not allocated"; SIGSEGV with the
/// egraph off), latent for every
/// `cond ? typedArr[i] : undefined` join.
// both arms' values, end blocks and source exprs
#[allow(clippy::too_many_arguments)]
pub(super) fn widen_branches(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    then_val: Operand,
    else_val: Operand,
    then_end: &mut crate::ssa::BlockId,
    else_end: &mut crate::ssa::BlockId,
    then_branch: ExprId,
    else_branch: ExprId,
) -> (Operand, Operand, Type, bool, bool) {
    let tt = ctx.operand_ty(&then_val);
    let et = ctx.operand_ty(&else_val);
    if let Some(j) = settle_pair(
        ctx,
        (then_val, else_val),
        (then_end, else_end),
        (then_branch, else_branch),
    ) {
        return j;
    }
    // exactly one branch
    // types Undefined (the checker's unify widened the join to Any):
    // box BOTH sides expr-aware, so the undefined side carries its
    // ANY_UNDEF tag through the eid gate instead of falling to the
    // slot-type mismatch below (`cond ? undefined : 42` loaded the
    // ConstPtrNull through an I64 slot and answered 0). Both boxes
    // are fresh, so both branches join owned.
    let then_undef = matches!(
        ctx.expr_types.get(&then_branch),
        Some(crate::check::Type::Undefined)
    );
    let else_undef = matches!(
        ctx.expr_types.get(&else_branch),
        Some(crate::check::Type::Undefined)
    );
    // exactly one branch types Null against a
    // register-repr or struct branch (the checker joined to Any, the
    // S2.27 posture): box BOTH sides expr-aware. The Null side is a
    // compile-time ConstPtrNull, which `box_to_any` folds to ANY_NULL;
    // without the box the I64/Bool lanes stored its zero bits as a
    // number (probe: `c > 5 ? 7 : null` printed 0) and the F64 lane
    // refused loudly. Ptr-repr joins (Nullable<Str> etc.) stay on
    // their native slot — the gate requires the OTHER side to be a
    // scalar or struct.
    let then_null = matches!(
        ctx.expr_types.get(&then_branch),
        Some(crate::check::Type::Null)
    );
    let else_null = matches!(
        ctx.expr_types.get(&else_branch),
        Some(crate::check::Type::Null)
    );
    if let Some((t, e, res)) = object_join::null_against_pointer(
        ctx,
        eid,
        (then_val, else_val),
        (then_end, else_end),
        (then_null, else_null),
    ) {
        return (t, e, res, false, false);
    }
    let scalar_or_struct = |t: &Type| {
        matches!(
            t,
            Type::I64 | Type::I32 | Type::F64 | Type::Bool | Type::Obj(_)
        )
    };
    let null_join = (then_null && !else_null && scalar_or_struct(&et))
        || (else_null && !then_null && scalar_or_struct(&tt));
    // two struct-shaped branches
    // whose layouts differ (the checker joined them to Any: same
    // field names, field-wise joinable): box BOTH sides expr-aware,
    // so each branch's fields read back through the any-member
    // runtime-layout path instead of one branch's raw layout being
    // read by the other's (probe: `(false ? {v: 1} : {v: undefined})
    // .v` answered the sentinel-cell pointer as a number).
    let struct_join = matches!(tt, Type::Obj(_)) && matches!(et, Type::Obj(_)) && tt != et;
    // 506-02 — two class instances the checker joined to a common
    // ancestor (`ClassRef(lca)`, `check_type_of_ternary`): NO box.
    // Both pointers carry the ancestor's layout prefix — the same
    // invariant `let b: Base = new Leaf()` stores through — so the
    // slot takes the ancestor's Obj repr and every consumer
    // dispatches on the static ancestor type (vtable). The struct
    // join below is for two literal layouts
    // the checker widened to Any, which this gate leaves alone.
    if struct_join && let Some(res) = ctx.class_join_repr(eid) {
        return (then_val, else_val, res, false, false);
    }
    if let Some((t, e, res)) = object_join::declared(
        ctx,
        eid,
        (then_val, else_val),
        (then_end, else_end),
        (then_branch, else_branch),
    ) {
        return (t, e, res, false, false);
    }
    // two array-shaped branches whose element reprs
    // differ (the checker joined `Array(T)` × `Array(Any)` to Any):
    // box BOTH sides expr-aware, so each block reads back through
    // the kind-aware any lanes instead of one flavor's raw slot
    // layout being read by the other's (probe: `(!t ? [1, 2] :
    // anyArr)[0]` answered the slot's NaN-box bits as a number).
    let arr_join = matches!(tt, Type::Arr(_)) && matches!(et, Type::Arr(_)) && tt != et;
    // one branch an array, the other a class instance
    // (the dstr default-guard `Array(Any)` × generator ClassRef join
    // the checker widened to Any): same both-sides box, so the
    // consumer's any lanes see tagged values whichever branch runs.
    let heap_mixed_join = (matches!(tt, Type::Arr(_)) && matches!(et, Type::Obj(_)))
        || (matches!(tt, Type::Obj(_)) && matches!(et, Type::Arr(_)));
    let checker_join = checker_join::boxes_both(ctx, eid, then_branch, else_branch);
    if (struct_join
        || arr_join
        || heap_mixed_join
        || checker_join
        || then_undef != else_undef
        || null_join)
        && tt != Type::Any
        && et != Type::Any
    {
        let t = box_arm(ctx, then_end, then_branch, then_val);
        let e = box_arm(ctx, else_end, else_branch, else_val);
        return (t, e, Type::Any, true, true);
    }
    // The box is expr-AWARE here for the same reason S2.27 above is:
    // an `undefined` branch is a compile-time ConstPtrNull, and the
    // plain `box_to_any` tags that as ANY_NULL. The wedge above only
    // covers the case where NEITHER side is already Any, so
    // `cond ? undefined : anyValue` fell through to here and answered
    // `null` — `typeof (b ? undefined : v)` printed "object", and a
    // `JSON.stringify` replacer written the MDN way
    // (`(k, v) => k === drop ? undefined : v`) emitted `"k":null`
    // instead of dropping the key.
    if tt == Type::Any || et == Type::Any {
        if tt != Type::Any {
            let t = box_arm(ctx, then_end, then_branch, then_val);
            return (t, else_val, Type::Any, true, false);
        }
        if et != Type::Any {
            let e = box_arm(ctx, else_end, else_branch, else_val);
            return (then_val, e, Type::Any, false, true);
        }
        return (then_val, else_val, Type::Any, false, false);
    }
    if let Some(j) = fn_cell_join(
        ctx,
        (then_val, else_val),
        (then_end, else_end),
        (then_branch, else_branch),
    ) {
        return j;
    }
    (then_val, else_val, tt, false, false)
}
