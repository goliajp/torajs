//! The kernel calls behind a module's `import.meta` paths
//! (`modules::import_meta`): `__torajs_import_meta_url(path)` answers
//! the `file:` URL of the module's path, and
//! `__torajs_import_meta_path(up, rel)` / `__torajs_import_meta_dir(up,
//! rel)` the path and the directory of a built executable's module,
//! from where it sat relative to the entry.
//! Routed here from the synthesized-name dispatch in
//! `ssa_lower_call_class_synth`.
//!
//! Each is declared only for a program that calls it, as every
//! declaration takes a module function index that later symbol names
//! spell.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee names this file lowers.
pub(crate) const URL: &str = "__torajs_import_meta_url";
pub(crate) const PATH: &str = "__torajs_import_meta_path";
pub(crate) const DIR: &str = "__torajs_import_meta_dir";

/// The checker's type of each kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    Some(match name {
        URL => T::Function(vec![T::String], Box::new(T::String)),
        PATH | DIR => T::Function(vec![T::Number, T::String], Box::new(T::String)),
        _ => return None,
    })
}

/// Declare the URL kernel; the caller does so only when the program
/// names it.
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    // the string borrowed, an owned Str answered
    declare_intrinsic(module, fn_table, URL, &[Type::Str], Type::Str);
}

/// Declare the path and directory kernels; the caller does so only
/// when the program names one, and an accessor beside the executable
/// names both.
pub(crate) fn declare_beside(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    // the count a double, the string borrowed, an owned Str answered
    for name in [PATH, DIR] {
        declare_intrinsic(module, fn_table, name, &[Type::F64, Type::Str], Type::Str);
    }
}

/// The string arguments go in borrowed and are released after the
/// call, the count as a double. No kernel throws.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    let (up, path) = match (name, args) {
        (URL, &[path]) => (None, path),
        (PATH | DIR, &[up, rel]) => (Some(up), rel),
        _ => return None,
    };
    let mut ops = Vec::with_capacity(2);
    if let Some(up) = up {
        let v = ctx.lower_expr(up);
        ops.push(ctx.coerce_to_f64_tonumber(v));
    }
    let raw = ctx.lower_expr(path);
    let ty = ctx.operand_ty(&raw);
    // a string in an `any` slot, or a substring view, made a Str first
    let made = (ty != Type::Str).then(|| ctx.coerce_to_str(raw, ty));
    ops.push(made.unwrap_or(raw));
    let f = ctx.fn_table.kernel(name).expect("declared with its kernel");
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::call(f, ops), Type::Str, None);
    if let Some(made) = made {
        ctx.emit_drop_value(made, Type::Str);
    }
    ctx.release_owned_temp(path, &raw);
    Some(Operand::Value(v))
}
