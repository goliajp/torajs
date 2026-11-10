//! `o.n++` / `--o.n` on a typed instance's `bigint` field. Step 2 of
//! §13.4.2.1 - §13.4.5.1 is ToNumeric, which hands the BigInt back
//! unchanged, so the step is `BigInt::add(old, 1n)` (`subtract` for
//! `--`), and nothing on the way runs user code: the field holds `old`
//! until the store. The store is PutValue (step 4), so it owes the
//! §10.1.9 writable gate an assignment owes; the step runs before it
//! either way.

use super::Step;
use crate::ast::ExprId;
use crate::ssa::{IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_assign_member_field::guard;

/// Step the `bigint` field `field` at `offset` of `obj_val` (the
/// lowered receiver `obj`) and answer the old (postfix) or the new
/// (prefix) value, owned.
pub(super) fn step_field(
    ctx: &mut LowerCtx<'_>,
    (eid, obj): (ExprId, ExprId),
    (obj_val, offset): (Operand, u64),
    field: &str,
    step: Step,
) -> Operand {
    // owned already: a receiver temp released after the step leaves it be
    ctx.owned_member_reads.insert(eid);
    let old = Operand::Value(ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::BigInt, obj_val, offset),
        Type::BigInt,
        None,
    ));
    let one = crate::ssa_lower_lit::lower_bigint(ctx, "1", 10);
    let fid = match step.is_inc {
        true => ctx.intrinsics.bigint_add,
        false => ctx.intrinsics.bigint_sub,
    };
    let new_v = Operand::Value(ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(fid, vec![old, one]),
        Type::BigInt,
        None,
    ));
    ctx.emit_drop_value(one, Type::BigInt);
    let answer = if step.is_prefix { new_v } else { old };
    if !guard::store_guarded(ctx, obj, field, Type::BigInt) {
        ctx.f
            .append_void(ctx.cur_block, InstKind::Store(new_v, obj_val, offset));
        // the field's stake in `old` passes to a postfix answer
        if step.is_prefix {
            ctx.emit_drop_value(old, Type::BigInt);
            ctx.emit_rc_inc(new_v);
        }
        return answer;
    }
    guarded_store(ctx, obj, (obj_val, offset), field, (old, new_v, answer))
}

/// The store behind the writable guard. The answer takes a stake of its
/// own first, since the field keeps `old` when the store is refused: a
/// stored step releases the field's `old` and hands it `new_v`'s stake,
/// a refused one (sloppy code) releases `new_v`, and a strict refusal
/// throws with both stakes parked.
fn guarded_store(
    ctx: &mut LowerCtx<'_>,
    obj: ExprId,
    (obj_val, offset): (Operand, u64),
    field: &str,
    (old, new_v, answer): (Operand, Operand, Operand),
) -> Operand {
    ctx.emit_rc_inc(answer);
    let stored = ctx.alloca(Type::I64, Some("__incr_stored"));
    let flag = Operand::Value(stored);
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(Operand::ConstI64(0), flag, 0),
    );
    let parked = [
        ctx.push_throw_temp(answer, Type::BigInt),
        ctx.push_throw_temp(new_v, Type::BigInt),
    ];
    let done = guard::emit_field_writable_guard(ctx, obj, obj_val, (field, Type::BigInt), new_v);
    ctx.emit_drop_value(old, Type::BigInt);
    ctx.f
        .append_void(ctx.cur_block, InstKind::Store(new_v, obj_val, offset));
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(Operand::ConstI64(1), flag, 0),
    );
    guard::finish_guarded_store(ctx, done);
    for token in parked.into_iter().rev() {
        ctx.pop_throw_temp(token);
    }
    let was = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I64, flag, 0),
        Type::I64,
        None,
    );
    let refused = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Eq, Operand::Value(was), Operand::ConstI64(0)),
        Type::Bool,
        None,
    );
    let (drop_blk, join) = (ctx.f.add_block(), ctx.f.add_block());
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: Operand::Value(refused),
            then_blk: drop_blk,
            else_blk: join,
        },
    );
    ctx.cur_block = drop_blk;
    ctx.emit_drop_value(new_v, Type::BigInt);
    let end = ctx.cur_block;
    ctx.f.set_term(end, Terminator::Br(join));
    ctx.cur_block = join;
    answer
}
