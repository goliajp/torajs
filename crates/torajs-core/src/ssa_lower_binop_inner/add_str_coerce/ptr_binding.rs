//! ToString for a pointer binding of a `null` / `undefined` type.

use crate::ssa::{IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;

/// ToString of a `Type::Ptr` binding (`e: null | undefined`): the slot
/// holds null or the generic undefined cell, so branch on the cell
/// rather than answer "null" for both. Not `coerce_nullable_ptr_to_str`:
/// its live arm comes back to the Ptr arm of `super::coerce_to_str`. Both arms
/// store a fresh Str, so the answer is always minted.
pub(super) fn to_str(ctx: &mut LowerCtx, v: Operand) -> Operand {
    let cell = ctx
        .str_undef_sentinel_for(Type::Ptr)
        .expect("a Ptr slot spells undefined with the generic cell");
    let is_undef = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Eq, v, cell),
        Type::Bool,
        None,
    );
    let undef_blk = ctx.f.add_block();
    let null_blk = ctx.f.add_block();
    let merge = ctx.f.add_block();
    let slot = ctx.alloca_in_entry(Type::Str, Some("__pstr"));
    let cb = ctx.cur_block;
    ctx.f.set_term(
        cb,
        Terminator::CondBr {
            cond: Operand::Value(is_undef),
            then_blk: undef_blk,
            else_blk: null_blk,
        },
    );
    for (blk, f) in [
        (undef_blk, ctx.intrinsics.undefined_to_str),
        (null_blk, ctx.intrinsics.null_to_str),
    ] {
        let s = ctx
            .f
            .append_inst(blk, InstKind::Call(f, vec![]), Type::Str, None);
        ctx.f.append_void(
            blk,
            InstKind::Store(Operand::Value(s), Operand::Value(slot), 0),
        );
        ctx.f.set_term(blk, Terminator::Br(merge));
    }
    ctx.cur_block = merge;
    let out = ctx.f.append_inst(
        merge,
        InstKind::Load(Type::Str, Operand::Value(slot), 0),
        Type::Str,
        None,
    );
    Operand::Value(out)
}
