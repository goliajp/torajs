//! The kernel call behind the injected `process.env` object
//! (`ast::inject_process`): `__torajs_process_env_pairs()`, every
//! environment variable as a flat `NAME, VALUE` array of strings.
//!
//! Declared only for a program that calls it, for the reason the
//! `crypto` kernels are: an unconditional declaration takes a module
//! function index and renames later symbols in every program.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic, intern_arr_layout};

/// The callee name this file lowers.
pub(crate) const ENV_PAIRS: &str = "__torajs_process_env_pairs";

/// The checker's type of the kernel name: a `string[]`.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    (name == ENV_PAIRS).then(|| T::Function(vec![], Box::new(T::Array(Box::new(T::String)))))
}

/// Declare the kernel; the caller does so only when the program names
/// it.
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    // an owned array of owned Strs
    declare_intrinsic(module, fn_table, ENV_PAIRS, &[], Type::Ptr);
}

pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    if !args.is_empty() {
        return None;
    }
    let arr_id = intern_arr_layout(ctx.arr_layouts, Type::Str);
    let cur_block = ctx.cur_block;
    let f = ctx
        .fn_table
        .kernel(ENV_PAIRS)
        .expect("declared with its kernel");
    let v = ctx.f.append_inst(
        cur_block,
        InstKind::call(f, Vec::new()),
        Type::Arr(arr_id),
        None,
    );
    Some(Operand::Value(v))
}
