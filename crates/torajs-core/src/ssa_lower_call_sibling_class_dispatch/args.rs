//! The arguments of a by-name method call: lowered with what the call
//! holds, and released once it returns.

use crate::ast::ExprId;
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower::call_hold::Holds;

/// What lowering the arguments left for the call to release.
pub(super) struct Temps {
    holds: Holds,
    toks: Vec<usize>,
    owned: Vec<(ExprId, Operand)>,
}

/// Lower `head`, the arguments of `callee`, after the receiver `recv`,
/// holding both across the call; the `i`-th argument against `tys[i]`,
/// the parameter it binds. An owned argument temp is the call's to
/// release, and a throw in a later argument or in the callee drops it
/// on the way out.
pub(super) fn lower(
    ctx: &mut LowerCtx<'_>,
    (recv_id, recv_op): (ExprId, Operand),
    (callee, head): (ExprId, &[ExprId]),
    tys: &[Type],
) -> (Vec<Operand>, Temps) {
    let mut holds = Holds::default();
    holds.take(ctx, recv_id, recv_op);
    let mut toks: Vec<usize> = Vec::new();
    let mut ops: Vec<Operand> = Vec::with_capacity(head.len());
    for (i, a) in head.iter().enumerate() {
        let v = ctx.lower_indirect_arg(*a, tys.get(i), (ctx.expr_types.get(&callee), i));
        if let Some((op, ty)) = ctx.throw_temp_of(*a, &v) {
            toks.push(ctx.push_throw_temp(op, ty));
        }
        holds.take(ctx, *a, v);
        ops.push(v);
    }
    let owned: Vec<(ExprId, Operand)> = (head.iter().zip(ops.iter()))
        .filter(|(a, _)| ctx.expr_owned_shape(**a))
        .map(|(a, op)| (*a, *op))
        .collect();
    (ops, Temps { holds, toks, owned })
}

impl Temps {
    /// Release what the call held, with the values its argument
    /// conversion minted (`coerce_owned`).
    pub(super) fn release(self, ctx: &mut LowerCtx<'_>, coerce_owned: Vec<(Operand, Type)>) {
        for t in self.toks {
            ctx.pop_throw_temp(t);
        }
        self.holds.release(ctx);
        for (op, ty) in coerce_owned {
            ctx.emit_drop_value(op, ty);
        }
        for (a, op) in self.owned {
            ctx.release_owned_temp(a, &op);
        }
    }
}
