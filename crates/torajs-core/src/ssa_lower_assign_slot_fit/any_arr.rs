//! An `any` value meeting an array slot, split out of
//! `ssa_lower_assign_slot_fit`.

use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// An `any` value meeting a typed `Arr<T>` slot (`a = o` with `o:
/// any`, a split on an `any` receiver rebound into a `string[]`): the
/// box is decode-copied into a fresh typed block at the boundary, the
/// crossing the binding lane makes for an `Array<Any>` init under a
/// typed annotation (chunk 698); a non-array, or an element the kind
/// cannot carry, is a catchable TypeError. Answers the target kind.
/// Not for a view-layout slot: an `Arr<Substr>` block holds inline
/// views, which no copy of owned strings can be.
///
/// A slot whose class meets an `any`-annotated binding is widened to
/// an `any` element by the width table and takes the cell itself
/// ([`arr_any_slot_takes_any`]), so a borrowed rhs reaches this copy
/// only when its `any` type is the checker's alone (an unannotated
/// binding holding a split on an `any` receiver). The copy then
/// detaches the slot from the source — a later write to the source is
/// not seen through the slot, and the two are not `===` — where the
/// runtime semantics share one array; the alternative was the
/// compile-time refusal this replaces. Pinned by
/// `arr-any-slot-from-any-002`.
pub(crate) fn arr_slot_takes_any(ctx: &LowerCtx<'_>, slot_ty: Type, v_ty: Type) -> Option<i64> {
    let Type::Arr(s) = slot_ty else {
        return None;
    };
    if v_ty != Type::Any {
        return None;
    }
    let elem = ctx.arr_layouts[s.0 as usize];
    if elem == Type::Any || elem == Type::Substr {
        return None;
    }
    crate::ssa_lower_stmt_let_decl_convert::arr_elem_kind_const(&elem)
}

/// An `any` value meeting an `Arr<Any>` slot (`a = o` with `a: any[]`,
/// or a `string[]` slot the width table widened): the boxed array cell
/// is shared as it is — an ANY-flavor block or a kind-marked typed one,
/// both of which the slot's readers decode — and a non-array is a
/// catchable TypeError. The box's stake passes into the slot with the
/// cell (a heap box is the cell's pointer).
pub(crate) fn arr_any_slot_takes_any(ctx: &LowerCtx<'_>, slot_ty: Type, v_ty: Type) -> bool {
    matches!(slot_ty, Type::Arr(s) if ctx.arr_layouts[s.0 as usize] == Type::Any)
        && v_ty == Type::Any
}

pub(super) fn share_any_into_arr_any_slot(
    ctx: &mut LowerCtx<'_>,
    slot_ty: Type,
    v: Operand,
) -> Operand {
    let fid = *ctx
        .fn_table
        .get("__torajs_arr_cell_from_any")
        .expect("__torajs_arr_cell_from_any intrinsic missing");
    let cur_block = ctx.cur_block;
    let out = ctx
        .f
        .append_inst(cur_block, InstKind::Call(fid, vec![v]), slot_ty, None);
    ctx.emit_throw_check(None);
    Operand::Value(out)
}

/// The copy for [`arr_slot_takes_any`]. The box's stake — the borrow
/// inc the assignment took, or a fresh temp's own — is released once
/// the copy holds its own shares.
pub(super) fn coerce_any_into_arr_slot(
    ctx: &mut LowerCtx<'_>,
    slot_ty: Type,
    kind: i64,
    v: Operand,
) -> Operand {
    let fid = *ctx
        .fn_table
        .get("__torajs_arr_from_any_typed")
        .expect("__torajs_arr_from_any_typed intrinsic missing");
    let cur_block = ctx.cur_block;
    let out = ctx.f.append_inst(
        cur_block,
        InstKind::Call(fid, vec![v, Operand::ConstI64(kind)]),
        slot_ty,
        None,
    );
    ctx.emit_throw_check(None);
    ctx.emit_drop_value(v, Type::Any);
    Operand::Value(out)
}
