//! A Substr view assigned into a string slot. The slot holds an owned
//! Str, so the view's code units are copied out; `str_assign_view`
//! takes the slot's old value with the view and answers the cell to
//! store, written over the old one when nobody else holds it, so a
//! loop that keeps overwriting one slot with short fields stops paying
//! an allocation and a free per store. Only a statement-position
//! assignment takes this lane: elsewhere an operand read earlier in the
//! same expression may borrow the old cell without a share.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;

/// Store the copy of `view` into the string slot at `ptr`, handing the
/// slot's old value over to `str_assign_view`. A fresh view is released
/// after the copy; a borrowed one took no share. Answers the stored
/// value.
pub(super) fn store_view(
    ctx: &mut LowerCtx<'_>,
    ptr: ValueId,
    view: Operand,
    value: ExprId,
) -> Operand {
    let cur_block = ctx.cur_block;
    let old = ctx.f.append_inst(
        cur_block,
        InstKind::Load(Type::Str, Operand::Value(ptr), 0),
        Type::Str,
        None,
    );
    let assign = ctx.intrinsics.exec_record.str_assign_view;
    let owned = ctx.f.append_inst(
        cur_block,
        InstKind::Call(assign, vec![Operand::Value(old), view]),
        Type::Str,
        None,
    );
    let owned = Operand::Value(owned);
    ctx.f
        .append_void(cur_block, InstKind::Store(owned, Operand::Value(ptr), 0));
    if ctx.expr_transfers_ownership(value) {
        ctx.emit_drop_value(view, Type::Substr);
    }
    owned
}

/// [`store_view`] into the string local `name`, when the slot owns its
/// old value — the case the general local lane releases it in. `None`
/// when the right side moved the old value out, which leaves nothing to
/// hand over.
pub(super) fn store_view_local(
    ctx: &mut LowerCtx<'_>,
    name: &str,
    view: Operand,
    value: ExprId,
) -> Option<Operand> {
    let info = *ctx.locals.get(name)?;
    let is_boxed = ctx.boxed_noncopy_lets.contains(name);
    if info.moved && !is_boxed {
        return None;
    }
    let owned = store_view(ctx, info.slot, view, value);
    super::finish_local_store(ctx, name, is_boxed);
    Some(owned)
}

/// [`store_view`] into the string global `name`, when `v` is a view
/// and the slot holds a string. `None` otherwise.
pub(super) fn store_view_global(
    ctx: &mut LowerCtx<'_>,
    name: &str,
    slot_ty: Type,
    v_ty: Type,
    v: Operand,
    value: ExprId,
) -> Option<Operand> {
    if !(slot_ty == Type::Str && v_ty == Type::Substr) {
        return None;
    }
    let ptr = super::global::global_ref(ctx, name);
    let owned = store_view(ctx, ptr, v, value);
    super::global::mark_for_ns_cell(ctx, name, &owned);
    let site = crate::ssa_lower_stmt_let_decl_global::BindSite::WriteAssigned;
    super::global::finish_store(ctx, name, slot_ty, ptr, site);
    Some(owned)
}
