//! A parameter an update through an assertion steps (`(k as any)++` on
//! `k: string`): its binding holds an `any` value from the function's
//! entry (`Ast::held_any_params`), while the signature keeps the
//! parameter's type, so a typed caller passes what it always passed.

use crate::ssa::{Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;

/// The incoming value of parameter `p` of `owner` and its type as the
/// body's binding holds it: boxed when the binding holds an `any` value.
/// The box is as rc-neutral as every box is; the binding is written in
/// the body, so it takes a stake of its own (`materialize_one_param`).
pub(crate) fn entry(
    ctx: &mut LowerCtx<'_>,
    owner: &str,
    p: &str,
    pid: ValueId,
    ty: Type,
) -> (ValueId, Type) {
    if ty == Type::Any || ctx.ast.held_any_params.is_empty() {
        return (pid, ty);
    }
    if !(ctx.ast.held_any_params).contains(&(owner.to_string(), p.to_string())) {
        return (pid, ty);
    }
    match ctx.box_to_any(Operand::Value(pid)) {
        Operand::Value(v) => (v, Type::Any),
        other => panic!("ssa-lower: a boxed parameter is no value: {other:?}"),
    }
}
