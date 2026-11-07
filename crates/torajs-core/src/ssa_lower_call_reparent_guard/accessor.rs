//! The guard on a typed class-accessor read or write: the getter or
//! setter the class declared answers only while the instance is not
//! re-parented.

use super::guard::{Guard, split_on_guard};
use super::{split_join, store_and_join};
use crate::ast::ExprId;
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

/// A typed class-getter read `obj.name` (`fid` the getter body) under
/// the same guard: a re-parented instance reads `name` through the any
/// lane, which walks its user chain. `obj_val` is already lowered.
pub(crate) fn guarded_getter(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj_val: Operand,
    name: &str,
    static_read: impl FnOnce(&mut LowerCtx<'_>) -> Operand,
) -> Operand {
    let recv = obj_val;
    let guard = Guard {
        touched: None,
        reparent: true,
        shadow: None,
    };
    split_join(ctx, &obj_val, guard, static_read, |ctx| {
        let boxed = ctx.box_to_any(recv);
        crate::ssa_lower_any_member::lower_any_member_read(ctx, eid, boxed, name)
    })
}

/// A typed class-setter write `obj.field = v` under the guard: a
/// re-parented instance writes through the any lane, whose set walk
/// finds its user chain's setter (or creates the own property).
/// `v` is the lowered right-hand side, borrowed.
pub(crate) fn guarded_setter(
    ctx: &mut LowerCtx<'_>,
    obj_val: Operand,
    field: &str,
    v: Operand,
    static_call: impl FnOnce(&mut LowerCtx<'_>),
) {
    let guard = Guard {
        touched: None,
        reparent: true,
        shadow: None,
    };
    let (dyn_blk, static_blk, join_blk) = split_on_guard(ctx, &obj_val, guard);
    ctx.cur_block = static_blk;
    static_call(ctx);
    store_and_join(ctx, None, Operand::ConstI64(0), join_blk);
    ctx.cur_block = dyn_blk;
    // The member write takes the caller's +1 on a heap payload.
    let ty = ctx.operand_ty(&v);
    ctx.emit_owned_result_inc(v, ty);
    let (tag, val) = ctx.box_to_tag_value(v);
    let boxed = ctx.box_to_any(obj_val);
    crate::ssa_lower_assign_member_any::emit_any_member_set(
        ctx, boxed, field, tag, val, &None, false,
    );
    ctx.emit_throw_check(None);
    store_and_join(ctx, None, Operand::ConstI64(0), join_blk);
    ctx.cur_block = join_blk;
}
