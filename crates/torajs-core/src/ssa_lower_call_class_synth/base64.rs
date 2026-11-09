//! The kernel calls behind the injected `atob` / `btoa` functions
//! (`ast::injected_globals::base64`), all in torajs-buffer: each
//! direction's validity test and its conversion. Routed here from the
//! synthesized-name dispatch in `ssa_lower_call_class_synth`.
//!
//! Each direction is declared only for a program that calls one of its
//! two kernels, as every declaration takes a module function index that
//! later symbol names spell.

use crate::ssa::id_hash::HashMap;

use crate::ast::ExprId;
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee names this file lowers.
pub(crate) const BTOA_VALID: &str = "__torajs_btoa_valid";
pub(crate) const BTOA: &str = "__torajs_btoa";
pub(crate) const ATOB_VALID: &str = "__torajs_atob_valid";
pub(crate) const ATOB: &str = "__torajs_atob";

/// Every kernel takes one borrowed Str; the tests answer a boolean,
/// the conversions an owned Str. None leaves a pending throw.
fn ret(name: &str) -> Option<Type> {
    match name {
        BTOA_VALID | ATOB_VALID => Some(Type::Bool),
        BTOA | ATOB => Some(Type::Str),
        _ => None,
    }
}

pub(crate) fn is_kernel(name: &str) -> bool {
    ret(name).is_some()
}

/// The checker's type of each kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    let ret = match ret(name)? {
        Type::Bool => T::Boolean,
        _ => T::String,
    };
    Some(T::Function(vec![T::String], Box::new(ret)))
}

/// Declare the encode kernels (`btoa`) or the decode ones (`atob`); the
/// caller does so only for the direction the program names.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>, decode: bool) {
    let names = if decode {
        [ATOB_VALID, ATOB]
    } else {
        [BTOA_VALID, BTOA]
    };
    for name in names {
        let ret = ret(name).expect("a kernel of this file");
        declare_intrinsic(module, fn_table, name, &[Type::Str], ret);
    }
}

/// The string goes in borrowed and is released after the call.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    let ret = ret(name)?;
    let [arg] = args else { return None };
    let raw = ctx.lower_expr(*arg);
    let ty = ctx.operand_ty(&raw);
    let made = (ty != Type::Str).then(|| ctx.coerce_to_str(raw, ty));
    let f = ctx.fn_table[name];
    let cur_block = ctx.cur_block;
    let v = ctx.f.append_inst(
        cur_block,
        InstKind::Call(f, vec![made.unwrap_or(raw)]),
        ret,
        None,
    );
    if let Some(made) = made {
        ctx.emit_drop_value(made, Type::Str);
    }
    ctx.release_owned_temp(*arg, &raw);
    Some(Operand::Value(v))
}
