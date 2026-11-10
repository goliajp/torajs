//! The two kernel calls behind the built-in `os` module
//! (`modules::load_builtin::sources::node_os`): `__torajs_os_text(which)`
//! answers a text fact about the host, `__torajs_os_number(which,
//! index)` a number. Routed here from the synthesized-name dispatch in
//! `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls them, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ssa::id_hash::HashMap;

use crate::ast::ExprId;
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee names this file lowers.
pub(crate) const TEXT: &str = "__torajs_os_text";
pub(crate) const NUMBER: &str = "__torajs_os_number";

/// The checker's type of each kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    Some(match name {
        TEXT => T::Function(vec![T::Number], Box::new(T::String)),
        NUMBER => T::Function(vec![T::Number, T::Number], Box::new(T::Number)),
        _ => return None,
    })
}

/// Declare both kernels; the caller does so only when the program
/// names either.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    // an owned Str
    declare_intrinsic(module, fn_table, TEXT, &[Type::F64], Type::Str);
    declare_intrinsic(module, fn_table, NUMBER, &[Type::F64, Type::F64], Type::F64);
}

/// Every argument goes in as a double; neither kernel throws.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    let (arity, ret) = if name == TEXT {
        (1, Type::Str)
    } else {
        (2, Type::F64)
    };
    if args.len() != arity {
        return None;
    }
    let mut ops = Vec::with_capacity(arity);
    for &arg in args {
        let v = ctx.lower_expr(arg);
        ops.push(ctx.coerce_to_f64(v));
    }
    let f = ctx.fn_table[name];
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::Call(f, ops), ret, None);
    Some(Operand::Value(v))
}
