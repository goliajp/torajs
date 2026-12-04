//! A substring view handed to a String kernel as a string argument.
//!
//! `Type::Substr` (`s[i]`, `s.charAt(i)`, a split part, `for (const ch
//! of s)`, a view's `slice`) is a separate layout from an owned `Str`,
//! and the plain String kernels read the owned layout only: handed a
//! view, they read its parent pointer and offset as text, and
//! `"x-y".indexOf(s[1])` answered -1 while `s[1] === "-"` was true.
//!
//! [`twin`] swaps such a call to the kernel's `_v` twin
//! ([`intrinsics`]), which reads every string
//! operand by its header flags: no copy, and the choice is made here
//! from static types, so a call on owned strings is the same call it
//! always was.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

pub(crate) mod intrinsics;

/// The `_v` twin of `target` when an operand of `argv` is statically a
/// substring view, with `argv` completed to the twin's arity (the 1-arg
/// searches gain the position their spec step defaults to); `target`
/// itself otherwise.
pub(crate) fn twin(
    ctx: &LowerCtx<'_>,
    target: crate::ssa::Kernel,
    argv: &mut Vec<Operand>,
) -> crate::ssa::Kernel {
    if !argv.iter().any(|op| ctx.operand_ty(op) == Type::Substr) {
        return target;
    }
    let i = &ctx.intrinsics;
    let f = &i.str_arg;
    // §22.1.3.{9,8,23}: indexOf / includes / startsWith start at 0;
    // §22.1.3.{7,11}: endsWith ends at, and lastIndexOf searches back
    // from, the length, which the kernels clamp i64::MAX to
    let (pick, default_pos): (fn(&intrinsics::TwinIds) -> crate::ssa::Kernel, _) = match target {
        t if t == i.str_index_of => (|v| v.index_of_from_v, Some(0)),
        t if t == i.str_includes => (|v| v.includes_from_v, Some(0)),
        t if t == i.str_starts_with => (|v| v.starts_with_from_v, Some(0)),
        t if t == i.str_ends_with => (|v| v.ends_with_from_v, Some(i64::MAX)),
        t if t == i.str_last_index_of => (|v| v.last_index_of_from_v, Some(i64::MAX)),
        t if t == f.index_of_from => (|v| v.index_of_from_v, None),
        t if t == f.includes_from => (|v| v.includes_from_v, None),
        t if t == f.starts_with_from => (|v| v.starts_with_from_v, None),
        t if t == f.ends_with_from => (|v| v.ends_with_from_v, None),
        t if t == f.last_index_of_from => (|v| v.last_index_of_from_v, None),
        t if t == i.str_replace => (|v| v.replace_v, None),
        t if t == i.str_replace_all => (|v| v.replace_all_v, None),
        t if t == i.str_replace_fn => (|v| v.replace_fn_v, None),
        t if t == i.str_replace_all_fn => (|v| v.replace_all_fn_v, None),
        t if t == i.str_pad_start => (|v| v.pad_start_v, None),
        t if t == i.str_pad_end => (|v| v.pad_end_v, None),
        t if t == i.str_split => (|v| v.split_v, None),
        t if t == i.str_split_count => (|v| v.split_count_v, None),
        // every other kernel this is asked about takes no string
        // argument, or reads views already (localeCompare)
        _ => return target,
    };
    let twin = pick(&view_twins(ctx));
    if let Some(pos) = default_pos {
        argv.push(Operand::ConstI64(pos));
    }
    twin
}

/// The `_v` twins, declared for every program that names a method
/// [`intrinsics::is_twin_method`] takes, the only lowerings that ask for
/// one.
pub(crate) fn view_twins(ctx: &LowerCtx<'_>) -> intrinsics::TwinIds {
    ctx.intrinsics
        .str_arg
        .twins
        .expect("a String method is_twin_method takes declares the view twins")
}

/// `<Substr>.{indexOf,lastIndexOf,includes,startsWith,endsWith}(args)`.
/// The arguments take the Str lane's spec road (ToString / IsRegExp
/// slots, `undefined` substitutions, numeric positions); the 1-arg
/// call with an owned needle keeps its view-receiver kernel, and every
/// other shape (a position argument, a view needle, `lastIndexOf`) goes
/// to a `_from` twin, which reads the receiver in place too.
pub(crate) fn lower_substr_search(
    ctx: &mut LowerCtx<'_>,
    method: &str,
    args: &[ExprId],
    recv_op: Operand,
) -> Operand {
    let owned_base = ctx.temps.argv_owned.len();
    let mut argv = vec![recv_op];
    crate::ssa_lower_str_str_argv::populate_argv(ctx, method, args, recv_op, &mut argv);
    crate::ssa_lower_str_str_defaults::fill_missing(ctx, method, args, recv_op, &mut argv);
    let i = &ctx.intrinsics;
    let view_kernel = match method {
        "indexOf" => Some((i.substr_index_of, Type::I64)),
        "includes" => Some((i.substr_includes, Type::Bool)),
        "startsWith" => Some((i.substr_starts_with, Type::Bool)),
        "endsWith" => Some((i.substr_ends_with, Type::Bool)),
        _ => None,
    };
    if let Some((target, ret_ty)) = view_kernel
        && args.len() <= 1
        && ctx.operand_ty(&argv[1]) != Type::Substr
    {
        let v = ctx
            .f
            .append_inst(ctx.cur_block, InstKind::call(target, argv), ret_ty, None);
        crate::ssa_lower_str_str_intrinsic::drain_owned_temps(ctx, owned_base);
        return Operand::Value(v);
    }
    crate::ssa_lower_str_str_intrinsic::dispatch_intrinsic(ctx, method, args, argv, owned_base)
}
