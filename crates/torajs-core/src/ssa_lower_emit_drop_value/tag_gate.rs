//! The tag test in front of an inline object drop (`obj`).
//!
//! The inline drop walks the fields of the slot's own layout, and a
//! leaf layout's shared release offers the cell to the cycle buffer
//! only while it has an expando bag. A slot may hold a cell of a wider
//! layout, though: a subclass instance in a base-typed slot, a wider
//! literal in a narrower one. A field such a layout adds that holds a
//! reference would stay held, and a cell that can sit on a cycle
//! through it would never become a candidate root.
//!
//! A slot `any` crossed into may hold a cell of any layout, or one that
//! is no struct at all (a literal `Object.defineProperty` promoted).
//!
//! Which cells reach a slot is known only once lowering is done, so
//! every inline drop leaves lowering behind a test of the cell's class
//! tag whose miss releases the cell by what its own header says
//! (`__torajs_value_drop_heap`). `ssa_lower_pass_2_5::tag_gates`
//! settles it: gone where no such cell can reach a slot of the sid, a
//! test against the sid's own tags elsewhere. Until then it compares
//! against [`UNSETTLED_TAG`], which no cell wears, so an unsettled
//! test sends every cell to the runtime's release.

use crate::ssa::{BlockId, IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::{LowerCtx, OBJ_CLASS_TAG_OFF};

/// The tag an unsettled test compares against.
pub(crate) const UNSETTLED_TAG: i32 = i32::MIN;

/// End `ctx.cur_block` with the test of the cell `val`: a hit goes on
/// to `dec`, a miss to a leg that releases it through the runtime and
/// rejoins at `after`.
pub(super) fn emit(ctx: &mut LowerCtx, val: Operand, dec: BlockId, after: BlockId) {
    let tag = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I32, val, OBJ_CLASS_TAG_OFF),
        Type::I32,
        None,
    );
    let own = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(
            IPred::Eq,
            Operand::Value(tag),
            Operand::ConstI32(UNSETTLED_TAG),
        ),
        Type::Bool,
        None,
    );
    let heap = ctx.f.add_block();
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: Operand::Value(own),
            then_blk: dec,
            else_blk: heap,
        },
    );
    let by_header = ctx.intrinsics.value_drop_heap;
    ctx.f
        .append_void(heap, InstKind::Call(by_header, vec![val]));
    ctx.f.set_term(heap, Terminator::Br(after));
}
