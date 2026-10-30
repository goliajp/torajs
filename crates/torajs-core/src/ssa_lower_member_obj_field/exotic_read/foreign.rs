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
    let slot = (obj_val, offset);
    let v = super::convert::convert(ctx, &conv, got, field_ty, slot, (name, &shown));
    Some((v, field_ty == Type::Any || field_ty.is_refcounted()))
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
