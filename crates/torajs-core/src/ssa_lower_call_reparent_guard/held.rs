//! A guarded method call whose arguments are evaluated once.
//!
//! §13.3.6.1 reads the method (`GetValue` of `r.m`) before
//! ArgumentListEvaluation, so the guard is tested first and its answer
//! kept; the arguments are then evaluated in order and pinned
//! (`SharedPins::operands`, the assignment forms' single-evaluation
//! contract), and the call branches on the kept answer. The static
//! branch re-enters the dispatcher, which reads each pinned argument
//! back as a borrow; the other branch boxes the same values into the
//! any lane's argv. What an argument owned is released after the join,
//! and parked on the throw edges until then. One copy of the argument
//! code serves both branches, so a guarded call site adds the test,
//! the boxing and one runtime call.

use super::guard::{Guard, own_entry_call, split_on_guard};
use super::{fit_any_result, store_and_join};
use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_any_argv::AnyArgv;

/// One evaluated argument: its eid, operand, and the throw-edge token
/// of the reference it owned before the pin made it read as a borrow.
struct Held {
    eid: ExprId,
    op: Operand,
    owned: Option<usize>,
}

/// Whether the arguments are worth evaluating once: some argument
/// computes (a call, an operator), whose code each branch would
/// otherwise carry, and every argument has a shape each dispatcher
/// lane reads through `lower_expr`, the one place a pin is consulted.
/// A literal or a function some lane lowers against its parameter's
/// type (an object literal into a layout, an arrow into a
/// signature), a cast and a spread stay with the per-branch shape, as
/// do arguments that only read: their code is a load or a constant.
pub(super) fn worth_holding(ctx: &LowerCtx<'_>, args: &[ExprId]) -> bool {
    let computes = |a: &ExprId| {
        matches!(
            ctx.ast.get_expr(*a),
            Expr::BinOp { .. } | Expr::Unary { .. } | Expr::Call { .. }
        )
    };
    args.iter().any(computes)
        && args.iter().all(|&a| {
            matches!(
                ctx.ast.get_expr(a),
                Expr::Ident(_)
                    | Expr::UndefSlot(_)
                    | Expr::String(_)
                    | Expr::Number(_)
                    | Expr::Bool(_)
                    | Expr::Null
                    | Expr::This
                    | Expr::BinOp { .. }
                    | Expr::Unary { .. }
                    | Expr::Member { .. }
                    | Expr::Index { .. }
                    | Expr::Call { .. }
            )
        })
}

/// The call `eid` under `guard` with its receiver `recv` (lowered
/// from `recv_eid`) and its arguments `user_args` evaluated once.
pub(super) fn lower(
    ctx: &mut LowerCtx<'_>,
    (eid, callee, args): (ExprId, ExprId, &[ExprId]),
    (recv_eid, recv): (ExprId, Operand),
    (name, user_args): (&str, &[ExprId]),
    guard: Guard<'_>,
) -> Operand {
    let hit = kept_answer(ctx, &recv, guard);
    let recv_tok = ctx.park_owned_temp(recv_eid, &recv);
    let held: Vec<Held> = user_args.iter().map(|&a| hold_arg(ctx, a)).collect();
    ctx.unpark_owned_temp(recv_tok);
    let (dyn_blk, static_blk, join_blk) = (ctx.f.add_block(), ctx.f.add_block(), ctx.f.add_block());
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: hit,
            then_blk: dyn_blk,
            else_blk: static_blk,
        },
    );
    ctx.cur_block = static_blk;
    ctx.redispatch_lowered = Some((recv_eid, recv));
    let static_r = crate::ssa_lower_call::dispatch(ctx, eid, callee, args);
    let ty = ctx.operand_ty(&static_r);
    let slot = (ty != Type::Void).then(|| ctx.alloca_in_entry(ty, Some("__reparent_r")));
    store_and_join(ctx, slot, static_r, join_blk);
    ctx.cur_block = dyn_blk;
    let any_r = any_lane_call(ctx, recv, name, &held, guard);
    ctx.release_owned_temp(recv_eid, &recv);
    ctx.emit_throw_check_owned(None, any_r, Type::Any);
    let fitted = fit_any_result(ctx, any_r, ty);
    store_and_join(ctx, slot, fitted, join_blk);
    ctx.cur_block = join_blk;
    let r = match slot {
        Some(slot) => Operand::Value(ctx.f.append_inst(
            join_blk,
            InstKind::Load(ty, Operand::Value(slot), 0),
            ty,
            None,
        )),
        None => Operand::ConstI64(0),
    };
    for h in held {
        release_arg(ctx, h);
    }
    r
}

/// The guard's answer over `recv`, tested now and read later.
fn kept_answer(ctx: &mut LowerCtx<'_>, recv: &Operand, guard: Guard<'_>) -> Operand {
    let slot = ctx.alloca_in_entry(Type::Bool, Some("__guard_hit"));
    let (taken, clear, join) = split_on_guard(ctx, recv, guard);
    for (blk, v) in [(taken, true), (clear, false)] {
        ctx.f.append_void(
            blk,
            InstKind::Store(Operand::ConstBool(v), Operand::Value(slot), 0),
        );
        ctx.f.set_term(blk, Terminator::Br(join));
    }
    ctx.cur_block = join;
    Operand::Value(ctx.f.append_inst(
        join,
        InstKind::Load(Type::Bool, Operand::Value(slot), 0),
        Type::Bool,
        None,
    ))
}

/// `recv.name(held…)` through the any lane: each held value boxed
/// into a stack argv, then the instance's own entry called
/// (`own_entry_only`) or the runtime method dispatcher. Answers its
/// OWNED Any.
fn any_lane_call(
    ctx: &mut LowerCtx<'_>,
    recv: Operand,
    name: &str,
    held: &[Held],
    guard: Guard<'_>,
) -> Operand {
    let argc = held.len();
    let argv = ctx.f.append_inst(
        crate::ssa::BlockId(0),
        InstKind::AllocaBytes((argc.max(1) * 8) as u64),
        Type::Ptr,
        Some("__amc_argv"),
    );
    let mut packed = AnyArgv::new(argv, argc);
    for (i, h) in held.iter().enumerate() {
        // the pin keeps the value alive across the call, so the box
        // borrows it; only a function pointer mints the fn object it
        // stands for, which the box owns
        let (v, slot) = match ctx.operand_ty(&h.op) {
            Type::Any => (h.op, None),
            Type::FnSig(_) => {
                let b = ctx.box_owned_from_expr(h.eid, h.op, false);
                (b, Some(b))
            }
            _ => (ctx.box_to_any_from_expr(h.eid, h.op), None),
        };
        ctx.f.append_void(
            ctx.cur_block,
            InstKind::Store(v, Operand::Value(argv), (i * 8) as u64),
        );
        packed.push_slot(ctx, slot);
    }
    if guard.own_entry_only() {
        let r = own_entry_call(ctx, recv, name, Operand::Value(argv), argc);
        packed.release(ctx);
        return Operand::Value(r);
    }
    let boxed_recv = ctx.box_to_any(recv);
    let name_str = ctx.intern_string_literal(name);
    let r = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.any_method_call,
            vec![
                boxed_recv,
                Operand::ConstI64(torajs_rc::any_method_id(name)),
                Operand::Value(name_str),
                Operand::ConstI64(0),
                Operand::ConstPtrNull,
                Operand::Value(argv),
                Operand::ConstI64(argc as i64),
            ],
        ),
        Type::Any,
        None,
    );
    packed.release(ctx);
    Operand::Value(r)
}

/// Evaluate one argument, record (and park) what it owned, then pin it.
fn hold_arg(ctx: &mut LowerCtx<'_>, eid: ExprId) -> Held {
    let op = ctx.lower_expr(eid);
    let ty = ctx.operand_ty(&op);
    let owns = ctx.expr_transfers_ownership(eid) || ctx.expr_minted_closure(eid, &op);
    let owned = (owns && !ty.is_copy()).then(|| ctx.push_throw_temp(op, ty));
    if ctx.expr_owned_shape(eid) {
        ctx.pins.owned_args.insert(eid);
    }
    ctx.pins.operands.insert(eid, op);
    Held { eid, op, owned }
}

/// Unpin one argument and drop the reference it owned.
fn release_arg(ctx: &mut LowerCtx<'_>, h: Held) {
    ctx.pins.operands.remove(&h.eid);
    ctx.pins.owned_args.remove(&h.eid);
    if let Some(tok) = h.owned {
        ctx.pop_throw_temp(tok);
        let ty = ctx.operand_ty(&h.op);
        ctx.emit_drop_value(h.op, ty);
    }
}
