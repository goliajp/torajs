//! The guard on a typed class-accessor read or write: the getter or
//! setter the class declared answers only while the instance is not
//! re-parented and no user write reached its class's prototype chain.

use super::guard::{Guard, split_on_guard};
use super::watch::{touched_slot, watches_class_protos};
use super::{split_join, store_and_join};
use crate::ast::ExprId;
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

/// Whether a typed class-accessor call can be sent off its static
/// path: a re-parent, or a write that can reach a class prototype
/// (`Object.defineProperty(C.prototype, "x", …)`).
pub(crate) fn accessor_guarded(ctx: &LowerCtx<'_>) -> bool {
    watches_class_protos(ctx)
}

/// The guard of an accessor call on the instance `recv`: its class's
/// touched slot when the program watches, its user-proto flag when it
/// re-parents.
fn accessor_guard(ctx: &LowerCtx<'_>, recv: ExprId) -> Guard<'static> {
    Guard {
        touched: watches_class_protos(ctx).then(|| touched_slot(ctx, recv)),
        reparent: ctx.ast.program_reparents,
        shadow: None,
    }
}

/// A typed class-getter read `obj.name` (`fid` the getter body) under
/// the same guard (`accessor_guarded`): a re-parented instance, or one
/// whose class prototype chain was written, reads `name` through the
/// any lane, which walks the chain. `obj_val` is `obj` lowered.
pub(crate) fn guarded_getter(
    ctx: &mut LowerCtx<'_>,
    (eid, obj): (ExprId, ExprId),
    obj_val: Operand,
    name: &str,
    static_read: impl FnOnce(&mut LowerCtx<'_>) -> Operand,
) -> Operand {
    let recv = obj_val;
    let guard = accessor_guard(ctx, obj);
    split_join(ctx, &obj_val, guard, static_read, |ctx| {
        let boxed = ctx.box_to_any(recv);
        crate::ssa_lower_any_member::lower_any_member_read(ctx, eid, boxed, name)
    })
}

/// A typed class-setter write `obj.field = v` under the guard: the
/// instance writes through the any lane, whose set walk finds the
/// chain's setter (or creates the own property). `obj_val` is `obj`
/// lowered; `v` the lowered right-hand side, borrowed.
pub(crate) fn guarded_setter(
    ctx: &mut LowerCtx<'_>,
    (obj, obj_val): (ExprId, Operand),
    field: &str,
    v: Operand,
    static_call: impl FnOnce(&mut LowerCtx<'_>),
) {
    let guard = accessor_guard(ctx, obj);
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
