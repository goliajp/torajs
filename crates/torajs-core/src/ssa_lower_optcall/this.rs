//! The receiver of an optional call on a computed or dynamic member
//! (`o[k]?.(args)`, `g.m?.(args)` through a getter).
//!
//! The receiver is evaluated once, ahead of the callee read, which
//! consumes the same value; the call's own reference to it is a box
//! holding one more count, so a member read that releases an owned
//! receiver cannot free it before the call. The box is released on
//! both arms, and on the throw paths in between.

use super::*;

/// The explicit-this any call, declared only in a program with an
/// optional call on a member (a declaration takes a module function
/// index that later symbol names spell).
pub(crate) const CALL_WITH_THIS: &str = "__torajs_any_call_with_this";

pub(crate) fn declare(
    ast: &crate::ast::Ast,
    module: &mut crate::ssa::Module,
    fn_table: &mut crate::ssa::FnTable,
) {
    if ast.optchain.callee_calls.is_empty() {
        return;
    }
    crate::ssa_lower::declare_intrinsic(
        module,
        fn_table,
        CALL_WITH_THIS,
        &[Type::Any, Type::Any, Type::Ptr, Type::I64],
        Type::Any,
    );
}

/// Evaluate `obj`, hand it back parked for the callee read, and answer
/// the receiver's box with its throw-path token.
pub(super) fn hold(ctx: &mut LowerCtx<'_>, obj: ExprId) -> (Operand, usize) {
    let recv = ctx.lower_expr(obj);
    let ty = ctx.operand_ty(&recv);
    let boxed = if matches!(ty, Type::Any) {
        let cb = ctx.cur_block;
        ctx.emit_any_rc_inc_in(cb, recv);
        recv
    } else {
        if ty.is_refcounted() {
            ctx.emit_rc_inc(recv);
        }
        ctx.box_to_any(recv)
    };
    ctx.redispatch_lowered = Some((obj, recv));
    let tok = ctx.push_throw_temp(boxed, Type::Any);
    (boxed, tok)
}

/// Unpark the receiver's box and release it.
pub(super) fn finish(ctx: &mut LowerCtx<'_>, this: Option<(Operand, usize)>) {
    if let Some((t, tok)) = this {
        ctx.unpark_owned_temp(Some(tok));
        ctx.emit_drop_value(t, Type::Any);
    }
}

pub(super) fn call_fn(ctx: &LowerCtx<'_>) -> crate::ssa::Kernel {
    ctx.fn_table
        .kernel(CALL_WITH_THIS)
        .expect("declared where an optional call on a member is")
}
