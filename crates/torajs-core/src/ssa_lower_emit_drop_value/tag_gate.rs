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
//! every inline drop leaves lowering behind a call of `MARK` on the
//! cell, branched on: to the drop, or past it. The call is declared
//! and never defined; `ssa_lower_pass_2_5::tag_gates` settles each:
//! gone where no other cell can reach a slot of the sid, a test of the
//! cell's class tag against the sid's own tags elsewhere, whose miss
//! releases the cell by what its own header or row says. Most sids
//! hold only their own, so most drops never carry a test.

use crate::ssa::{BlockId, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_intrinsics_obj_capture::TAG_GATE_MARK_SYM as MARK;

/// End `ctx.cur_block` with the stand-in test of the cell `val`: true
/// goes on to `dec`, false to `after`, past the drop.
pub(super) fn emit(ctx: &mut LowerCtx, val: Operand, dec: BlockId, after: BlockId) {
    let mark = ctx
        .fn_table
        .kernel(MARK)
        .unwrap_or_else(|| panic!("{MARK} intrinsic missing"));
    let own = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::call(mark, vec![val]),
        Type::Bool,
        None,
    );
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: Operand::Value(own),
            then_blk: dec,
            else_blk: after,
        },
    );
    let marks = &ctx.scans.tag_gates;
    marks.set(marks.get() + 1);
}
