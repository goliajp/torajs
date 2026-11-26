//! The test one step of the callback walk makes before it visits an
//! index, for [`super::emit_per_method_body`].

use super::LoopFrame;
use super::methods::emit_map_hole_block;
use crate::ssa::{BlockId, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_arr_hole_gate::TypedGate;

/// A boxed-element source reads its element inside the gate: the
/// dense arm keeps the borrowed slot box, the exotic arm takes the
/// accessor-aware owned read, and both land in `elem_slot`. A `map` whose product cannot hole keeps today's
/// answer (`emit_map_hole_block` answered None) and reads plainly.
///
/// Answers the slot a boxed element was read into; `None` when the
/// step reads its element itself.
pub(super) fn emit_visit_gate(
    ctx: &mut LowerCtx<'_>,
    frame: LoopFrame,
    method: &str,
    src_arr: ValueId,
    i_now: ValueId,
    dst_arr_ty: Type,
    map_hole_blk: Option<BlockId>,
) -> Option<ValueId> {
    match (
        frame.elem_slot,
        frame.owned_slot,
        frame.owned_flag,
        map_hole_blk,
    ) {
        (Some(es), Some(os), Some(of), Some(skip_blk)) => {
            let dense_skip = dense_skip_block(ctx, frame, method, dst_arr_ty, skip_blk);
            ctx.emit_hof_present_gate(src_arr, i_now, dense_skip, skip_blk, es, os, of);
            Some(es)
        }
        // a `map` whose product cannot hole still reads through the
        // gate; its absent exit visits the index with undefined
        (Some(es), Some(os), Some(of), None) => {
            let absent_blk = ctx.f.add_block();
            ctx.emit_hof_present_gate(src_arr, i_now, absent_blk, absent_blk, es, os, of);
            emit_absent_as_undefined(ctx, absent_blk, es);
            Some(es)
        }
        // A typed source loses an index to a shorter length, or — in
        // the loop copy a holey array runs — to a hole. `map` into a
        // typed product has no way to say hole and keeps the recorded
        // boundary above.
        (None, None, None, Some(skip_blk)) if frame.gate != TypedGate::None => {
            ctx.emit_hof_typed_gate(frame.gate, src_arr, i_now, skip_blk);
            None
        }
        // A dense copy whose source may lose an index, building a
        // product that cannot say hole: the width analysis widens such
        // a product (`num_width::loop_stable`), so this is only reached
        // when the two disagree. The test stays — a visit past the
        // length reads released slots — and the index is left out of
        // the product.
        (None, None, None, None) if frame.gate != TypedGate::None && !frame.holey => {
            ctx.emit_hof_typed_gate(frame.gate, src_arr, i_now, frame.step_blk);
            None
        }
        _ => None,
    }
}

/// Where a dense hole of a gated boxed source goes: `map` writes the
/// hole into its product, every other method skips the index.
fn dense_skip_block(
    ctx: &mut LowerCtx<'_>,
    frame: LoopFrame,
    method: &str,
    dst_arr_ty: Type,
    skip_blk: BlockId,
) -> BlockId {
    if method == "map" {
        emit_map_hole_block(
            ctx,
            dst_arr_ty,
            super::map_dst(frame),
            frame.step_blk,
            false,
        )
        .expect("the gated map has a hole arm")
    } else {
        skip_blk
    }
}

/// The absent exit of a `map` whose product cannot hole: an accessor
/// index still runs its getter and a hole a prototype key fills reads
/// that key, but an absent index is visited with undefined instead of
/// skipped (the product has no way to say hole). Undefined goes into
/// `elem_slot`, then on to the visit the gate left `cur_block` at.
fn emit_absent_as_undefined(ctx: &mut LowerCtx<'_>, absent_blk: BlockId, es: ValueId) {
    let work_blk = ctx.cur_block;
    ctx.cur_block = absent_blk;
    let undef = super::dispatch::emit_undef_any_box(ctx);
    ctx.f.append_void(
        absent_blk,
        InstKind::Store(Operand::Value(undef), Operand::Value(es), 0),
    );
    ctx.f.set_term(absent_blk, Terminator::Br(work_blk));
    ctx.cur_block = work_blk;
}
