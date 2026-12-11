//! `Proxy.revocable(target, handler)` lowering per §28.2.2.1 —
//! RFC 20260823-proxy-substrate 刀 3.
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
        refuse_alias(ctx, *ns_id);
        return None;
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
/// P.revocable(..)`). The members of that value are typed on their own
/// and do not yet agree with its runtime shape, so the call is refused
/// here rather than reaching the callee resolver as an unknown shape.
fn refuse_alias(ctx: &LowerCtx<'_>, recv: ExprId) {
    if matches!(
        ctx.expr_types.get(&recv),
        Some(crate::check::Type::Object("Proxy"))
    ) {
        crate::unsupported::unsupported(
            "a member of the Proxy constructor read through an alias".to_string(),
        );
    }
}
