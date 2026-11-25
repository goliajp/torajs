//! The copy of an array source a walk of `Array.from` reads.

use crate::ssa::{ArrId, InstKind, Operand, Type, ValueId};
use crate::ssa_lower::{ARR_LEN_OFF, LowerCtx};

/// A copy of the array `arg_op` for a walk to read.
///
/// A typed source is copied shallow (`arr_copy_get`, then each
/// refcounted element takes its own stake), the same pattern as
/// `Object.values`'s array arm.
pub(crate) fn copy_array_from(ctx: &mut LowerCtx<'_>, arg_op: Operand, arr_id: ArrId) -> Operand {
    let len = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I64, arg_op, ARR_LEN_OFF),
        Type::I64,
        None,
    );
    let out_id = ctx.copied_arr_layout(arr_id);
    let elem_ty = ctx.arr_layouts[arr_id.0 as usize];
    if elem_ty == Type::Any {
        return copy_any_from(ctx, arg_op, out_id, len);
    }
    let fill = crate::ssa_lower_str_arr_inplace::hole_fill_for(ctx, elem_ty);
    let cloned = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(ctx.intrinsics.arr_copy_get, vec![arg_op, fill]),
        // A copy out of an `Arr<Substr>` is `Arr<Str>` (views do
        // not leave their split block).
        Type::Arr(out_id),
        None,
    );
    if elem_ty.is_refcounted() {
        let cloned_len = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Load(Type::I64, Operand::Value(cloned), ARR_LEN_OFF),
            Type::I64,
            None,
        );
        ctx.emit_adopt_copied_range(
            Operand::Value(cloned),
            elem_ty,
            Operand::ConstI64(0),
            Operand::Value(cloned_len),
        );
    }
    Operand::Value(cloned)
}

/// A boxed-element source can hold holes and accessor indices;
/// §23.1.2.1 iterates it, so each index is a [[Get]] (a hole reads
/// undefined, a getter runs). The flag-aware copy does that and takes
/// its own stake per slot.
fn copy_any_from(ctx: &mut LowerCtx<'_>, arg_op: Operand, out_id: ArrId, len: ValueId) -> Operand {
    let cloned = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.arr_any_slice,
            vec![arg_op, Operand::ConstI64(0), Operand::Value(len)],
        ),
        Type::Arr(out_id),
        None,
    );
    ctx.emit_throw_check_owned(None, Operand::Value(cloned), Type::Arr(out_id));
    Operand::Value(cloned)
}
