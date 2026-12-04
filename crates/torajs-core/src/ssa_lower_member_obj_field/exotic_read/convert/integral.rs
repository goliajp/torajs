//! The round trip a number answer makes into an integer slot. The
//! width analysis keeps a field in an integer slot only when no writer
//! can store a non-integer, so a value the any lane parked beside the
//! slot always survives `fptosi` then `sitofp` bit for bit; one that
//! does not (a fraction, `-0`, NaN, a magnitude past 2^63) is a writer
//! the analysis missed. Emitted only by a debug compiler or under the
//! value-class strict switch (the conformance gate), so a shipped
//! program pays nothing.

use crate::ssa::{IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;

/// Whether reads check the round trip.
pub(super) fn checked() -> bool {
    cfg!(debug_assertions) || crate::ssa_lower_pass_2_5::value_class_check::strict()
}

/// Stops the program with a line naming the field and the function
/// when `int`, the integer `n` became, does not convert back to `n`'s
/// exact bits.
pub(super) fn assert_round_trip(ctx: &mut LowerCtx<'_>, n: Operand, int: Operand, name: &str) {
    let cb = ctx.cur_block;
    let back = ctx
        .f
        .append_inst(cb, InstKind::SiToFp(int), Type::F64, None);
    let was = ctx
        .f
        .append_inst(cb, InstKind::BitCastF64ToI64(n), Type::I64, None);
    let now = ctx.f.append_inst(
        cb,
        InstKind::BitCastF64ToI64(Operand::Value(back)),
        Type::I64,
        None,
    );
    let lost = ctx.cmp(IPred::Ne, Operand::Value(was), Operand::Value(now));
    let trap_blk = ctx.f.add_block();
    let cont_blk = ctx.f.add_block();
    ctx.f.set_term(
        cb,
        Terminator::CondBr {
            cond: lost,
            then_blk: trap_blk,
            else_blk: cont_blk,
        },
    );
    ctx.cur_block = trap_blk;
    let text = format!(
        "torajs: integer field `{name}` read in `{}` holds a non-integer number\n",
        ctx.f.name.as_str()
    );
    let msg = Operand::Value(ctx.intern_string_literal(text.as_str()));
    let write = InstKind::call(ctx.intrinsics.process_stderr_write, vec![msg]);
    ctx.f.append_inst(trap_blk, write, Type::Bool, None);
    ctx.f.set_term(trap_blk, Terminator::Unreachable);
    ctx.cur_block = cont_blk;
}
