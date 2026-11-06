//! The module-global write lanes of [`super`] — a store into a
//! module-level data global's slot, and the sloppy write to an
//! undeclared name that lands on the global object. Split out at the
//! 500-line limit; a child module reaches the parent's private items
//! directly.

use super::borrow::apply_borrow_rc_inc;
use super::lower_assign_rhs;
use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_assign_slot_fit::{
    coerce_for_global, global_coercion_compatible, mismatch_hint,
};

/// §9.1.1.4.6 SetMutableBinding, sloppy — the write lands on the
/// global object, and the assignment still answers the value it wrote
/// (§13.15.2 step 5). The kernel mints the singleton if it has to;
/// that is the one operation in this family that does.
pub(super) fn lower_global_ident_set(ctx: &mut LowerCtx<'_>, name: &str, value: ExprId) -> Operand {
    let v = ctx.lower_expr(value);
    let boxed = ctx.box_to_any(v);
    let name_str = ctx.intern_string_literal(name);
    let f = ctx.intrinsics.global_ident_set;
    let cur_block = ctx.cur_block;
    let out = ctx.f.append_inst(
        cur_block,
        InstKind::Call(f, vec![Operand::Value(name_str), boxed]),
        Type::Any,
        None,
    );
    ctx.emit_throw_check(None);
    Operand::Value(out)
}

pub(super) fn lower_global_assign(
    ctx: &mut LowerCtx<'_>,
    name: String,
    slot_ty: Type,
    value: ExprId,
) -> Operand {
    // Every refcounted slot rides drop-old/store-new. No heap cell
    // moves under its own methods (an array grows its spilled data
    // buffer, a Map / Set its table, a Date / RegExp / Promise / weak
    // collection mutates in place), so reassignment needs no slot
    // writeback: load the old value, store the new, release the old.
    let drop_old_slot = slot_ty.is_refcounted();
    crate::ssa_lower_binop::str_check::defer_rhs(ctx, &name, value);
    let v = lower_assign_rhs(ctx, slot_ty, value, (&name, true));
    crate::ssa_lower_assign::run_store_check(ctx, value, &v);
    // Chunk 558 — mutable Str globals; chunk 730 (RFC
    // 20260709-closure-global) — mutable Closure globals ride the
    // same sequence (a fresh `(x) => ...` rhs is an owned env mint
    // and transfers; strings have no in-place mutation methods and a
    // closure's env is opaque to user code, so the K.6 writeback
    // concern exists for neither). RHS lowers FIRST (`g = g + "x"`
    // reads the old slot value); borrow-shaped rhs (Member / Index /
    // unmoved Ident, including reads of another global slot) takes +1
    // since the slot and the rhs home share ownership. Then
    // load-old → store-new → drop-old; self-assign `g = g` is safe
    // because the borrow inc lands before the old value's dec.
    let v_ty = ctx.operand_ty(&v);
    // A view into a Str slot is copied out below and takes no share
    // (an inline view's own count is never read by its drop).
    if drop_old_slot && !(slot_ty == Type::Str && v_ty == Type::Substr) {
        apply_borrow_rc_inc(ctx, &v, value);
    }
    if !global_coercion_compatible(ctx, &name, slot_ty, v_ty, value) {
        panic!(
            "ssa-lower: assignment to global `{name}` mismatch — slot is {slot_ty:?} but value is {v_ty:?}{}",
            mismatch_hint(&slot_ty, &v_ty),
        );
    }
    // a view stored into a string global is copied out over the old
    // value (`view::store_view`)
    if slot_ty == Type::Str && v_ty == Type::Substr {
        let ptr = global_ref(ctx, &name);
        let owned = super::view::store_view(ctx, ptr, v, value);
        mark_for_ns_cell(ctx, &name, &owned);
        let site = crate::ssa_lower_stmt_let_decl_global::BindSite::WriteAssigned;
        crate::ssa_lower_stmt_let_decl_global::emit_script_global_var_bind(
            ctx, &name, slot_ty, ptr, site,
        );
        crate::ssa_lower_binop::str_check::emit_deferred(ctx);
        return owned;
    }
    // Chunk 809 — a concrete rhs boxes into the Any slot (the borrow
    // inc above, or a named function's box, supplies the stake the
    // slot takes; expr-aware so undefined/null keep their tags).
    let v = if slot_ty == Type::Any && v_ty != Type::Any {
        ctx.box_owned_from_expr(value, v, false)
    } else {
        coerce_for_global(ctx, &name, slot_ty, v_ty, v, value)
    };
    mark_for_ns_cell(ctx, &name, &v);
    let ptr = global_ref(ctx, &name);
    // The `x = x` the `var` hoist mints for an init-less eval /
    // Script `var` stores nothing the program meant, so over an
    // existing property the property's value is the binding's; any
    // other store IS the value (`BindSite`).
    let site = if matches!(ctx.ast.get_expr(value), Expr::Ident(n) if *n == name) {
        crate::ssa_lower_stmt_let_decl_global::BindSite::Write
    } else {
        crate::ssa_lower_stmt_let_decl_global::BindSite::WriteAssigned
    };
    if drop_old_slot {
        let cur_block = ctx.cur_block;
        let old = ctx.f.append_inst(
            cur_block,
            InstKind::Load(slot_ty, Operand::Value(ptr), 0),
            slot_ty,
            None,
        );
        let cur_block = ctx.cur_block;
        ctx.f
            .append_void(cur_block, InstKind::Store(v, Operand::Value(ptr), 0));
        ctx.emit_drop_value(Operand::Value(old), slot_ty);
        // A synthesized implicit global's property is created by the
        // write (RFC 20260912-global-var-cell, `BindSite`).
        crate::ssa_lower_stmt_let_decl_global::emit_script_global_var_bind(
            ctx, &name, slot_ty, ptr, site,
        );
        crate::ssa_lower_binop::str_check::emit_deferred(ctx);
        return v;
    }
    let cur_block = ctx.cur_block;
    ctx.f
        .append_void(cur_block, InstKind::Store(v, Operand::Value(ptr), 0));
    crate::ssa_lower_stmt_let_decl_global::emit_script_global_var_bind(
        ctx, &name, slot_ty, ptr, site,
    );
    crate::ssa_lower_binop::str_check::emit_deferred(ctx);
    let cur_block = ctx.cur_block;
    let r = ctx.f.append_inst(
        cur_block,
        InstKind::Load(slot_ty, Operand::Value(ptr), 0),
        slot_ty,
        None,
    );
    Operand::Value(r)
}

/// A namespace object's field over the global `name` is a cell that
/// boxes the slot as it stands, so an array stored there describes its
/// elements as the declaration's store does.
fn mark_for_ns_cell(ctx: &mut LowerCtx<'_>, name: &str, v: &Operand) {
    if ctx.scans.ns_field_bindings.contains(name) {
        ctx.emit_arr_mark_kind(v);
    }
}

fn global_ref(ctx: &mut LowerCtx<'_>, name: &str) -> crate::ssa::ValueId {
    let cur_block = ctx.cur_block;
    ctx.f.append_inst(
        cur_block,
        InstKind::GlobalRef(name.to_string()),
        Type::Ptr,
        None,
    )
}
