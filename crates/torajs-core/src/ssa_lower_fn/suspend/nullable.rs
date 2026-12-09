//! `await` of an operand typed `Promise<T> | null` / `| undefined`
//! that lowers to a promise slot. The slot carries its nullish members
//! in band (null is the null pointer, undefined the generic undefined
//! cell), so the cell is tested first: ECMA-262 §27.7.5.3 Await step 2
//! resolves a value that is not a promise to a fulfilled one
//! (§27.2.4.7.1, §27.2.1.3.2 step 8), so a nullish operand is awaited
//! as a promise fulfilled with itself, one job long like any other.
//! An operand whose type is not nullable never comes here.

use super::{await_cell, inner_lane};
use crate::ast::ExprId;
use crate::check::{Nullish, Type as CheckType};
use crate::ssa::{IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;

/// Which nullish members the operand's type admits, for an operand
/// typed as a nullable promise.
pub(super) fn promise_nullish(ctx: &LowerCtx<'_>, obj: ExprId) -> Option<Nullish> {
    match ctx.expr_types.get(&obj) {
        Some(CheckType::Nullable(inner, n)) if matches!(**inner, CheckType::Promise(_)) => Some(*n),
        _ => None,
    }
}

/// The await of `op`, the lowered promise slot of `obj` that may hold
/// the members `n` admits: each of those is answered a cell fulfilled
/// with it, a promise is the cell itself, and the one suspension awaits
/// whichever cell the branches chose.
pub(super) fn await_nullable(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj: ExprId,
    op: Operand,
    n: Nullish,
) -> Operand {
    if !ctx.expr_transfers_ownership(obj) {
        ctx.emit_owned_result_inc(op, Type::Promise);
    }
    let inner = inner_lane(ctx, eid, obj);
    let slot = ctx.alloca_in_entry(Type::Promise, Some("__await_cell"));
    let merge = ctx.f.add_block();
    if matches!(n, Nullish::Null | Nullish::Both) {
        let is_null = ctx.cmp(IPred::Eq, op, Operand::ConstPtrNull);
        branch_fulfilled(ctx, is_null, 0, slot, merge);
    }
    if matches!(n, Nullish::Undefined | Nullish::Both) {
        let cell = ctx
            .str_undef_sentinel_for(Type::Promise)
            .expect("a promise slot spells undefined with the generic cell");
        let is_undef = ctx.cmp(IPred::Eq, op, cell);
        branch_fulfilled(ctx, is_undef, 5, slot, merge);
    }
    let cb = ctx.cur_block;
    ctx.f
        .append_void(cb, InstKind::Store(op, Operand::Value(slot), 0));
    ctx.f.set_term(cb, Terminator::Br(merge));
    ctx.cur_block = merge;
    let cell = ctx.f.append_inst(
        merge,
        InstKind::Load(Type::Promise, Operand::Value(slot), 0),
        Type::Promise,
        None,
    );
    // the chosen cell is not always the operand's value
    await_cell(ctx, Operand::Value(cell), None, inner, None, false)
}

/// Branch on `cond` to a block that stores into `slot` a cell fulfilled
/// with the nullish value of the any tag `tag` (0 null, 5 undefined)
/// and joins `merge`; lowering goes on where `cond` is false.
fn branch_fulfilled(
    ctx: &mut LowerCtx<'_>,
    cond: Operand,
    tag: i64,
    slot: crate::ssa::ValueId,
    merge: crate::ssa::BlockId,
) {
    let hit = ctx.f.add_block();
    let rest = ctx.f.add_block();
    let cb = ctx.cur_block;
    ctx.f.set_term(
        cb,
        Terminator::CondBr {
            cond,
            then_blk: hit,
            else_blk: rest,
        },
    );
    let boxed = ctx.f.append_inst(
        hit,
        InstKind::BoxAny(tag, Operand::ConstI64(0)),
        Type::Any,
        None,
    );
    let call = InstKind::call(
        ctx.intrinsics.promise_resolve_any,
        vec![Operand::Value(boxed)],
    );
    let cell = ctx.f.append_inst(hit, call, Type::Promise, None);
    ctx.f.append_void(
        hit,
        InstKind::Store(Operand::Value(cell), Operand::Value(slot), 0),
    );
    ctx.f.set_term(hit, Terminator::Br(merge));
    ctx.cur_block = rest;
}
