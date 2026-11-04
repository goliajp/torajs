//! The sort of a census comparator, split out of [`super::helper`].

use crate::ssa::{BlockId, InstKind, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;

/// The sort of a census comparator (one read out of a face-census slot,
/// which may hold a callable with no closure entry, or a closure of
/// another face): the any method dispatcher's `sort`, which resolves
/// the comparator by §7.2.3 and runs the same stable merge sort as
/// `__torajs_arr_sort_cb` over the slots, reboxed per the element kind
/// marked here, calling the comparator through its boxed entry. The
/// dispatcher answers the receiver +1, or undefined with a pending
/// throw; past the throw check that stake is released.
pub(super) fn emit_boxed_cmp_sort(
    ctx: &mut LowerCtx<'_>,
    arr_ptr: ValueId,
    cmp_val: Operand,
    elem_ty: Type,
) {
    if elem_ty != Type::Any {
        ctx.emit_arr_mark_kind(&Operand::Value(arr_ptr));
    }
    let cmp = ctx.box_to_any(cmp_val);
    let argv = ctx.f.append_inst(
        BlockId(0),
        InstKind::AllocaBytes(8),
        Type::Ptr,
        Some("__sort_argv"),
    );
    ctx.f
        .append_void(ctx.cur_block, InstKind::Store(cmp, Operand::Value(argv), 0));
    let recv = ctx.box_to_any(Operand::Value(arr_ptr));
    let name = ctx.intern_string_literal("sort");
    ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.any_method_call,
            vec![
                recv,
                Operand::ConstI64(torajs_rc::any_method_id("sort")),
                Operand::Value(name),
                Operand::ConstI64(0),
                Operand::ConstPtrNull,
                Operand::Value(argv),
                Operand::ConstI64(1),
            ],
        ),
        Type::Any,
        None,
    );
    ctx.emit_throw_check(None);
    let arr_ty = ctx.f.value_type(arr_ptr);
    ctx.emit_drop_value(Operand::Value(arr_ptr), arr_ty);
}
