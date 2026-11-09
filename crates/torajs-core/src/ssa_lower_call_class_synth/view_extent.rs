//! The kernel call behind the injected `structuredClone`'s view copy
//! (`ast::injected_globals::structured_clone_src`):
//! `__torajs_view_extent(v)` answers 1 for a view whose length tracks
//! its buffer, 0 for a fixed-length one, -1 for a view out of bounds or
//! over a detached buffer, and -2 for a value that is no view (in
//! torajs-buffer). Routed here from the synthesized-name dispatch in
//! `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls it, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ssa::id_hash::HashMap;

use crate::ast::ExprId;
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee name this file lowers.
pub(crate) const VIEW_EXTENT: &str = "__torajs_view_extent";

/// The checker's type of the kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    (name == VIEW_EXTENT).then(|| T::Function(vec![T::Any], Box::new(T::Number)))
}

/// Declare the kernel; the caller does so only when the program names
/// it.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    // the value borrowed
    declare_intrinsic(module, fn_table, VIEW_EXTENT, &[Type::Any], Type::I64);
}

/// The argument goes in as a borrowed AnyValue; the kernel never
/// throws.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    let [arg] = args else { return None };
    let pair = crate::ssa_lower_new::lower_borrowed_any_pair(ctx, std::slice::from_ref(arg));
    let f = ctx.fn_table[VIEW_EXTENT];
    let cur_block = ctx.cur_block;
    let v = ctx.f.append_inst(
        cur_block,
        InstKind::Call(f, vec![pair[0].0]),
        Type::I64,
        None,
    );
    crate::ssa_lower_new::release_borrowed_any_pair(ctx, pair);
    Some(Operand::Value(v))
}
