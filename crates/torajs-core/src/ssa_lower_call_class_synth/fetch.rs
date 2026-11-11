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

/// The GET of a `fetch(url)` the injection left free, which answers
/// the promise of a native Response cell
/// (`ssa_lower_call_bun_runtime::lower_fetch`).
pub(crate) const CELL_KERNEL: &str = "__torajs_fetch_response";

/// `response.text()` on the native cell
/// (`ssa_lower_call_bun_runtime::try_lower_response_text`).
pub(crate) const TEXT_KERNEL: &str = "__torajs_response_text";

/// Declares [`CELL_KERNEL`] and [`TEXT_KERNEL`] for a program that
/// spells `fetch`.
pub(crate) fn declare_cell(
    module: &mut crate::ssa::Module,
    fn_table: &mut crate::ssa::FnTable,
    ast: &crate::ast::Ast,
) {
    if (ast.exprs.iter()).any(|e| matches!(e, crate::ast::Expr::Ident(n) if n == "fetch")) {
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

/// The checker's type of the kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    (name == KERNEL).then(|| {
        T::Function(
            vec![T::String, T::String, T::String, T::String, T::Number],
            Box::new(T::Promise(Box::new(T::String))),
        )
    })
}

/// The four strings go in borrowed and are released after the call,
/// `hasBody` as a double.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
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
    let fetch_sync = ctx.intrinsics.fetch_sync;
    let cur_block = ctx.cur_block;
    let p = (ctx.f).append_inst(
        cur_block,
        InstKind::Call(fetch_sync, ops),
        Type::Promise,
        None,
    );
    for (arg, raw, made) in strs {
        if let Some(made) = made {
            ctx.emit_drop_value(made, Type::Str);
        }
        ctx.release_owned_temp(arg, &raw);
    }
    Some(Operand::Value(p))
}
