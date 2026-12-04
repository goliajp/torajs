//! The kernels behind the global object's error reporting
//! (`ast::injected_globals::global_events`), all in torajs-promise:
//! `__torajs_report_error_mark()` ends the run with 1 after
//! `reportError` printed an error, `__torajs_unhandled_rejection_hook(f)`
//! installs the function (a closure or a named one) that fires
//! `unhandledrejection` from the exit sweep, and
//! `__torajs_unhandled_rejection_handled()` tells the sweep that event
//! was canceled. Routed here from the synthesized-name
//! dispatch in `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls them, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee names this file lowers.
pub(crate) const MARK: &str = "__torajs_report_error_mark";
pub(crate) const HOOK: &str = "__torajs_unhandled_rejection_hook";
pub(crate) const HANDLED: &str = "__torajs_unhandled_rejection_handled";
const HOOK_SIMPLE: &str = "__torajs_unhandled_rejection_hook_simple";
const HOOK_CLOSURE: &str = "__torajs_unhandled_rejection_hook_closure";

pub(crate) fn is_kernel(name: &str) -> bool {
    matches!(name, MARK | HOOK | HANDLED)
}

/// The checker's type of each kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    let void = || Box::new(T::Void);
    match name {
        MARK | HANDLED => Some(T::Function(Vec::new(), void())),
        HOOK => {
            let f = T::Function(vec![T::Any, T::Any], void());
            Some(T::Function(vec![f], void()))
        }
        _ => None,
    }
}

/// Declare the kernels; the caller does so only when the program
/// names one.
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    declare_intrinsic(module, fn_table, MARK, &[], Type::Void);
    declare_intrinsic(module, fn_table, HOOK_SIMPLE, &[Type::Ptr], Type::Void);
    declare_intrinsic(module, fn_table, HOOK_CLOSURE, &[Type::Ptr], Type::Void);
    declare_intrinsic(module, fn_table, HANDLED, &[], Type::Void);
}

/// The hook's entry by the function's static type, as `queueMicrotask`
/// picks: a closure env, or a named function's entry.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    let (entry, ops) = match (name, args) {
        (HOOK, [f]) => {
            let f = ctx.lower_expr(*f);
            let entry = match ctx.operand_ty(&f) {
                Type::Closure(_) => HOOK_CLOSURE,
                Type::FnSig(_) => HOOK_SIMPLE,
                other => panic!("ssa-lower: {HOOK} expected Closure or FnSig, got {other:?}"),
            };
            (entry, vec![f])
        }
        (MARK | HANDLED, []) => (name, Vec::new()),
        _ => return None,
    };
    let f = ctx
        .fn_table
        .kernel(entry)
        .expect("declared with its kernel");
    let cur_block = ctx.cur_block;
    ctx.f
        .append_inst(cur_block, InstKind::call(f, ops), Type::Void, None);
    Some(Operand::ConstI64(0))
}
