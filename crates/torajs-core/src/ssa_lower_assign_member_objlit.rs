//! RFC 20260714-objlit-accessor blade 2 — the object-literal setter
//! write lane, split out of `ssa_lower_assign_member` (which the arm
//! pushed past the 500-line file limit).
//!
//! The getter read lane is its mirror, in `ssa_lower_member_obj_field`.

use crate::ast::{Expr, ExprId};
use crate::ssa::{BlockId, InstKind, Operand, StructId, Terminator, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_assign_member_any::lower_crossed_assign;

/// RFC 20260714-objlit-accessor blade 2 — `o.b = v` where the literal
/// declared `set b(v) { ... }`. The setter closure sits in the layout
/// under `__setter_b`; invoke it with the receiver (blade 1's
/// `(__env, __this, ...user)` ABI) and evaluate to the assigned value,
/// as a plain Store would. Sound by construction — the accessor is a
/// field of the receiver's own type, not something reverse-looked-up
/// from a structurally-equal alias (RFC §2.1).
pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj_val: Operand,
    sid: StructId,
    field: &str,
    value: ExprId,
) -> Option<Operand> {
    let slot = format!("__setter_{field}");
    let layout = &ctx.struct_layouts[sid.0 as usize];
    let Some((idx, ty)) = layout
        .iter()
        .enumerate()
        .find_map(|(i, (fname, fty))| (*fname == slot).then_some((i, *fty)))
    else {
        let getter = format!("__getter_{field}");
        let getter_only = layout.iter().any(|(n, _)| *n == getter);
        return getter_only.then(|| lower_getter_only(ctx, eid, obj_val, field, value));
    };
    let Type::Closure(sig_id) = ty else {
        return None;
    };
    let recv = assigned_recv(ctx, eid);
    // the run-time copy of a spread holds the accessor itself
    if let Some(obj) = recv
        && ctx.crossed_recv(obj, Some(&slot))
    {
        return Some(lower_crossed_assign(
            ctx,
            (eid, obj),
            (obj_val, sid),
            field,
            value,
        ));
    }
    let offset = crate::ssa_lower::OBJ_HEADER_SIZE + idx as u64 * 8;
    // §13.15.2 step 1.e / §6.2.5.6 — the right-hand side is evaluated
    // ONCE, before PutValue reaches [[Set]] and reads the setter out of
    // the slot. The same operand is the setter's argument and the
    // assignment's value (not whatever the setter body returned), laid
    // out as the setter's parameter like any indirect call's argument.
    let expected = ctx.fn_sigs[sig_id.0 as usize].0.first().copied();
    let setter = recv.and_then(|r| setter_ty(ctx.expr_types.get(&r)?, &slot));
    let op = ctx.lower_indirect_arg(value, expected.as_ref(), (setter, 0));
    let lane = crate::ssa_lower_call_struct_method_dispatch::objlit_slot::emit_setter_call;
    let deleted = crate::ssa_lower_member_obj_field::deleted_accessor::reaches(ctx, field);
    let done = deleted.then(|| store_if_gone(ctx, obj_val, field, op));
    lane(ctx, recv, obj_val, (offset, sig_id), (op, value));
    if let Some(done) = done {
        let blk = ctx.cur_block;
        ctx.f.set_term(blk, Terminator::Br(done));
        ctx.cur_block = done;
    }
    // The setter borrowed the value; the assignment's consumer gets the
    // owned stake (a fresh rhs transfers its own, a borrowed one is inc'd).
    let transfers = ctx.expr_transfers_ownership(value);
    let ty = ctx.operand_ty(&op);
    Some(crate::ssa_lower_assign_member::finish_assign_value(
        ctx, eid, op, ty, transfers,
    ))
}

/// The checked type of the setter slot `slot` of an object literal's
/// type `recv`.
fn setter_ty<'t>(recv: &'t crate::check::Type, slot: &str) -> Option<&'t crate::check::Type> {
    let crate::check::Type::Struct(fields) = recv else {
        return None;
    };
    fields.iter().find(|(k, _)| *k == slot).map(|(_, t)| t)
}

/// The receiver of the member assignment `eid` (`obj` of `obj.f = v`).
fn assigned_recv(ctx: &LowerCtx<'_>, eid: ExprId) -> Option<ExprId> {
    let Expr::Assign { target, .. } = ctx.ast.get_expr(eid) else {
        return None;
    };
    match ctx.ast.get_expr(*target) {
        Expr::Member { obj, .. } => Some(*obj),
        _ => None,
    }
}

/// The store of `op` over the accessor member `field` of `obj_val`
/// once a delete removed it: §10.1.9.2 [[Set]] finds no own accessor,
/// so OrdinarySetWithOwnDescriptor creates (or writes) an ordinary
/// data property instead of running the old setter. The any-lane leg
/// takes its own stake in the payload, as the setter borrows it.
/// Leaves `cur_block` where the member is still the accessor and
/// answers the join both arms reach.
fn store_if_gone(ctx: &mut LowerCtx<'_>, obj_val: Operand, field: &str, op: Operand) -> BlockId {
    let gone =
        crate::ssa_lower_member_obj_field::deleted_accessor::branch_gone(ctx, obj_val, field);
    let done = ctx.f.add_block();
    ctx.cur_block = gone.gone_blk;
    let (tag, val) = match (ctx.operand_ty(&op), op) {
        (Type::Ptr, Operand::Value(_)) => (Operand::ConstI64(4), op),
        _ => ctx.box_to_tag_value(op),
    };
    let strict = !crate::ssa_lower_set_flavor::cur_fn_is_sloppy(ctx);
    let args = vec![
        obj_val,
        gone.name_str,
        tag,
        val,
        Operand::ConstI64(i64::from(strict)),
    ];
    let leg = ctx.intrinsics.obj_field_set_exotic;
    ctx.f
        .append_inst(ctx.cur_block, InstKind::Call(leg, args), Type::I64, None);
    ctx.emit_throw_check(None);
    let blk = ctx.cur_block;
    ctx.f.set_term(blk, Terminator::Br(done));
    ctx.cur_block = gone.own_blk;
    done
}

/// `o.p = v` where the literal declared `get p()` and no setter:
/// §10.1.9.2 OrdinarySetWithOwnDescriptor step 3 answers false
/// (the accessor's [[Set]] is undefined), and §6.2.5.6 PutValue turns
/// that false into a TypeError in strict code only. The literal's own
/// type carries the accessor, so the answer is known here: strict code
/// raises after the rhs evaluates, sloppy code evaluates the rhs and
/// writes nothing. The assignment's value is the rhs either way.
fn lower_getter_only(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj_val: Operand,
    field: &str,
    value: ExprId,
) -> Operand {
    let op = ctx.lower_expr(value);
    let deleted = crate::ssa_lower_member_obj_field::deleted_accessor::reaches(ctx, field);
    let done = deleted.then(|| store_if_gone(ctx, obj_val, field, op));
    let transfers = ctx.expr_transfers_ownership(value);
    let ty = ctx.operand_ty(&op);
    if !crate::ssa_lower_set_flavor::cur_fn_is_sloppy(ctx) {
        // the throw makes the value unobservable: an owned rhs drops
        // before the raise, and the fall-through is never reached
        if transfers && ty.is_refcounted() {
            ctx.emit_drop_value(op, ty);
        }
        let raiser = ctx.intrinsics.throw_readonly_assign;
        let blk = ctx.cur_block;
        ctx.f.append_void(blk, InstKind::Call(raiser, vec![]));
        ctx.emit_throw_check(None);
    }
    if let Some(done) = done {
        let blk = ctx.cur_block;
        ctx.f.set_term(blk, Terminator::Br(done));
        ctx.cur_block = done;
    }
    crate::ssa_lower_assign_member::finish_assign_value(ctx, eid, op, ty, transfers)
}
