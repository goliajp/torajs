//! The kernel calls behind the injected `TextEncoder` / `TextDecoder`
//! classes (`ast::injected_globals::text_codec`), all in torajs-buffer: the UTF-8
//! label test, `encode`, `encodeInto` (its `read`, then the `written`
//! that follows from it) and `decode`. Routed here from the
//! synthesized-name dispatch in `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls one, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ssa::id_hash::HashMap;

use crate::ast::ExprId;
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee names this file lowers.
pub(crate) const LABEL: &str = "__torajs_text_label_is_utf8";
pub(crate) const ENCODE: &str = "__torajs_text_encode";
pub(crate) const ENCODE_INTO: &str = "__torajs_text_encode_into";
pub(crate) const ENCODED_LEN: &str = "__torajs_text_encoded_len";
pub(crate) const DECODE: &str = "__torajs_text_decode";

/// How one argument crosses: a borrowed Str, a borrowed AnyValue, or a
/// double. `subtle` lowers its kernels the same way.
#[derive(Clone, Copy)]
pub(super) enum Arg {
    Str,
    Any,
    Num,
}

/// Each kernel's parameters, result, and whether it can leave a
/// pending throw.
fn sig(name: &str) -> Option<(&'static [Arg], Type, bool)> {
    Some(match name {
        LABEL => (&[Arg::Str], Type::Bool, false),
        // the array, or a pending RangeError past the length limit
        ENCODE => (&[Arg::Str], Type::Any, true),
        // a destination that is no Uint8Array is a TypeError; the count
        // comes back as an integer, as a raising call's F64 result does
        // not lower
        ENCODE_INTO => (&[Arg::Str, Arg::Any], Type::I64, true),
        ENCODED_LEN => (&[Arg::Str, Arg::Num], Type::F64, false),
        // no BufferSource, or a fatal decoder's ill-formed input
        DECODE => (&[Arg::Any, Arg::Any, Arg::Num], Type::Str, true),
        _ => return None,
    })
}

/// The checker's type of each kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    let (params, ret, _) = sig(name)?;
    Some(checker_ty(params, ret))
}

/// The checker's type of a kernel with these parameters and result.
pub(super) fn checker_ty(params: &[Arg], ret: Type) -> crate::check::Type {
    use crate::check::Type as T;
    let param = |a: &Arg| match a {
        Arg::Str => T::String,
        Arg::Any => T::Any,
        Arg::Num => T::Number,
    };
    let ret = match ret {
        Type::Bool => T::Boolean,
        Type::Any => T::Any,
        Type::Str => T::String,
        _ => T::Number,
    };
    T::Function(params.iter().map(param).collect(), Box::new(ret))
}

/// Declare every kernel; the caller does so only when the program
/// names one.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    for name in [LABEL, ENCODE, ENCODE_INTO, ENCODED_LEN, DECODE] {
        let (params, ret, _) = sig(name).expect("a kernel of this file");
        declare_kernel(module, fn_table, name, params, ret);
    }
}

/// Declare one kernel with these parameters and result.
pub(super) fn declare_kernel(
    module: &mut Module,
    fn_table: &mut HashMap<String, FuncId>,
    name: &str,
    params: &[Arg],
    ret: Type,
) {
    let params: Vec<Type> = (params.iter())
        .map(|a| match a {
            Arg::Str => Type::Str,
            Arg::Any => Type::Any,
            Arg::Num => Type::F64,
        })
        .collect();
    declare_intrinsic(module, fn_table, name, &params, ret);
}

/// Strings and AnyValues go in borrowed and are released after the
/// call, numbers as doubles; a raising kernel's call is followed by
/// the throw check.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    let (params, ret, raises) = sig(name)?;
    lower_kernel_call(ctx, name, (params, ret, raises), args)
}

/// The call of a declared kernel with this signature (`try_lower`'s
/// body, shared with `subtle`).
pub(super) fn lower_kernel_call(
    ctx: &mut LowerCtx<'_>,
    name: &str,
    (params, ret, raises): (&[Arg], Type, bool),
    args: &[ExprId],
) -> Option<Operand> {
    if args.len() != params.len() {
        return None;
    }
    let mut ops = Vec::with_capacity(args.len());
    let mut strs = Vec::new();
    let mut anys = Vec::new();
    for (&arg, kind) in args.iter().zip(params) {
        match kind {
            Arg::Str => {
                let raw = ctx.lower_expr(arg);
                let ty = ctx.operand_ty(&raw);
                let made = (ty != Type::Str).then(|| ctx.coerce_to_str(raw, ty));
                ops.push(made.unwrap_or(raw));
                strs.push((arg, raw, made));
            }
            Arg::Any => {
                let pair =
                    crate::ssa_lower_new::lower_borrowed_any_pair(ctx, std::slice::from_ref(&arg));
                ops.push(pair[0].0);
                anys.push(pair);
            }
            Arg::Num => {
                let v = ctx.lower_expr(arg);
                ops.push(ctx.coerce_to_f64(v));
            }
        }
    }
    let f = ctx.fn_table[name];
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::Call(f, ops), ret, None);
    for (arg, raw, made) in strs {
        if let Some(made) = made {
            ctx.emit_drop_value(made, Type::Str);
        }
        ctx.release_owned_temp(arg, &raw);
    }
    for pair in anys {
        crate::ssa_lower_new::release_borrowed_any_pair(ctx, pair);
    }
    if raises {
        ctx.emit_throw_check(None);
    }
    Some(Operand::Value(v))
}
