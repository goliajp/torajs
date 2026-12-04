//! An `any` value meeting an array slot, split out of
//! `ssa_lower_assign_slot_fit`.

use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// An `any` value meeting a typed `Arr<T>` slot (`a = o` with `o:
/// any`, in a body no call enters, below): the
/// box is decode-copied into a fresh typed block at the boundary, the
/// crossing the binding lane makes for an `Array<Any>` init under a
/// typed annotation (chunk 698); a non-array, or an element the kind
/// cannot carry, is a catchable TypeError. Answers the target kind.
/// Not for a view-layout slot: an `Arr<Substr>` block holds inline
/// views, which no copy of owned strings can be.
///
/// A slot whose class meets an `any`-annotated binding, or that is
/// handed an `any` value (`s = r`, `r` a split on an `any` receiver), is
/// widened to an `any` element by the width table and takes the cell
/// itself ([`arr_any_slot_takes_any`]), so `s === r` and a write through
/// either is seen through the other. A borrowed rhs reaches this copy
/// only where that seed did not (a body no call enters); the copy then
/// detaches the slot from the source. Pinned by
/// `arr-any-slot-from-any-001`.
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
/// catchable TypeError. `null` and `undefined` are held as they are, in
/// the slot's own spelling of them (the null pointer, the undefined
/// cell): neither an annotation nor an `as` assertion converts them.
/// The box's stake passes into the slot with the cell (a heap box is
/// the cell's pointer); a box the caller `owned` is released on the
/// throw path, where no cell took it.
pub(crate) fn arr_any_slot_takes_any(ctx: &LowerCtx<'_>, slot_ty: Type, v_ty: Type) -> bool {
    matches!(slot_ty, Type::Arr(s) if ctx.arr_layouts[s.0 as usize] == Type::Any)
        && v_ty == Type::Any
}

#[track_caller]
pub(crate) fn share_any_into_arr_any_slot(
    ctx: &mut LowerCtx<'_>,
    slot_ty: Type,
    v: Operand,
    owned: bool,
) -> Operand {
    crate::boundary_census::note("K15", ctx.f.name.as_str(), None, "array-any-slot");
    let fid = ctx
        .fn_table
        .kernel("__torajs_arr_cell_or_nullish_from_any")
        .expect("__torajs_arr_cell_or_nullish_from_any intrinsic missing");
    let cur_block = ctx.cur_block;
    let out = ctx
        .f
        .append_inst(cur_block, InstKind::call(fid, vec![v]), slot_ty, None);
    if owned {
        ctx.emit_throw_check_owned(None, v, Type::Any);
    } else {
        ctx.emit_throw_check(None);
    }
    let b = ctx.cur_block;
    let raw = (ctx.f).append_inst(b, InstKind::PtrToInt(Operand::Value(out)), Type::I64, None);
    let word = crate::ssa_lower_binop_null_undef::undef_or_raw(ctx.f, b, slot_ty, v, raw);
    let held = (ctx.f).append_inst(b, InstKind::IntToPtr(word), slot_ty, None);
    Operand::Value(held)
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
    let fid = ctx
        .fn_table
        .kernel("__torajs_arr_from_any_typed")
        .expect("__torajs_arr_from_any_typed intrinsic missing");
    let cur_block = ctx.cur_block;
    let out = ctx.f.append_inst(
        cur_block,
        InstKind::call(fid, vec![v, Operand::ConstI64(kind)]),
        slot_ty,
        None,
    );
    ctx.emit_throw_check_owned(None, v, Type::Any);
    ctx.emit_drop_value(v, Type::Any);
    Operand::Value(out)
}
