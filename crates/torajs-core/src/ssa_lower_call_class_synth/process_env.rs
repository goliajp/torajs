//! The kernel call behind the injected `process.env` object
//! (`ast::inject_process`): `__torajs_process_env_pairs()`, every
//! environment variable as a flat `NAME, VALUE` array of strings.
//!
//! Declared only for a program that calls it, for the reason the
//! `crypto` kernels are: an unconditional declaration takes a module
//! function index and renames later symbols in every program.

use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId};
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic, intern_arr_layout};

/// The callee name this file lowers.
pub(crate) const ENV_PAIRS: &str = "__torajs_process_env_pairs";

/// The checker's type of the kernel name: a `string[]`.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    (name == ENV_PAIRS).then(|| T::Function(vec![], Box::new(T::Array(Box::new(T::String)))))
}

/// Declare the kernel when `ast` calls it.
pub(crate) fn declare(ast: &Ast, module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    if !(ast.exprs.iter()).any(|e| matches!(e, Expr::Ident(n) if n == ENV_PAIRS)) {
        return;
    }
    // an owned array of owned Strs
    declare_intrinsic(module, fn_table, ENV_PAIRS, &[], Type::Ptr);
}

pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    if !args.is_empty() {
        return None;
    }
    let arr_id = intern_arr_layout(ctx.arr_layouts, Type::Str);
    let cur_block = ctx.cur_block;
    let f = ctx.fn_table[ENV_PAIRS];
    let v = ctx.f.append_inst(
        cur_block,
        InstKind::Call(f, Vec::new()),
        Type::Arr(arr_id),
        None,
    );
    Some(Operand::Value(v))
}
