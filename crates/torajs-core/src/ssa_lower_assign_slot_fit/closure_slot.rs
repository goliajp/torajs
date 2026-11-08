//! What a fn-typed slot takes besides a closure of its own type,
//! split out of `ssa_lower_assign_slot_fit`.

use crate::ast::ExprId;
use crate::ssa::Type;

/// An `any` value stored into a fn-typed binding (`n = raw`): the
/// checked cast takes the closure cell out of the box, as the let
/// initializer's lane does. The checker joins the binding to the
/// boxed-entry census wherever the value's face can differ from the
/// slot's, so its calls unbox per the stored value's own face.
pub(super) fn any_into_closure_slot(slot_ty: Type, v_ty: Type) -> bool {
    matches!(slot_ty, Type::Closure(_)) && v_ty == Type::Any
}

/// An `any` value meeting a slot of a single-family heap type other than
/// a function (a `Map`, a `Date`, a `Promise`, ...): the slot takes it
/// through [`any_into_pointer_slot`], so `m = g || undefined` stores the
/// undefined cell rather than the `undefined` box's bits. An object or
/// array slot has its own cast.
pub(crate) fn any_into_heap_slot(slot_ty: Type, v_ty: Type) -> bool {
    v_ty == Type::Any
        && slot_ty.spells_undef_with_generic_cell()
        && !matches!(
            slot_ty,
            Type::Obj(_) | Type::Arr(_) | Type::Closure(_) | Type::Ptr
        )
}

/// A top-level function's bare pointer assigned into a binding that
/// holds closures of the same signature (`let k = mk(); k = f`): the
/// slot takes the function's canonical closure cell, as a closure
/// parameter does. The stores the AST can see arrive wrapped already
/// (`ast::fn_assign_rhs_wrap`); a signature that differs (number
/// widths settled apart) has no cell to hand over.
pub(super) fn fn_pointer_into_closure_slot(slot_ty: Type, v_ty: Type) -> bool {
    matches!((slot_ty, v_ty), (Type::Closure(a), Type::FnSig(b)) if a == b)
}

/// An array of one function type assigned into a binding of an array of
/// another (`gs = fs` with `fs: F[]`, `gs: G[]`): the elements are
/// closure cells under either type, so the block is shared as it is;
/// calls through elements of another face ride the boxed entry
/// (`check::face_slots::record_array_flow`).
pub(super) fn closure_arr_alias(
    ctx: &crate::ssa_lower::LowerCtx<'_>,
    slot_ty: Type,
    v_ty: Type,
) -> bool {
    let (Type::Arr(s), Type::Arr(v)) = (slot_ty, v_ty) else {
        return false;
    };
    matches!(
        (ctx.arr_layouts[s.0 as usize], ctx.arr_layouts[v.0 as usize]),
        (Type::Closure(_), Type::Closure(_))
    )
}

/// Does the slot written `value` admit `undefined` or `null`? The checker
/// admitted the write, so a value it typed as admitting one (an element
/// of `(F | undefined)[]`, of a `[null]` tuple) says the slot does too.
pub(crate) fn nullish_admitted(ctx: &crate::ssa_lower::LowerCtx<'_>, value: ExprId) -> bool {
    matches!(
        ctx.expr_types.get(&value),
        Some(
            crate::check::Type::Nullable(_, _)
                | crate::check::Type::Undefined
                | crate::check::Type::Null
        )
    )
}

/// An `any` value written into a pointer slot that spells `undefined`
/// with a cell (a function slot that admits `undefined`, an element of
/// `(F | undefined)[]` held boxed, a `Map | undefined` parameter): a
/// cell's box is its pointer already, the `undefined` box becomes the
/// slot's undefined cell, which `=== undefined`, `typeof` and the call
/// guard read, and the `null` box becomes the slot's null pointer, as a
/// `null` literal stores it. Stake-neutral: that cell is immortal.
pub(crate) fn any_into_pointer_slot(
    ctx: &mut crate::ssa_lower::LowerCtx<'_>,
    slot_ty: Type,
    v: crate::ssa::Operand,
) -> crate::ssa::Operand {
    use crate::ssa::{IPred, InstKind, Operand};
    let cb = ctx.cur_block;
    let u = crate::ssa_lower_binop_null_undef::undef_box_cell(ctx.f, cb, slot_ty, v)
        .expect("a pointer slot taking an any value spells undefined with a cell");
    let bits = u.bits;
    let picked = ctx.select_i64(u.is_undef, u.cell, bits, "__fn_undef_word");
    let null = torajs_abi::nanbox::VALUE_NULL as i64;
    let is_null = ctx.cmp(IPred::Eq, bits, Operand::ConstI64(null));
    let picked = ctx.select_i64(is_null, Operand::ConstI64(0), picked, "__fn_null_word");
    let cb = ctx.cur_block;
    Operand::Value(
        ctx.f
            .append_inst(cb, InstKind::IntToPtr(picked), slot_ty, None),
    )
}
