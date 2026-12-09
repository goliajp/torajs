//! Slot-fit helpers for [`super::ssa_lower_assign_ident`] — "does this
//! value fit the slot, and how do we make it fit". Split out of that
//! file (r381) when the mismatch-message hint pushed it past the
//! 500-line limit; the four functions here answer one question and the
//! rest of that file answers a different one (how an assignment
//! lowers).

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_checked_cast::Admits;

mod any_arr;
mod closure_slot;
mod global;
mod interim_shape_check;
mod views;

use any_arr::coerce_any_into_arr_slot;
pub(crate) use any_arr::{arr_any_slot_takes_any, arr_slot_takes_any, share_any_into_arr_any_slot};
use closure_slot::{any_into_closure_slot, closure_arr_alias, fn_pointer_into_closure_slot};
pub(crate) use closure_slot::{any_into_heap_slot, any_into_pointer_slot, nullish_admitted};
pub(super) use global::coerce_for_global;
pub(crate) use interim_shape_check::{
    interim_check_assign, interim_check_cast, interim_check_pass, interim_check_store,
    interim_elem_fits, interim_gate, interim_hof_elem, interim_shape_check,
};
use views::coerce_arr_views_to_owned;
pub(crate) use views::{copy_views_out, materialize_fresh_views, settle_escaping_views};

/// An `Arr<Substr>` value (a split product, or an alias of one) meeting
/// an `Arr<Str>` slot — a local or global being assigned, a parameter,
/// a setter's value. The views cannot live in that slot — its readers
/// decode owned cells — so the value is converted at the boundary:
/// [`materialize_fresh_views`] for a product the site owns outright,
/// [`copy_views_out`] for one it only borrows (rotation 469, plan-state
/// 468-02 / 469-01; the assignment and call-argument faces of the
/// rotation-468 copy-out rule).
pub(crate) fn arr_views_into_owned_slot(ctx: &LowerCtx<'_>, slot_ty: Type, v_ty: Type) -> bool {
    matches!((slot_ty, v_ty), (Type::Arr(s), Type::Arr(v))
        if ctx.arr_layouts[s.0 as usize] == Type::Str
            && ctx.arr_layouts[v.0 as usize] == Type::Substr)
}

/// A typed array (`Arr<Str>`, `Arr<F64>`, a split product's views …)
/// meeting an `Arr<Any>` slot — an `any[]` annotation, or a `string[]`
/// one the width table widened because its alias class flows into an
/// `any` slot. The block keeps its raw-slot layout and is shared as it
/// is; the slot's kind-aware readers rebox each element on read once
/// the header carries the element kind (`emit_arr_mark_kind`), which
/// is how the binding lane has admitted the same crossing since RFC
/// 20260707 chunk 621. Before this the assignment lanes refused it
/// (`let a: any[] = []; a = typed` died at compile time where bun runs
/// it).
pub(crate) fn arr_typed_into_any_slot(ctx: &LowerCtx<'_>, slot_ty: Type, v_ty: Type) -> bool {
    matches!((slot_ty, v_ty), (Type::Arr(s), Type::Arr(v))
        if ctx.arr_layouts[s.0 as usize] == Type::Any
            && ctx.arr_layouts[v.0 as usize] != Type::Any)
}

/// The share for [`arr_typed_into_any_slot`]. A split product's views
/// never leave their block — the readers behind an `any`-element slot
/// would hand the inline views on — so an `Arr<Substr>` value is copied
/// out as owned strings first; then the block carries its element kind.
fn share_typed_into_any_slot(
    ctx: &mut LowerCtx<'_>,
    v_ty: Type,
    v: Operand,
    value: ExprId,
) -> Operand {
    let v = match v_ty {
        Type::Arr(id) if ctx.arr_layouts[id.0 as usize] == Type::Substr => {
            let owned_ty = Type::Arr(crate::ssa_lower::intern_arr_layout(
                ctx.arr_layouts,
                Type::Str,
            ));
            coerce_arr_views_to_owned(ctx, owned_ty, v_ty, v, value)
        }
        _ => v,
    };
    ctx.emit_arr_mark_kind(&v);
    v
}

pub(super) fn global_coercion_compatible(
    ctx: &LowerCtx<'_>,
    name: &str,
    slot_ty: Type,
    v_ty: Type,
    value: ExprId,
) -> bool {
    v_ty == slot_ty
        || ctx.casts_assigned_obj(name, true, slot_ty, v_ty)
        || subclass_into_base_slot(ctx, (name, true), slot_ty, v_ty, value)
        || arr_views_into_owned_slot(ctx, slot_ty, v_ty)
        || arr_typed_into_any_slot(ctx, slot_ty, v_ty)
        || arr_slot_takes_any(ctx, slot_ty, v_ty).is_some()
        || arr_any_slot_takes_any(ctx, slot_ty, v_ty)
        // chunk 809 — an Any slot admits everything (boxed at the caller)
        || slot_ty == Type::Any
        || (slot_ty == Type::F64 && v_ty == Type::I64)
        || (slot_ty == Type::I64 && v_ty == Type::I32)
        || (slot_ty == Type::I32 && v_ty == Type::I64)
        || slot_ty == Type::Ptr
        || v_ty == Type::Ptr
        || (matches!(slot_ty, Type::I64 | Type::F64) && v_ty == Type::Any)
        || (slot_ty == Type::Str && v_ty == Type::Any)
        || (slot_ty == Type::Str && v_ty == Type::Substr)
        // rotation 630 — a Bool slot takes an `any` value through
        // ToBoolean-shaped unboxing (`__torajs_anyv_to_bool`), the
        // same typed-lane posture as the Number / Str arms above:
        // `let done = false; ({ value, done } = it.next())` over an
        // any-lane iterator result.
        || (slot_ty == Type::Bool && v_ty == Type::Any)
        // L3b #4 — shorter-arity closures fit wider fn-typed slots
        // (see check_local_coercion's Closure arm).
        || (matches!(slot_ty, Type::Closure(_)) && matches!(v_ty, Type::Closure(_)))
        || fn_pointer_into_closure_slot(slot_ty, v_ty)
        || any_into_closure_slot(slot_ty, v_ty)
        || any_into_heap_slot(slot_ty, v_ty)
        || closure_arr_alias(ctx, slot_ty, v_ty)
        || crate::ssa_lower_iface::obj_slot_takes(ctx, slot_ty, v_ty)
}

/// An instance of a subclass meeting a slot its base class annotates
/// (`let b: Base = new Base(); b = new Derived()`): the instance's
/// layout begins with the base's fields and its methods dispatch
/// through its own vtable, so the pointer is stored as it is, the way
/// the declaration lane binds such an initializer.
pub(super) fn subclass_into_base_slot(
    ctx: &LowerCtx<'_>,
    (name, global): (&str, bool),
    slot_ty: Type,
    v_ty: Type,
    value: ExprId,
) -> bool {
    if !matches!((slot_ty, v_ty), (Type::Obj(_), Type::Obj(_))) {
        return false;
    }
    let (Some(base), Some(crate::check::Type::ClassRef(class))) =
        (ctx.binding_ann(name, global), ctx.expr_types.get(&value))
    else {
        return false;
    };
    let mut at = ctx.ast.class_parents.get(class.as_str()).cloned().flatten();
    for _ in 0..ctx.ast.class_parents.len() {
        match at {
            Some(p) if p == base => return true,
            Some(p) => at = ctx.ast.class_parents.get(&p).cloned().flatten(),
            None => return false,
        }
    }
    false
}

pub(super) fn check_local_coercion(
    ctx: &LowerCtx<'_>,
    name: &str,
    snap_ty: Type,
    v_ty: Type,
    value: ExprId,
) {
    if snap_ty == Type::Any && v_ty != Type::Any {
        return;
    }
    let direct_compatible = v_ty == snap_ty
        || (snap_ty == Type::F64 && v_ty == Type::I64)
        || (matches!(snap_ty, Type::I64 | Type::F64) && v_ty == Type::Any)
        || (snap_ty == Type::Str && v_ty == Type::Any)
        || (snap_ty == Type::Bool && v_ty == Type::Any)
        || (snap_ty == Type::Str && v_ty == Type::Substr)
        || arr_views_into_owned_slot(ctx, snap_ty, v_ty)
        || arr_typed_into_any_slot(ctx, snap_ty, v_ty)
        || arr_slot_takes_any(ctx, snap_ty, v_ty).is_some()
        || arr_any_slot_takes_any(ctx, snap_ty, v_ty)
        || crate::ssa_lower_iface::obj_slot_takes(ctx, snap_ty, v_ty)
        || ctx.casts_assigned_obj(name, false, snap_ty, v_ty)
        || subclass_into_base_slot(ctx, (name, false), snap_ty, v_ty, value);
    if direct_compatible {
        return;
    }
    let int_or_ptr_lax = (snap_ty == Type::I64 && v_ty == Type::I32)
        || (snap_ty == Type::I32 && v_ty == Type::I64)
        || snap_ty == Type::Ptr
        || v_ty == Type::Ptr;
    if int_or_ptr_lax {
        return;
    }
    // L3b #4 — a shorter-arity closure fits a wider fn-typed slot
    // (the checker's callback-subtype lattice is the sole admit
    // gate): both are env cells, the call site pushes the SLOT sig's
    // args and the callee reads its own shorter prefix, extra arg
    // registers are simply never read.
    if matches!(snap_ty, Type::Closure(_)) && matches!(v_ty, Type::Closure(_))
        || fn_pointer_into_closure_slot(snap_ty, v_ty)
        || any_into_closure_slot(snap_ty, v_ty)
        || any_into_heap_slot(snap_ty, v_ty)
        || closure_arr_alias(ctx, snap_ty, v_ty)
    {
        return;
    }
    panic!(
        "ssa-lower: assignment to `{name}` mismatch — slot is {snap_ty:?} but value is {v_ty:?}{}",
        mismatch_hint(&snap_ty, &v_ty),
    );
}

/// The advice half of an assignment-mismatch message.
///
/// r381 — this used to be appended unconditionally, so an `any` value
/// meeting a struct slot was told to "use `>>` for integer divide or
/// annotate the slot as the appropriate numeric width". That advice is
/// only true when BOTH sides are numeric and the two widths disagree;
/// everywhere else it sent the reader looking for a division they never
/// wrote. The slot and value types are already named in the message, so
/// saying nothing is the honest tail.
pub(super) fn mismatch_hint(slot: &Type, val: &Type) -> &'static str {
    let numeric = |t: &Type| matches!(t, Type::I64 | Type::I32 | Type::F64);
    if numeric(slot) && numeric(val) {
        "; use `>>` for integer divide or annotate the slot as the appropriate numeric width"
    } else {
        ""
    }
}

pub(super) fn coerce_for_local(
    ctx: &mut LowerCtx<'_>,
    name: &str,
    snap_ty: Type,
    v_ty: Type,
    v: Operand,
    value: ExprId,
) -> Operand {
    if arr_views_into_owned_slot(ctx, snap_ty, v_ty) {
        coerce_arr_views_to_owned(ctx, snap_ty, v_ty, v, value)
    } else if arr_typed_into_any_slot(ctx, snap_ty, v_ty) {
        share_typed_into_any_slot(ctx, v_ty, v, value)
    } else if let Some(kind) = arr_slot_takes_any(ctx, snap_ty, v_ty) {
        coerce_any_into_arr_slot(ctx, snap_ty, kind, v)
    } else if arr_any_slot_takes_any(ctx, snap_ty, v_ty) {
        share_any_into_arr_any_slot(ctx, snap_ty, v, true)
    } else if snap_ty == Type::Any && v_ty != Type::Any {
        // S2.28 (RFC 20260727-dstr-assignment) — the eid-aware box,
        // same as the global lane and the let-init lane: a typed OOB
        // element read (`b = t[i]` past the end) carries the
        // undefined sentinel, and the eid-blind `box_to_any` was
        // boxing its raw bits as a Number (`let b: any = 0;
        // b = t[1];` answered NaN). The expr gate also keeps
        // `undefined` / `null` rhs tags apart, as the global path
        // has since chunk 809. The caller retained a borrowed heap
        // value; a named function's box takes its own stake.
        ctx.box_owned_from_expr(value, v, false)
    } else if fn_pointer_into_closure_slot(snap_ty, v_ty) {
        crate::ssa_lower_call_fn_cell::fn_value_cell(ctx, snap_ty, value, v)
    } else if any_into_closure_slot(snap_ty, v_ty) && nullish_admitted(ctx, value)
        || any_into_heap_slot(snap_ty, v_ty)
    {
        // interim-shape-check: drop once no binding of a heap type is assigned an `any` value
        interim_check_assign(ctx, snap_ty, v);
        any_into_pointer_slot(ctx, snap_ty, v)
    } else if snap_ty == Type::F64 && v_ty == Type::I64 {
        ctx.coerce_to_f64(v)
    } else if let Some(cast) = ctx.checked_cast(
        v,
        snap_ty,
        crate::ssa_lower_checked_cast::CastSlot::Assign,
        crate::ssa_lower_checked_cast::CastScope::Inferred,
        Admits::Exact,
    ) {
        cast
    } else if matches!(snap_ty, Type::I64 | Type::F64) && v_ty == Type::Any {
        crate::boundary_census::note_ty("C2", ctx.f.name.as_str(), Some(value), snap_ty);
        ctx.coerce_any_to_number(v, snap_ty)
    } else if snap_ty == Type::Bool && v_ty == Type::Any {
        crate::boundary_census::note_ty("C2", ctx.f.name.as_str(), Some(value), snap_ty);
        ctx.coerce_to_bool(v)
    } else if snap_ty == Type::Str && v_ty == Type::Any {
        crate::boundary_census::note_ty("C2", ctx.f.name.as_str(), Some(value), snap_ty);
        ctx.coerce_to_str(v, Type::Any)
    } else if snap_ty == Type::Str && v_ty == Type::Substr {
        // Chunk 561 — a Substr view assigned into an owned-Str slot
        // materializes (mirror of materialize_call_args). A fresh view
        // releases after the copy; a borrowed one took no share — an
        // inline view's own count is never read by its drop, so a
        // share-then-release returned its parent's reference twice.
        let cur_block = ctx.cur_block;
        let owned = ctx.f.append_inst(
            cur_block,
            InstKind::call(ctx.intrinsics.substr_to_owned, vec![v]),
            Type::Str,
            None,
        );
        if ctx.expr_transfers_ownership(value) {
            ctx.emit_drop_value(v, Type::Substr);
        }
        Operand::Value(owned)
    } else if let Some(cast) = ctx.cast_assigned_obj(name, false, snap_ty, v) {
        crate::boundary_census::note_ty("K2", ctx.f.name.as_str(), Some(value), snap_ty);
        cast
    } else {
        v
    }
}
