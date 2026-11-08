//! The two kernel calls behind the `process` members that ask the host
//! something (`ast::module_passes::inject_process`): `__torajs_procx_text(which)`
//! answers text (`execPath`), `__torajs_procx_number(which, a, b)` a
//! number (`pid`, the outcome of `kill`). Routed here from the
//! synthesized-name dispatch in `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls them, as every declaration
//! takes a module function index that later symbol names spell. The
//! same program declares the uncaught-throw reporter that leaves the
//! process to the `exit` listeners, and the job count the `beforeExit`
//! loop reads.

use crate::ssa::id_hash::HashMap;

use crate::ast::ExprId;
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee names this file lowers.
pub(crate) const TEXT: &str = "__torajs_procx_text";
pub(crate) const NUMBER: &str = "__torajs_procx_number";
/// Report the pending throw as uncaught and clear it, without leaving.
pub(crate) const UNCAUGHT_REPORT: &str = "__torajs_uncaught_report";
/// The number of queued jobs.
pub(crate) const JOBS_PENDING: &str = "__torajs_microtask_pending_count";

/// The checker's type of each kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    Some(match name {
        TEXT => T::Function(vec![T::Number], Box::new(T::String)),
        NUMBER => T::Function(vec![T::Number, T::Number, T::Number], Box::new(T::Number)),
        _ => return None,
    })
}

/// Declare both kernels, the reporter and the job count; the caller does
/// so only when the program names a kernel or the injected end.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    // an owned Str
    declare_intrinsic(module, fn_table, TEXT, &[Type::F64], Type::Str);
    let three = [Type::F64, Type::F64, Type::F64];
    declare_intrinsic(module, fn_table, NUMBER, &three, Type::F64);
    declare_intrinsic(module, fn_table, UNCAUGHT_REPORT, &[], Type::Void);
    declare_intrinsic(module, fn_table, JOBS_PENDING, &[], Type::I64);
}

/// Every argument goes in as a double, through ToNumber (an argument
/// of a function widened to the `any` lane arrives boxed); neither
/// kernel throws.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    let (arity, ret) = if name == TEXT {
        (1, Type::Str)
    } else {
        (3, Type::F64)
    };
    if args.len() != arity {
        return None;
    }
    let mut ops = Vec::with_capacity(arity);
    for &arg in args {
        let v = ctx.lower_expr(arg);
        // may split the block: the current one is read after the loop
        ops.push(ctx.coerce_to_f64_tonumber(v));
    }
    let f = ctx.fn_table[name];
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::Call(f, ops), ret, None);
    Some(Operand::Value(v))
}
