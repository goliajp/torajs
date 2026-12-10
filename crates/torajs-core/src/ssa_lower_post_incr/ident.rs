//! `x++` / `++x` on a binding or a mutable global: the step of its
//! slot. Moved out of [`super`].

use super::Step;
use crate::ast::ExprId;
use crate::ssa::GlobalTarget;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_post_incr_len::incr_op_one;

pub(super) fn lower_ident(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    name: String,
    step: Step,
) -> Operand {
    if !ctx.locals.contains_key(&name)
        && let Some(slot_ty) = ctx.globals.get(&name).copied()
    {
        return lower_ident_global(ctx, eid, name, slot_ty, step);
    }
    let info = match ctx.locals.get(&name) {
        Some(i) => *i,
        None => panic!("ssa-lower: post-incr on unknown ident `{name}`"),
    };
    if info.ty == Type::Any {
        return crate::ssa_lower_post_incr_any::lower_any_slot(
            ctx,
            eid,
            Operand::Value(info.slot),
            step,
        );
    }
    if info.ty == Type::BigInt {
        return super::bigint::step_slot(ctx, Operand::Value(info.slot), step, Some(&name));
    }
    numeric_slot(info.ty);
    let cur_block = ctx.cur_block;
    let old = ctx.f.append_inst(
        cur_block,
        InstKind::Load(info.ty, Operand::Value(info.slot), 0),
        info.ty,
        None,
    );
    let (one, op) = incr_op_one(info.ty, step.is_inc);
    let cur_block = ctx.cur_block;
    let new_v = ctx.f.append_inst(
        cur_block,
        InstKind::BinOp(op, Operand::Value(old), one),
        info.ty,
        None,
    );
    ctx.f.append_void(
        cur_block,
        InstKind::Store(Operand::Value(new_v), Operand::Value(info.slot), 0),
    );
    if step.is_prefix {
        Operand::Value(new_v)
    } else {
        Operand::Value(old)
    }
}

fn lower_ident_global(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    name: String,
    slot_ty: Type,
    step: Step,
) -> Operand {
    let cur_block = ctx.cur_block;
    let ptr = ctx.f.append_inst(
        cur_block,
        InstKind::GlobalRef(GlobalTarget::Data(ctx.globals.id(&name))),
        Type::Ptr,
        None,
    );
    if slot_ty == Type::Any {
        return crate::ssa_lower_post_incr_any::lower_any_slot(ctx, eid, Operand::Value(ptr), step);
    }
    if slot_ty == Type::BigInt {
        return super::bigint::step_slot(ctx, Operand::Value(ptr), step, None);
    }
    numeric_slot(slot_ty);
    let cur_block = ctx.cur_block;
    let old = ctx.f.append_inst(
        cur_block,
        InstKind::Load(slot_ty, Operand::Value(ptr), 0),
        slot_ty,
        None,
    );
    let (one, op) = incr_op_one(slot_ty, step.is_inc);
    let cur_block = ctx.cur_block;
    let new_v = ctx.f.append_inst(
        cur_block,
        InstKind::BinOp(op, Operand::Value(old), one),
        slot_ty,
        None,
    );
    ctx.f.append_void(
        cur_block,
        InstKind::Store(Operand::Value(new_v), Operand::Value(ptr), 0),
    );
    if step.is_prefix {
        Operand::Value(new_v)
    } else {
        Operand::Value(old)
    }
}

/// A typed slot steps at its own width. A slot of another type reaches
/// here only when an update through `as any` did not widen its binding
/// to hold an `any` value; that has no lane yet.
fn numeric_slot(ty: Type) {
    assert!(
        matches!(ty, Type::I64 | Type::F64 | Type::I32),
        "not yet supported: an update of a {ty:?} binding through an assertion"
    );
}
