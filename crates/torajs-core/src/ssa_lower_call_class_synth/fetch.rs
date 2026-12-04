//! The kernel call behind the injected `fetch`
//! (`ast::injected_globals::inject_fetch`): `__torajs_fetch(url,
//! method, headers, body, hasBody)` sends the request and answers the
//! promise of the response string the injected `Response` is built
//! from, through the one runtime entry a `--deny-net` build replaces.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// The callee name this file lowers.
pub(crate) const KERNEL: &str = "__torajs_fetch";

/// `__torajs_fetch_abortable(url, method, headers, body, hasBody)`:
/// [`KERNEL`] for a request the program may abort, whose promise
/// settles once the response's head is whole. Its own runtime entry, so
/// that a program whose `fetch` takes no signal links none of that
/// path. Declared with [`ABORT`].
pub(crate) const ABORTABLE: &str = "__torajs_fetch_abortable";

/// `__torajs_fetch_abort(p)`: abort the request whose promise `p`
/// [`ABORTABLE`] answered; 1 when one was in flight, else 0. Declared
/// only for a program whose injected `fetch` takes a signal.
pub(crate) const ABORT: &str = "__torajs_fetch_abort";

/// `__torajs_fetch_body(p)`: the promise of the body of the request
/// whose promise `p` [`ABORTABLE`] answered, which then settles once
/// the head is whole. Declared with [`ABORT`].
pub(crate) const BODY: &str = "__torajs_fetch_body";

/// The GET of a `fetch(url)` the injection left free, which answers
/// the promise of a native Response cell
/// (`ssa_lower_call_bun_runtime::lower_fetch`).
pub(crate) const CELL_KERNEL: &str = "__torajs_fetch_response";

/// `response.text()` on the native cell
/// (`ssa_lower_call_bun_runtime::try_lower_response_text`).
pub(crate) const TEXT_KERNEL: &str = "__torajs_response_text";

/// Declares [`CELL_KERNEL`] and [`TEXT_KERNEL`] for a program whose
/// `fetch` the injection left free (`Ast::fetch_left_free`).
pub(crate) fn declare_cell(
    module: &mut crate::ssa::Module,
    fn_table: &mut crate::ssa::FnTable,
    ast: &crate::ast::Ast,
) {
    if ast.fetch_left_free {
        let declare = crate::ssa_lower::declare_intrinsic;
        declare(module, fn_table, CELL_KERNEL, &[Type::Str], Type::Promise);
        declare(
            module,
            fn_table,
            TEXT_KERNEL,
            &[Type::Response],
            Type::Promise,
        );
    }
}

/// Declares [`ABORTABLE`], [`ABORT`] and [`BODY`]; the caller does so
/// only when the program names one.
pub(crate) fn declare_abort(module: &mut crate::ssa::Module, fn_table: &mut crate::ssa::FnTable) {
    let declare = crate::ssa_lower::declare_intrinsic;
    let args = [Type::Str, Type::Str, Type::Str, Type::Str, Type::F64];
    declare(module, fn_table, ABORTABLE, &args, Type::Promise);
    declare(module, fn_table, ABORT, &[Type::Promise], Type::F64);
    declare(module, fn_table, BODY, &[Type::Promise], Type::Promise);
}

/// The checker's type of the kernel names.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    let response = || T::Promise(Box::new(T::String));
    match name {
        KERNEL | ABORTABLE => Some(T::Function(
            vec![T::String, T::String, T::String, T::String, T::Number],
            Box::new(response()),
        )),
        ABORT => Some(T::Function(vec![response()], Box::new(T::Number))),
        BODY => Some(T::Function(vec![response()], Box::new(response()))),
        _ => None,
    }
}

/// [`ABORT`] or [`BODY`]: the promise goes in borrowed; the answer
/// is a double, or a promise of ours.
pub(crate) fn try_lower_abort(
    ctx: &mut LowerCtx<'_>,
    name: &str,
    args: &[ExprId],
) -> Option<Operand> {
    let [p] = args else {
        return None;
    };
    let raw = ctx.lower_expr(*p);
    let f = ctx.fn_table.kernel(name).expect("declared with its kernel");
    let ty = if name == ABORT {
        Type::F64
    } else {
        Type::Promise
    };
    let cur_block = ctx.cur_block;
    let v = (ctx.f).append_inst(cur_block, InstKind::call(f, vec![raw]), ty, None);
    ctx.release_owned_temp(*p, &raw);
    Some(Operand::Value(v))
}

/// [`KERNEL`] or [`ABORTABLE`]: the four strings go in borrowed and are
/// released after the call, `hasBody` as a double.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    let [url, method, headers, body, has_body] = args else {
        return None;
    };
    let mut ops = Vec::with_capacity(5);
    let mut strs = Vec::with_capacity(4);
    for &arg in [url, method, headers, body] {
        let raw = ctx.lower_expr(arg);
        let ty = ctx.operand_ty(&raw);
        let made = (ty != Type::Str).then(|| ctx.coerce_to_str(raw, ty));
        ops.push(made.unwrap_or(raw));
        strs.push((arg, raw, made));
    }
    let flag = ctx.lower_expr(*has_body);
    ops.push(ctx.coerce_to_f64(flag));
    let kernel = if name == KERNEL {
        ctx.intrinsics.fetch_sync
    } else {
        ctx.fn_table.kernel(name).expect("declared with its kernel")
    };
    let cur_block = ctx.cur_block;
    let p = (ctx.f).append_inst(cur_block, InstKind::call(kernel, ops), Type::Promise, None);
    for (arg, raw, made) in strs {
        if let Some(made) = made {
            ctx.emit_drop_value(made, Type::Str);
        }
        ctx.release_owned_temp(arg, &raw);
    }
    Some(Operand::Value(p))
}
