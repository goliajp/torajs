//! The kernel calls behind the injected `TextEncoder` / `TextDecoder`
//! classes (`ast::injected_globals::text_codec`): in torajs-text-codec
//! the UTF-8 label test, `encode`, `encodeInto` (its `read`, then the
//! `written` that follows from it) and the UTF-8 `decode`; in
//! torajs-text-legacy the decode kernel of each other encoding the
//! constructor accepts, and the label lookup, name and dispatch kernels
//! of a decoder whose label is read at run time. Routed here from the
//! synthesized-name dispatch in `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls one, as every declaration
//! takes a module function index that later symbol names spell; the
//! kernels past the UTF-8 five only where the program names each.

use std::collections::HashSet;

use torajs_encoding::{Encoding, Family};

use crate::ast::{Ast, Expr, ExprId};
use crate::ssa::{InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee names this file lowers.
pub(crate) const LABEL: &str = "__torajs_text_label_is_utf8";
pub(crate) const ENCODE: &str = "__torajs_text_encode";
pub(crate) const ENCODE_INTO: &str = "__torajs_text_encode_into";
pub(crate) const ENCODED_LEN: &str = "__torajs_text_encoded_len";
pub(crate) const DECODE: &str = "__torajs_text_decode";
const LABEL_INDEX: &str = "__torajs_text_label_index";
const ENCODING_NAME: &str = "__torajs_text_encoding_name";
const DECODE_KIND: &str = "__torajs_text_decode_kind";

/// The encoding has a decode kernel of its own: every encoding the
/// `TextDecoder` constructor accepts but UTF-8.
pub(crate) fn has_kernel(e: Encoding) -> bool {
    matches!(
        e.family(),
        Family::SingleByte(_)
            | Family::XUserDefined
            | Family::Utf16(_)
            | Family::Gb18030
            | Family::Big5
            | Family::EucJp
            | Family::Iso2022Jp
            | Family::ShiftJis
            | Family::EucKr
    )
}

/// The decode kernel of each encoding [`has_kernel`] answers for, in
/// `Encoding::ALL` order: `DECODE`, `_`, then the encoding's name in
/// lowercase with `_` for `-`. Spelled out because a declaration takes
/// its name as a literal.
const DECODE_KERNELS: [&str; 38] = [
    "__torajs_text_decode_ibm866",
    "__torajs_text_decode_iso_8859_2",
    "__torajs_text_decode_iso_8859_3",
    "__torajs_text_decode_iso_8859_4",
    "__torajs_text_decode_iso_8859_5",
    "__torajs_text_decode_iso_8859_6",
    "__torajs_text_decode_iso_8859_7",
    "__torajs_text_decode_iso_8859_8",
    "__torajs_text_decode_iso_8859_8_i",
    "__torajs_text_decode_iso_8859_10",
    "__torajs_text_decode_iso_8859_13",
    "__torajs_text_decode_iso_8859_14",
    "__torajs_text_decode_iso_8859_15",
    "__torajs_text_decode_iso_8859_16",
    "__torajs_text_decode_koi8_r",
    "__torajs_text_decode_koi8_u",
    "__torajs_text_decode_macintosh",
    "__torajs_text_decode_windows_874",
    "__torajs_text_decode_windows_1250",
    "__torajs_text_decode_windows_1251",
    "__torajs_text_decode_windows_1252",
    "__torajs_text_decode_windows_1253",
    "__torajs_text_decode_windows_1254",
    "__torajs_text_decode_windows_1255",
    "__torajs_text_decode_windows_1256",
    "__torajs_text_decode_windows_1257",
    "__torajs_text_decode_windows_1258",
    "__torajs_text_decode_x_mac_cyrillic",
    "__torajs_text_decode_gbk",
    "__torajs_text_decode_gb18030",
    "__torajs_text_decode_big5",
    "__torajs_text_decode_euc_jp",
    "__torajs_text_decode_iso_2022_jp",
    "__torajs_text_decode_shift_jis",
    "__torajs_text_decode_euc_kr",
    "__torajs_text_decode_utf_16be",
    "__torajs_text_decode_utf_16le",
    "__torajs_text_decode_x_user_defined",
];

/// The decode kernel of `e`, one [`has_kernel`] answers for.
pub(crate) fn decode_kernel(e: Encoding) -> &'static str {
    let at = (Encoding::ALL.into_iter())
        .filter(|&k| has_kernel(k))
        .position(|k| k == e)
        .expect("an encoding with a decode kernel");
    DECODE_KERNELS[at]
}

/// The encoding whose decode kernel `name` is.
fn kernel_encoding(name: &str) -> Option<Encoding> {
    name.strip_prefix(DECODE)?.strip_prefix('_')?;
    (Encoding::ALL.into_iter()).find(|&e| has_kernel(e) && decode_kernel(e) == name)
}

/// `name` is a kernel this file lowers.
pub(crate) fn is_kernel(name: &str) -> bool {
    sig(name).is_some()
}

/// The kernel `name` can leave a pending throw.
pub(crate) fn raises(name: &str) -> bool {
    sig(name).is_some_and(|(_, _, raises)| raises)
}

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
        // the encoding's ordinal, or -1, as an integer: an F64 result of a
        // call whose arguments are all pointers does not lower
        LABEL_INDEX => (&[Arg::Str], Type::I64, false),
        // the name of the encoding a label the lookup accepted names
        ENCODING_NAME => (&[Arg::Str], Type::Str, false),
        DECODE_KIND => (&[Arg::Any, Arg::Any, Arg::Num], Type::Str, true),
        n if kernel_encoding(n).is_some() => (&[Arg::Any, Arg::Any, Arg::Num], Type::Str, true),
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

/// Declare the UTF-8 kernels, then each other kernel the program
/// names; the caller does so only when the program names one.
pub(crate) fn declare(ast: &Ast, module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    let named: HashSet<&str> = (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Ident(n) if n.starts_with(DECODE) || n == LABEL_INDEX || n == ENCODING_NAME => {
                Some(n.as_str())
            }
            _ => None,
        })
        .collect();
    let kernels = (Encoding::ALL.into_iter()).filter(|&e| has_kernel(e));
    let extra = (kernels.map(decode_kernel))
        .chain([LABEL_INDEX, ENCODING_NAME, DECODE_KIND])
        .filter(|n| named.contains(n));
    let base = [LABEL, ENCODE, ENCODE_INTO, ENCODED_LEN, DECODE];
    for name in base.into_iter().chain(extra) {
        let (params, ret, _) = sig(name).expect("a kernel of this file");
        declare_kernel(module, fn_table, name, params, ret);
    }
}

/// Declare one kernel with these parameters and result.
pub(super) fn declare_kernel(
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
    name: &'static str,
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
    let f = ctx.fn_table.kernel(name).expect("declared with its kernel");
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::call(f, ops), ret, None);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_decode_kernel_is_spelled_from_its_encoding() {
        let kernels: Vec<Encoding> = (Encoding::ALL.into_iter())
            .filter(|&e| has_kernel(e))
            .collect();
        assert_eq!(kernels.len(), DECODE_KERNELS.len());
        for e in kernels {
            let name = e.name().to_ascii_lowercase().replace('-', "_");
            assert_eq!(decode_kernel(e), format!("{DECODE}_{name}"));
        }
    }
}
