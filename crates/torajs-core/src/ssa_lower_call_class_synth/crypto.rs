//! The two kernel calls behind the injected `crypto` object
//! (`ast::inject_crypto_and_dom_exception`):
//! `__torajs_crypto_random_fill(view)` and
//! `__torajs_crypto_random_uuid()`. Routed here from the synthesized-
//! name dispatch in `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls them: every declaration
//! takes a module function index, and later functions spell theirs in
//! their symbol names, so an unconditional one would rename symbols in
//! programs that never touch `crypto`.

use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId};
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee names this file lowers.
pub(crate) const RANDOM_FILL: &str = "__torajs_crypto_random_fill";
pub(crate) const RANDOM_UUID: &str = "__torajs_crypto_random_uuid";

/// The checker's type of each kernel name: the fill answers which
/// step rejected the view (the method around it throws the
/// DOMException and answers its own argument), the UUID a string.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    match name {
        RANDOM_FILL => Some(T::Function(vec![T::Any], Box::new(T::Number))),
        RANDOM_UUID => Some(T::Function(vec![], Box::new(T::String))),
        _ => None,
    }
}

/// Declare both kernels when `ast` calls either.
pub(crate) fn declare(ast: &Ast, module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    let used = (ast.exprs.iter())
        .any(|e| matches!(e, Expr::Ident(n) if n == RANDOM_FILL || n == RANDOM_UUID));
    if !used {
        return;
    }
    // the view borrowed, the rejection status answered; a value that
    // is no view at all leaves a pending TypeError
    declare_intrinsic(module, fn_table, RANDOM_FILL, &[Type::Any], Type::I64);
    // an owned Str
    declare_intrinsic(module, fn_table, RANDOM_UUID, &[], Type::Str);
}

pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    match name {
        RANDOM_FILL => lower_random_fill(ctx, args),
        RANDOM_UUID => lower_random_uuid(ctx, args),
        _ => None,
    }
}

/// The view goes in borrowed (boxed when its static type is not any)
/// and the rejection status comes back; a value that is no view at all
/// leaves a pending TypeError.
fn lower_random_fill(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    let [arg] = args else { return None };
    let ops = crate::ssa_lower_new::lower_borrowed_any_pair(ctx, std::slice::from_ref(arg));
    let view = ops[0].0;
    let cur_block = ctx.cur_block;
    let f = ctx.fn_table[RANDOM_FILL];
    let status = ctx
        .f
        .append_inst(cur_block, InstKind::Call(f, vec![view]), Type::I64, None);
    crate::ssa_lower_new::release_borrowed_any_pair(ctx, ops);
    ctx.emit_throw_check(None);
    Some(Operand::Value(status))
}

fn lower_random_uuid(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    if !args.is_empty() {
        return None;
    }
    let cur_block = ctx.cur_block;
    let f = ctx.fn_table[RANDOM_UUID];
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::Call(f, Vec::new()), Type::Str, None);
    ctx.emit_throw_check(None);
    Some(Operand::Value(v))
}
