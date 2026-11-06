//! `__torajs_this_binding_throw(bound)` — the derived-ctor
//! this-binding ReferenceError raiser (uninitialized / already bound),
//! split from `ssa_lower_call_class_synth.rs` (its dispatch match
//! routes here) to keep that file under the 500-line limit.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand};
use crate::ssa_lower::LowerCtx;

/// `__torajs_this_binding_throw(<bool literal>)` — the class desugar
/// plants it where a derived constructor's this-binding is read
/// uninitialized (`false`) or bound a second time (`true`): records
/// the pending catchable ReferenceError; the emitted throw-check
/// propagates it. The `false` it answers is never observed — the
/// desugar spells the checks as `flag || raise` so the expression
/// has a boolean to be.
pub(crate) fn try_lower_this_binding_throw(
    ctx: &mut LowerCtx<'_>,
    args: &[ExprId],
) -> Option<Operand> {
    let [arg] = args else { return None };
    let crate::ast::Expr::Bool(bound) = *ctx.ast.get_expr(*arg) else {
        return None;
    };
    let cur_block = ctx.cur_block;
    let raiser = ctx.intrinsics.this_binding_throw;
    ctx.f.append_void(
        cur_block,
        InstKind::Call(raiser, vec![Operand::ConstI64(i64::from(bound))]),
    );
    ctx.emit_throw_check(None);
    Some(Operand::ConstBool(false))
}
