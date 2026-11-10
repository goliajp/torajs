//! The two kernel calls behind the built-in `child_process` module
//! (`modules::load_builtin::sources::node_child_process`):
//! `__torajs_cp_run(argv, env, cwd, input, flags)` runs one program to
//! its end and answers what it printed and how it ended, as strings;
//! `__torajs_cp_utf8(raw)` decodes the bytes a Latin-1 string spells
//! as UTF-8. Routed here from the synthesized-name dispatch in
//! `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls them, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ssa::id_hash::HashMap;

use crate::ast::ExprId;
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic, intern_arr_layout};

/// The callee names this file lowers.
pub(crate) const RUN: &str = "__torajs_cp_run";
pub(crate) const UTF8: &str = "__torajs_cp_utf8";

/// The checker's type of each kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    Some(match name {
        RUN => T::Function(
            vec![T::String, T::String, T::String, T::String, T::Number],
            Box::new(T::Array(Box::new(T::String))),
        ),
        UTF8 => T::Function(vec![T::String], Box::new(T::String)),
        _ => return None,
    })
}

/// Declare both kernels; the caller does so only when the program
/// names either.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    // the strings borrowed; an owned array of owned Strs answered
    let run_params = [Type::Str, Type::Str, Type::Str, Type::Str, Type::F64];
    declare_intrinsic(module, fn_table, RUN, &run_params, Type::Ptr);
    // the string borrowed, an owned Str answered
    declare_intrinsic(module, fn_table, UTF8, &[Type::Str], Type::Str);
}

/// The string arguments go in borrowed and are released after the
/// call; the flags go in as a double. Neither kernel throws.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    let (strings, ret) = if name == RUN {
        let arr_id = intern_arr_layout(ctx.arr_layouts, Type::Str);
        (4, Type::Arr(arr_id))
    } else {
        (1, Type::Str)
    };
    let arity = if name == RUN { 5 } else { 1 };
    if args.len() != arity {
        return None;
    }
    let mut ops = Vec::with_capacity(arity);
    // each lowered argument, and the Str made from it when it was not
    // one already (a string in an `any` slot, a substring view)
    let mut lowered = Vec::with_capacity(strings);
    for &arg in &args[..strings] {
        let raw = ctx.lower_expr(arg);
        let ty = ctx.operand_ty(&raw);
        let made = (ty != Type::Str).then(|| ctx.coerce_to_str(raw, ty));
        ops.push(made.unwrap_or(raw));
        lowered.push((arg, raw, made));
    }
    if name == RUN {
        let flags = ctx.lower_expr(args[4]);
        ops.push(ctx.coerce_to_f64(flags));
    }
    let f = ctx.fn_table[name];
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::Call(f, ops), ret, None);
    for (arg, raw, made) in lowered {
        if let Some(made) = made {
            ctx.emit_drop_value(made, Type::Str);
        }
        ctx.release_owned_temp(arg, &raw);
    }
    Some(Operand::Value(v))
}
