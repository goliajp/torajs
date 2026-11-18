//! A field read through a receiver that may hold a generic instance
//! laid out otherwise (`ssa_lower_pass_0_5::generic_views`): a
//! `Box<any>` binding holding a `Box<number>` instance finds a float
//! where its own layout has a boxed value. The read is the any-lane
//! [[Get]] on the instance the receiver holds, brought into the view's
//! slot type as a checked cast: a value the slot cannot hold is a
//! TypeError, never bits read in the wrong layout.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// The read of the field `name` (slot at `offset`, type `field_ty`)
/// through `obj` when `obj` is such a view and the field one it reads
/// by name, and whether the value is owned; `None` when the field
/// reads typed.
pub(crate) fn view_read(
    ctx: &mut LowerCtx<'_>,
    obj: ExprId,
    obj_val: Operand,
    (offset, field_ty): (u64, Type),
    name: &str,
) -> Option<(Operand, bool)> {
    if !ctx.ambiguous_recv_field(obj, name) {
        return None;
    }
    let (conv, shown) = super::convert::conversion(ctx, Some(obj), name, field_ty)?;
    let got = view_get(ctx, obj_val, name);
    // a crossing may lay the field out elsewhere; a view keeps the offset
    let at = (!ctx.crossed_recv(obj, Some(name))).then_some(offset);
    let slot = (obj_val, at);
    let v = super::convert::convert(ctx, &conv, got, field_ty, slot, (name, &shown));
    Some((v, field_ty == Type::Any || field_ty.is_refcounted()))
}

/// [`view_read`] for the member read `eid`. Through a receiver that
/// may hold an instance of another class, a read the checker typed
/// `any` answers the [[Get]] as it is: an any-lane write can leave the
/// instance's own slot holding a value of another type
/// (`shadow_read::mistyped`), which a cast into the slot type would
/// refuse. A generic view keeps its cast.
pub(crate) fn member(
    ctx: &mut LowerCtx<'_>,
    (eid, obj): (ExprId, ExprId),
    obj_val: Operand,
    slot: (u64, Type),
    name: &str,
) -> Option<(Operand, bool)> {
    let mistyped = crate::ssa_lower_member_obj_field::shadow_read::mistyped;
    let crossed = ctx.crossed_recv(obj, Some(name));
    // an optional `number` member a write can shadow reads as the read
    // at its offset does, the sidecar's value as it is
    let shadowed = crate::ssa_lower_member_obj_field::shadow_read::applies;
    let any = crossed
        && (mistyped(ctx, (eid, obj), name, slot.1) || shadowed(ctx, Some(obj), name, slot.1));
    if crossed
        && ctx.struct_recv(obj, name)
        && (any || super::convert::conversion(ctx, Some(obj), name, slot.1).is_some())
    {
        return Some(super::shape_guard::guarded(
            ctx,
            (obj, obj_val),
            slot,
            name,
            any,
        ));
    }
    if any {
        return Some((view_get(ctx, obj_val, name), true));
    }
    view_read(ctx, obj, obj_val, slot, name)
}

/// The field `name` (a slot of type `field_ty` in the receiver's own
/// layout) of the instance `obj_val`, read by name and brought into the
/// slot type as [`view_read`] brings it, owned or Copy.
pub(crate) fn read_by_name(
    ctx: &mut LowerCtx<'_>,
    obj_val: Operand,
    field_ty: Type,
    name: &str,
) -> Option<Operand> {
    let (conv, shown) = super::convert::conversion(ctx, None, name, field_ty)?;
    let got = view_get(ctx, obj_val, name);
    let slot = (obj_val, None::<u64>);
    Some(super::convert::convert(
        ctx,
        &conv,
        got,
        field_ty,
        slot,
        (name, &shown),
    ))
}

/// The any-lane [[Get]] of `name` on the instance `obj_val`, owned:
/// the same lane as the typed read's slow leg, called on the boxed cell
/// here rather than through that leg. The leg is reached only behind
/// the exotic-field bit, and both the link judgment (which stubs it in
/// a program that never raises the bit) and heap-to-stack promotion
/// (which drops it on a cell that never escapes) take that as given;
/// a view's read runs on every instance.
pub(crate) fn view_get(ctx: &mut LowerCtx<'_>, obj_val: Operand, name: &str) -> Operand {
    let recv = ctx.box_to_any(obj_val);
    let key = Operand::Value(ctx.intern_string_literal(name));
    let get = ctx.intrinsics.any_member_get_with_receiver;
    let call = InstKind::Call(get, vec![recv, key, recv]);
    let got = ctx.f.append_inst(ctx.cur_block, call, Type::Any, None);
    ctx.emit_throw_check(None);
    Operand::Value(got)
}

/// `o.name` where `o`'s type declares the getter `get name()` and `o`
/// may be the run-time copy of a spread, which holds the accessor
/// itself rather than its function in a slot: the any-lane [[Get]]
/// runs it, and its answer crosses into the getter's return type.
pub(crate) fn open_getter(
    ctx: &mut LowerCtx<'_>,
    obj: ExprId,
    obj_val: Operand,
    sid: crate::ssa::StructId,
    name: &str,
) -> Option<Operand> {
    if ctx.ast.no_crossing() {
        return None;
    }
    let slot = format!("__getter_{name}");
    if !ctx.crossed_recv(obj, Some(&slot)) {
        return None;
    }
    let layout = &ctx.struct_layouts[sid.0 as usize];
    let Some((_, Type::Closure(sig))) = layout.iter().find(|(k, _)| *k == *slot) else {
        return None;
    };
    let ret = ctx.fn_sigs[sig.0 as usize].1;
    read_by_name(ctx, obj_val, ret, name)
}
