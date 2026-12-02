//! The pattern string of RegExpInitialize (§22.2.3.2 step 1) for an
//! `any` operand, which String.prototype.match / matchAll / search
//! reach through RegExpCreate in their step 4: undefined is the empty
//! pattern, every other value is ToString'd. Plain ToString would
//! compile "undefined", so `"abc".match(u)` with `u` undefined would
//! find nothing instead of the empty match.

use crate::ast::ExprId;
use crate::ssa::{BlockId, IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;

/// `AnySlotTag::Undef`: the tag `any_unbox_tag` answers for undefined.
const ANY_UNDEF: i64 = 5;

/// An owned Str holding RegExpCreate's pattern string for `arg_op` of
/// type `arg_ty`: an `any` operand goes through
/// [`emit_any_pattern_string`], every other type is ToString'd (a
/// statically typed operand is never the undefined value here).
pub(crate) fn emit_pattern_string(
    ctx: &mut LowerCtx<'_>,
    arg_eid: ExprId,
    arg_op: Operand,
    arg_ty: Type,
) -> Operand {
    if arg_ty == Type::Any {
        emit_any_pattern_string(ctx, arg_eid, arg_op)
    } else {
        crate::ssa_lower_call_coercion::emit_to_string(ctx, arg_eid, arg_op, arg_ty, false)
    }
}

/// An owned Str holding the pattern string of `arg_op`, an `any`
/// operand: branch on its tag, answer the empty literal on the
/// undefined side and the ordinary ToString on the other, merged
/// through an alloca'd Str slot (this IR has no phi).
fn emit_any_pattern_string(ctx: &mut LowerCtx<'_>, arg_eid: ExprId, arg_op: Operand) -> Operand {
    let slot = ctx.alloca(Type::Str, None);
    let undef_blk = ctx.f.add_block();
    let live_blk = ctx.f.add_block();
    let merge = ctx.f.add_block();
    branch_on_undefined(ctx, arg_op, undef_blk, live_blk);
    ctx.cur_block = undef_blk;
    // the literal takes a stake so both arms answer an owned Str
    let empty = Operand::Value(ctx.intern_string_literal(""));
    ctx.emit_rc_inc(empty);
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(empty, Operand::Value(slot), 0),
    );
    ctx.f.set_term(ctx.cur_block, Terminator::Br(merge));
    ctx.cur_block = live_blk;
    let s = crate::ssa_lower_call_coercion::emit_to_string(ctx, arg_eid, arg_op, Type::Any, false);
    ctx.f
        .append_void(ctx.cur_block, InstKind::Store(s, Operand::Value(slot), 0));
    ctx.f.set_term(ctx.cur_block, Terminator::Br(merge));
    ctx.cur_block = merge;
    Operand::Value(ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::Str, Operand::Value(slot), 0),
        Type::Str,
        None,
    ))
}

/// Ends the current block with a branch on `arg_op`'s tag: to
/// `undef_blk` when it is undefined, else to `live_blk`.
fn branch_on_undefined(
    ctx: &mut LowerCtx<'_>,
    arg_op: Operand,
    undef_blk: BlockId,
    live_blk: BlockId,
) {
    let tag = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(ctx.intrinsics.any_unbox_tag, vec![arg_op]),
        Type::I64,
        None,
    );
    let is_undef = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Eq, Operand::Value(tag), Operand::ConstI64(ANY_UNDEF)),
        Type::Bool,
        None,
    );
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: Operand::Value(is_undef),
            then_blk: undef_blk,
            else_blk: live_blk,
        },
    );
}
