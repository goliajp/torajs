//! `x++` / `--x` on a `bigint` binding or global. §13.4.4.1 step 2
//! is ToNumeric, which hands a BigInt back unchanged, so the step is
//! `BigInt::add(x, 1n)` (`subtract` for `--`): the same runtime helper
//! `x + 1n` calls, on a fresh `1n`.

use super::Step;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// Step the BigInt in `slot` and answer the old (postfix) or the new
/// (prefix) value, owned. `local` names the binding when `slot` is a
/// local's: a moved-out local's slot holds no stake of its own.
pub(super) fn step_slot(
    ctx: &mut LowerCtx<'_>,
    slot: Operand,
    step: Step,
    local: Option<&str>,
) -> Operand {
    let old = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::BigInt, slot, 0),
        Type::BigInt,
        None,
    );
    let one = crate::ssa_lower_lit::lower_bigint(ctx, "1", 10);
    let fid = if step.is_inc {
        ctx.intrinsics.bigint_add
    } else {
        ctx.intrinsics.bigint_sub
    };
    let new_v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(fid, vec![Operand::Value(old), one]),
        Type::BigInt,
        None,
    );
    ctx.emit_drop_value(one, Type::BigInt);
    let boxed = local.is_some_and(|n| ctx.boxed_noncopy_lets.contains(n));
    let slot_owns_old = match local.and_then(|n| ctx.locals.get(n)) {
        Some(info) => !info.moved || boxed,
        None => true,
    };
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(Operand::Value(new_v), slot, 0),
    );
    if let Some(info) = local.and_then(|n| ctx.locals.get_mut(n))
        && !boxed
    {
        info.moved = false;
    }
    if step.is_prefix {
        if slot_owns_old {
            ctx.emit_drop_value(Operand::Value(old), Type::BigInt);
        }
        ctx.emit_rc_inc(Operand::Value(new_v));
        return Operand::Value(new_v);
    }
    // the slot's stake in the old value passes to the answer
    if !slot_owns_old {
        ctx.emit_rc_inc(Operand::Value(old));
    }
    Operand::Value(old)
}
