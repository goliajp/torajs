//! The product `Array.from(xs, fn)` fills: allocated and reserved to the
//! source's length before the walk.

use crate::ssa::{InstKind, Operand, Type, ValueId};
use crate::ssa_lower::{ARR_LEN_OFF, LowerCtx, PreReserveState};

/// Pre-size dst to src.length (each iteration pushes exactly one
/// element, so capacity is exact) and answer `(src_len, dst_slot)` with
/// the reservation's inline-append state. dst is a temporary no user
/// code can name until the call answers it, so its length word waits
/// in a register until the exit (`PreReserveState::defer_len`).
/// An Any dst allocates the FLAG_ARR_ANY flavor: push_unchecked's 8B
/// store is layout-correct (any slots are box bits), but the block must
/// self-describe as Any for the kind-aware readers. Reserve never moves
/// the cell, so nothing is written back.
pub(super) fn alloc_from_dst(
    ctx: &mut LowerCtx<'_>,
    src_arr_val: ValueId,
    dst_elem_ty: Type,
    dst_arr_ty: Type,
) -> (ValueId, ValueId, PreReserveState) {
    let src_len = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I64, Operand::Value(src_arr_val), ARR_LEN_OFF),
        Type::I64,
        None,
    );
    let dst_alloc_fn = if dst_elem_ty == Type::Any {
        ctx.intrinsics.arr_alloc_any
    } else {
        ctx.intrinsics.arr_alloc
    };
    let dst_arr = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(dst_alloc_fn, vec![Operand::Value(src_len)]),
        dst_arr_ty,
        None,
    );
    let dst_slot = ctx.alloca(dst_arr_ty, Some("__from_dst"));
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(Operand::Value(dst_arr), Operand::Value(dst_slot), 0),
    );
    let cur_dst0 = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(dst_arr_ty, Operand::Value(dst_slot), 0),
        dst_arr_ty,
        None,
    );
    let reserved = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.arr_reserve,
            vec![Operand::Value(cur_dst0), Operand::Value(src_len)],
        ),
        dst_arr_ty,
        None,
    );
    let fast = ctx.emit_prereserved_state(reserved, true);
    (src_len, dst_slot, fast)
}
