//! The kernel call behind a module's `import.meta.url`
//! (`modules::import_meta`): `__torajs_import_meta_url(path)` answers
//! the `file:` URL of the module's path. Routed here from the
//! synthesized-name dispatch in `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls it, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee name this file lowers.
pub(crate) const URL: &str = "__torajs_import_meta_url";

/// The checker's type of the kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    (name == URL).then(|| T::Function(vec![T::String], Box::new(T::String)))
}

/// Declare the kernel; the caller does so only when the program names
/// it.
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    // the string borrowed, an owned Str answered
    declare_intrinsic(module, fn_table, URL, &[Type::Str], Type::Str);
}

/// The path goes in borrowed and is released after the call. The
/// kernel does not throw.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    let &[arg] = args else {
        return None;
    };
    let raw = ctx.lower_expr(arg);
    let ty = ctx.operand_ty(&raw);
    // a string in an `any` slot, or a substring view, made a Str first
    let made = (ty != Type::Str).then(|| ctx.coerce_to_str(raw, ty));
    let op = made.unwrap_or(raw);
    let f = ctx.fn_table[URL];
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::Call(f, vec![op]), Type::Str, None);
    if let Some(made) = made {
        ctx.emit_drop_value(made, Type::Str);
    }
    ctx.release_owned_temp(arg, &raw);
    Some(Operand::Value(v))
}
