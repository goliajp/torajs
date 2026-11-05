//! The two kernel calls behind the global `URL` class
//! (`ast::injected_globals::url`): `__torajs_url_parse(input, base,
//! flags)` answers the href of the parsed URL, `__torajs_url_part(href,
//! which)` one component of it. Both raise the class's `TypeError`s. Both live in their own runtime
//! archive, torajs-url-rt, which only a program naming them links.
//! Routed here from the synthesized-name dispatch in
//! `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls them, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ssa::id_hash::HashMap;

use crate::ast::ExprId;
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee names this file lowers.
pub(crate) const PARSE: &str = "__torajs_url_parse";
pub(crate) const PART: &str = "__torajs_url_part";

/// The checker's type of each kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    Some(match name {
        PARSE => T::Function(vec![T::String, T::String, T::Number], Box::new(T::String)),
        PART => T::Function(vec![T::String, T::Number], Box::new(T::String)),
        _ => return None,
    })
}

/// Declare both kernels; the caller does so only when the program
/// names either.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    // the strings borrowed, an owned Str answered
    let parse_params = [Type::Str, Type::Str, Type::F64];
    declare_intrinsic(module, fn_table, PARSE, &parse_params, Type::Str);
    declare_intrinsic(module, fn_table, PART, &[Type::Str, Type::F64], Type::Str);
}

/// The string arguments go in borrowed and are released after the
/// call; the number goes in as a double. Either kernel may record a
/// pending throw, checked once the arguments are released.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    let strings = if name == PARSE { 2 } else { 1 };
    if args.len() != strings + 1 {
        return None;
    }
    let mut ops = Vec::with_capacity(args.len());
    // each lowered argument, and the Str made from it when it was not
    // one already (a substring view)
    let mut lowered = Vec::with_capacity(strings);
    for &arg in &args[..strings] {
        let raw = ctx.lower_expr(arg);
        let ty = ctx.operand_ty(&raw);
        let made = (ty != Type::Str).then(|| ctx.coerce_to_str(raw, ty));
        ops.push(made.unwrap_or(raw));
        lowered.push((arg, raw, made));
    }
    let number = ctx.lower_expr(args[strings]);
    ops.push(ctx.coerce_to_f64(number));
    let f = ctx.fn_table[name];
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::Call(f, ops), Type::Str, None);
    for (arg, raw, made) in lowered {
        if let Some(made) = made {
            ctx.emit_drop_value(made, Type::Str);
        }
        ctx.release_owned_temp(arg, &raw);
    }
    ctx.emit_throw_check(None);
    Some(Operand::Value(v))
}
