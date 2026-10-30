//! A field read through a receiver that may hold a generic instance
//! laid out otherwise (`ssa_lower_pass_0_5::generic_views`): a
//! `Box<any>` binding holding a `Box<number>` instance finds a float
//! where its own layout has a boxed value. The read is the any-lane
//! [[Get]] on the instance the receiver holds, brought into the view's
//! slot type as a checked cast: a value the slot cannot hold is a
//! TypeError, never bits read in the wrong layout.

use crate::ast::ExprId;
use crate::ssa::{Operand, Type};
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
    let got = super::emit_get(ctx, obj_val, name);
    let slot = (obj_val, offset);
    let v = super::convert::convert(ctx, &conv, got, field_ty, slot, (name, &shown));
    Some((v, field_ty == Type::Any || field_ty.is_refcounted()))
}
