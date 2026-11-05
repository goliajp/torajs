//! `return a && f()`, `return a || f()`, `return a ?? f()` and
//! `return (a, f())`: the right operand of a short-circuit operator or
//! of a comma is in tail position (§15.10.2 HasCallInTailPosition), so
//! the `return` lowers as `if (<a decides>) return a; return f();`,
//! with `a` evaluated once, and the call is a `return`'s own.

use crate::ast::{BinOp, Expr, ExprId, Stmt};
use crate::check::Type as T;
use crate::ssa::{Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;

/// Whether `e`, a `return`'s value, has a call the any lane can take
/// in one of its tail positions: an arm of a conditional, the right
/// operand of `&&` / `||` / `??` or of a comma, or `e` itself.
pub(super) fn tail_call_in(ctx: &LowerCtx<'_>, e: ExprId) -> bool {
    match *ctx.ast.get_expr(e) {
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => tail_call_in(ctx, then_branch) || tail_call_in(ctx, else_branch),
        Expr::BinOp {
            op: BinOp::LAnd | BinOp::LOr,
            right,
            ..
        }
        | Expr::Nullish { rhs: right, .. }
        | Expr::Sequence { right, .. } => tail_call_in(ctx, right),
        _ => super::site(ctx, e).is_some(),
    }
}

#[derive(Clone, Copy)]
enum Op {
    And,
    Or,
    Nullish,
    Comma,
}

/// `return <left> <op> <right>` with a call in a tail position of
/// `right`, lowered as the module doc says; `false` (nothing emitted)
/// for any other `return`.
pub(super) fn lower_short_circuit_return(ctx: &mut LowerCtx<'_>, eid: ExprId) -> bool {
    let (op, left, right) = match *ctx.ast.get_expr(eid) {
        Expr::BinOp {
            op: BinOp::LAnd,
            left,
            right,
        } => (Op::And, left, right),
        Expr::BinOp {
            op: BinOp::LOr,
            left,
            right,
        } => (Op::Or, left, right),
        Expr::Nullish { lhs, rhs } => (Op::Nullish, lhs, rhs),
        Expr::Sequence { left, right } => (Op::Comma, left, right),
        _ => return false,
    };
    if !super::takes_tail_calls(ctx) || !tail_call_in(ctx, right) {
        return false;
    }
    let left_ty = ctx.expr_types.get(&left);
    // a call typed void answers undefined
    let nullish_left = matches!(left_ty, Some(T::Null | T::Undefined | T::Void));
    let op = match op {
        // `null || f()` and `null ?? f()` are `f()` once the left side
        // has run (§13.13)
        Op::Or | Op::Nullish if nullish_left => Op::Comma,
        // the right side never runs
        Op::And if nullish_left => return false,
        Op::Nullish
            if !matches!(
                left_ty,
                Some(T::Nullable(_, _) | T::Null | T::Undefined | T::Any)
            ) =>
        {
            return false;
        }
        op => op,
    };
    match op {
        Op::Comma => {
            let l = ctx.lower_expr(left);
            ctx.release_owned_temp(left, &l);
        }
        Op::And | Op::Or => return_falsy_or_truthy(ctx, op, left),
        Op::Nullish => return_non_nullish(ctx, left),
    }
    ctx.proofs.enter_cond();
    ctx.lower_stmt(&Stmt::Return(Some(right)));
    ctx.proofs.leave_cond();
    true
}

/// `left` of `&&` (`||`) evaluated: a falsy (truthy) one is returned,
/// and the current block is left where the right operand runs, an
/// owned `left` released.
fn return_falsy_or_truthy(ctx: &mut LowerCtx<'_>, op: Op, left: ExprId) {
    let a = ctx.lower_expr(left);
    let ty = ctx.operand_ty(&a);
    let owned = left_owned(ctx, left, ty);
    let truthy = ctx.coerce_to_bool(a);
    let (ret_blk, rest) = (ctx.f.add_block(), ctx.f.add_block());
    let (then_blk, else_blk) = match op {
        Op::And => (rest, ret_blk),
        _ => (ret_blk, rest),
    };
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond: truthy,
            then_blk,
            else_blk,
        },
    );
    ctx.cur_block = ret_blk;
    emit_return(ctx, left, a, owned);
    ctx.cur_block = rest;
    if owned {
        ctx.emit_drop_value(a, ty);
    }
}

/// `left` of `??` evaluated: one that is neither null nor undefined
/// is returned, and the current block is left where the right operand
/// runs. A nullish `left` is an immediate that owns nothing.
fn return_non_nullish(ctx: &mut LowerCtx<'_>, left: ExprId) {
    let a = ctx.lower_expr(left);
    let ty = ctx.operand_ty(&a);
    let owned = left_owned(ctx, left, ty);
    // the test reads a pure encoding; the returned box is made on its
    // own path, where it takes its stake
    let probe = if ty == Type::Any {
        a
    } else {
        ctx.box_to_any_from_expr(left, a)
    };
    let (ret_blk, rest) = (ctx.f.add_block(), ctx.f.add_block());
    crate::ssa_lower_nullish_any::branch_nullish(ctx, &probe, rest, ret_blk);
    ctx.cur_block = ret_blk;
    emit_return(ctx, left, a, owned);
    ctx.cur_block = rest;
}

/// Whether `left`, lowered to a value of type `ty`, hands the `return`
/// a reference of its own, as a join arm does
/// ([`LowerCtx::join_arm_mints`]).
fn left_owned(ctx: &LowerCtx<'_>, left: ExprId, ty: Type) -> bool {
    (ty == Type::Any || ty.is_refcounted()) && ctx.join_arm_mints(left)
}

/// Return `a`, lowered from `left`, from the current block as an owned
/// `any`: a borrowed one takes a stake of its own (a named function,
/// or a choice of them, boxes as its fn object), and the frame's owned
/// locals are released as at any return.
fn emit_return(ctx: &mut LowerCtx<'_>, left: ExprId, a: Operand, owned: bool) {
    let v = if ctx.operand_ty(&a) == Type::Any {
        if !owned {
            let b = ctx.cur_block;
            ctx.emit_owned_result_inc_in(b, a, Type::Any);
        }
        a
    } else {
        ctx.box_owned_from_expr(left, a, !owned)
    };
    ctx.emit_drops_for_owned_locals();
    let b = ctx.cur_block;
    ctx.f.set_term(b, Terminator::Ret(Some(v)));
}
