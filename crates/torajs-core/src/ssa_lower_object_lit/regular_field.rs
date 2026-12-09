//! One plain `name: value` member of an object literal: its value
//! lowered, and the share the field owes when the value is a borrow.
//! Moved out of [`super`] whole.

use super::any_slot;
use super::declared;
use crate::ast::{Expr, ExprId, PropKey};
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;

#[allow(clippy::too_many_arguments)] // one member's lowering, all of it borrowed state
pub(super) fn lower_regular_field(
    ctx: &mut LowerCtx<'_>,
    name: &PropKey,
    eid: ExprId,
    declared_field_ty: Option<Type>,
    owner_ann: Option<&str>,
    field_tys: &mut Vec<(PropKey, Type)>,
    field_vals: &mut Vec<Operand>,
    parked: &mut Vec<usize>,
) {
    pin_field_layout(ctx, name, eid, declared_field_ty, owner_ann);
    let v = ctx.lower_expr(eid);
    ctx.let_declared_obj_layout = None;
    note_any_into_scalar(ctx, eid, &v, declared_field_ty);
    let cast = match (declared_field_ty, owner_ann) {
        (Some(slot), Some(owner)) => declared::cast_member(ctx, (eid, v), slot, (owner, name)),
        _ => None,
    };
    if let Some(c) = cast {
        let ty = ctx.operand_ty(&c);
        parked.push(ctx.push_throw_temp(c, ty));
        return place(name, ty, c, field_tys, field_vals);
    }
    let v = fit_heap_slot(ctx, v, declared_field_ty);
    let v = any_slot::box_heap_value(ctx, eid, v, declared_field_ty);
    let view_slot = any_slot::view_slot(ctx, eid, declared_field_ty);
    if let Some(owned) = ctx.substr_into_slot(eid, v, view_slot) {
        let ty = ctx.operand_ty(&owned);
        parked.push(ctx.push_throw_temp(owned, ty));
        return place(name, ty, owned, field_tys, field_vals);
    }
    if let Some((op, ty)) = ctx.throw_temp_of(eid, &v) {
        parked.push(ctx.push_throw_temp(op, ty));
    }
    let ty = ctx.operand_ty(&v);
    let needs_inc = owes_share(ctx, eid, ty);
    // No consume on the else side: every shape reaching it is a no-op
    // for the move-walk (Copy binding / already-moved Ident / non-Ident
    // expr).
    if needs_inc {
        // Type-aware: an Any-flavored operand is a NaN-box whose raw
        // header inc the rc_inc cell gate silently skips — the share
        // must go through the payload-gated any_box_rc_inc instead
        // (immediates stay no-ops). Raw inc kept for plain heap types.
        ctx.emit_owned_result_inc(v, ty);
    }
    place(name, ty, v, field_tys, field_vals);
}

/// Census of an `any` value stored into a declared scalar field.
fn note_any_into_scalar(
    ctx: &LowerCtx<'_>,
    eid: ExprId,
    v: &Operand,
    declared_field_ty: Option<Type>,
) {
    if let Some(slot @ (Type::F64 | Type::I64 | Type::Str | Type::Bool)) = declared_field_ty
        && ctx.operand_ty(v) == Type::Any
    {
        crate::boundary_census::note_ty("C8", ctx.f.name.as_str(), Some(eid), slot);
    }
}

/// A single-family heap field (a `Map`, a `Date`, ...) takes an `any`
/// value as an assignment to it does.
fn fit_heap_slot(ctx: &mut LowerCtx<'_>, v: Operand, declared_field_ty: Option<Type>) -> Operand {
    match declared_field_ty {
        Some(slot)
            if crate::ssa_lower_assign_slot_fit::any_into_heap_slot(slot, ctx.operand_ty(&v)) =>
        {
            // interim-shape-check: drop once no object literal member of a heap type is given an
            // `any` value
            crate::ssa_lower_assign_slot_fit::interim_check_store(ctx, slot, v);
            crate::ssa_lower_assign_slot_fit::any_into_pointer_slot(ctx, slot, v)
        }
        _ => v,
    }
}

/// Forward the declared struct layout to a nested ObjectLit field
/// value (see `lower_field_entries`).
fn pin_field_layout(
    ctx: &mut LowerCtx<'_>,
    name: &PropKey,
    eid: ExprId,
    declared_field_ty: Option<Type>,
    owner_ann: Option<&str>,
) {
    if let Some(slot) = declared_field_ty
        && ctx.pins_declared(slot, eid)
    {
        let ann = owner_ann.and_then(|o| declared::field_ann(ctx, o, name));
        ctx.pin_declared(
            crate::check_assignable::lit_pin::LitSite::ObjectField,
            slot,
            ann.as_deref(),
            eid,
        );
    }
}

/// Whether the field owes an extra share of the value `eid` lowered to:
/// a refcounted value read as a borrow.
fn owes_share(ctx: &LowerCtx<'_>, eid: ExprId, ty: Type) -> bool {
    // Peel value-transparent `As` wrappers (and a comma's discarded
    // left operand) before judging borrow-ness: `lower_as_cast` is
    // identity for an Any-typed source (the borrow rides through the
    // cast), a fresh immediate box for a primitive (whose inc is a
    // payload-gated no-op), and a bare pass-through for a heap source —
    // in every shape the inner read decides whether the field owes an
    // extra share. Without the peel a borrowed box behind `as any`
    // (`{value: src[i] as any, done: false}`) was stored bare while the
    // struct drop walk released it as an owned child.
    let src_eid = crate::ssa_lower_return_borrow::peel_passthrough(ctx.ast, eid);
    ty.is_refcounted()
        && match ctx.ast.get_expr(src_eid) {
            // An Ident read is a BORROW off its slot unless the local
            // was moved — and a name that is not a local at all (a
            // promoted module global read from a method / fn body) has
            // no move semantics, so the field share must inc too (a
            // static cell's inc is flag-gated to a no-op, so the `true`
            // arm is safe for interned singletons).
            //
            // A BORROWED binding has no stake to transfer, whatever
            // its `moved` flag says: the closure-capture preamble
            // registers its bindings `moved: true` at birth (so the
            // fn-exit drop walk skips them — the env owns the stake);
            // reading that as "already transferred into this field"
            // would bare-store the env's reference for the struct drop
            // walk to release.
            //
            // An escape-BOXED binding in its owning frame reads
            // through the box, so the load answers the box's payload
            // as a borrow while the frame exit still releases the
            // whole box — the field owes its own share. The
            // capture-box preamble registers exactly `moved: true,
            // borrowed: false`, which the two clauses above would read
            // as "already transferred". Twin of the return-statement
            // rule — same fact, other consumer.
            Expr::Ident(name) => {
                ctx.locals
                    .get(name)
                    .map(|info| info.borrowed || !info.moved)
                    .unwrap_or(true)
                    || ctx.boxed_noncopy_lets.contains(name)
            }
            Expr::UndefSlot(_) | Expr::Member { .. } | Expr::Index { .. } => true,
            // Hoisted regex-literal singleton (fn-scope LICM) — the
            // field takes a share; see apply_borrow_rc_inc mirror.
            Expr::Regex { .. } => true,
            _ => ctx.join_is_borrow(src_eid),
        }
}

/// The member `name` set to `v` of type `ty`, a later spelling of a
/// name replacing the earlier one in place.
pub(crate) fn place(
    name: &PropKey,
    ty: Type,
    v: Operand,
    field_tys: &mut Vec<(PropKey, Type)>,
    field_vals: &mut Vec<Operand>,
) {
    if let Some(pos) = field_tys.iter().position(|(k, _)| k == name) {
        field_tys[pos] = (name.clone(), ty);
        field_vals[pos] = v;
    } else {
        field_tys.push((name.clone(), ty));
        field_vals.push(v);
    }
}
