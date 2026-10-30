//! A slot call on a receiver whose type is an ambiguous view
//! (`ssa_lower_pass_0_5::generic_views`): a `Box<any>` binding holding a
//! `Box<number>` instance wears that instance's row, whose `get` answers
//! a float where the call, emitted with `Box<any>`'s signature, reads a
//! boxed value. No signature fits both rows, so the call dispatches by
//! name through the any lane, which finds the body by the instance's own
//! class and boxes what it takes and answers.

use crate::ast::ExprId;
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;

/// Whether the call of `method` on `recv` takes this lane: the
/// receiver is an ambiguous view and the method's name is one the any
/// lane can look up as written.
pub(crate) fn applies(ctx: &LowerCtx<'_>, recv: ExprId, method: &str) -> bool {
    ctx.proofs.ambiguous_view(ctx.expr_types.get(&recv))
        && !method.starts_with("__")
        && crate::ast::unmangle_key(method) == *method
}

/// `recv_op` (the lowered `recv`) `.method(args…)` through the any lane,
/// its answer brought to `ret_ty`, the type the call site reads.
pub(crate) fn emit(
    ctx: &mut LowerCtx<'_>,
    (recv, recv_op): (ExprId, Operand),
    method: &str,
    args: &[ExprId],
    ret_ty: Type,
) -> Operand {
    let boxed = ctx.box_to_any(recv_op);
    let tok = ctx.park_owned_temp(recv, &boxed);
    let v = crate::ssa_lower_any_method_call::emit_any_method_call(
        ctx,
        boxed,
        method,
        Operand::ConstPtrNull,
        args,
    );
    ctx.unpark_owned_temp(tok);
    ctx.release_owned_temp(recv, &boxed);
    ctx.emit_throw_check_owned(None, Operand::Value(v), Type::Any);
    crate::ssa_lower_call_closure_local::coerce_any_result(ctx, v, ret_ty)
}
