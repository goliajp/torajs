//! The kernel call behind `util.types.isPromise`
//! (`modules::load_builtin::sources::node_util_types`): `__torajs_is_promise(v)`
//! answers whether `v` carries a promise's internal slots, read off the
//! heap header, so the test runs no `then` and leaves a rejection's
//! handled state alone. Routed here from the synthesized-name dispatch
//! in `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls it, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee name this file lowers.
pub(crate) const IS_PROMISE: &str = "__torajs_is_promise";

/// The checker's type of the kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    (name == IS_PROMISE).then(|| T::Function(vec![T::Any], Box::new(T::Boolean)))
}

/// Declare the kernel; the caller does so only when the program names
/// it.
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    // the value borrowed
    declare_intrinsic(module, fn_table, IS_PROMISE, &[Type::Any], Type::Bool);
}

/// The argument goes in as an AnyValue, boxed (and released after the
/// call) when its static type is not `any`; the kernel never throws.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    if args.len() != 1 {
        return None;
    }
    let is_borrow = matches!(
        ctx.ast.get_expr(args[0]),
        Expr::Ident(_) | Expr::UndefSlot(_) | Expr::Member { .. }
    );
    let raw = ctx.lower_expr(args[0]);
    let raw_ty = ctx.operand_ty(&raw);
    let (v_op, boxed) = if raw_ty == Type::Any {
        (raw, false)
    } else {
        (ctx.box_owned_from_expr(args[0], raw, is_borrow), true)
    };
    let f = ctx
        .fn_table
        .kernel(IS_PROMISE)
        .expect("declared with its kernel");
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::call(f, vec![v_op]), Type::Bool, None);
    if boxed {
        ctx.emit_drop_value(v_op, Type::Any);
    }
    Some(Operand::Value(v))
}
