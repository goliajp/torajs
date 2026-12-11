//! `Proxy.revocable(target, handler)` lowering per §28.2.2.1.
//!
//! Statics wedge in the `Iterator.from` shape. Both arguments box to
//! `any` — and a literal argument takes the dynobj lane for the same
//! reason `new Proxy` does (`ssa_lower_new::lower_proxy`): a proxy
//! reaches its target and its handler only through the any lane.

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    let Expr::Member { obj: ns_id, name } = ctx.ast.get_expr(callee) else {
        return None;
    };
    if !matches!(ctx.ast.get_expr(*ns_id), Expr::Ident(ns) if ns == "Proxy") {
        return lower_alias(ctx, callee, *ns_id, name, args);
    }
    if name != "revocable" {
        return None;
    }
    let ops = crate::ssa_lower_new::lower_borrowed_any_pair(ctx, args);
    let argv: Vec<Operand> = ops.iter().map(|(op, _, _)| *op).collect();
    let cur_block = ctx.cur_block;
    let v = ctx.f.append_inst(
        cur_block,
        InstKind::call(ctx.intrinsics.proxy_revocable, argv),
        Type::Any,
        None,
    );
    crate::ssa_lower_new::release_borrowed_any_pair(ctx, ops);
    ctx.check_kernel();
    Some(Operand::Value(v))
}

/// A member call whose receiver the checker types as the Proxy
/// constructor but which is not the bare `Proxy` (`const P = Proxy;
/// P.revocable(..)`). The receiver holds the constructor object, and
/// its members live on that value, so the runtime method dispatcher
/// answers the call as it does for an `any` alias.
fn lower_alias(
    ctx: &mut LowerCtx<'_>,
    callee: ExprId,
    recv: ExprId,
    name: &str,
    args: &[ExprId],
) -> Option<Operand> {
    if !matches!(
        ctx.expr_types.get(&recv),
        Some(crate::check::Type::Object("Proxy"))
    ) {
        return None;
    }
    let name = name.to_string();
    Some(crate::ssa_lower_any_method_call::lower_claimed(
        ctx, callee, recv, &name, args,
    ))
}
