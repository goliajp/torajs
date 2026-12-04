//! The kernel behind `process.nextTick` (`ast::module_passes::inject_process`):
//! `__torajs_next_tick(cb)` queues the zero-argument `cb` on the tick
//! queue, which the host loop runs ahead of the microtasks. The
//! injected member closes over the callback's arguments, so the
//! kernel takes the `queueMicrotask` shape: a closure env, or a named
//! function's entry.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee name this file lowers.
pub(crate) const KERNEL: &str = "__torajs_next_tick";
const CLOSURE: &str = "__torajs_next_tick_closure";
const SIMPLE: &str = "__torajs_next_tick_simple";

/// The checker's type of the kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    (name == KERNEL).then(|| {
        let cb = T::Function(Vec::new(), Box::new(T::Void));
        T::Function(vec![cb], Box::new(T::Void))
    })
}

/// Declare both entries; the caller does so only when the program
/// names the kernel.
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    declare_intrinsic(module, fn_table, CLOSURE, &[Type::Ptr], Type::Void);
    declare_intrinsic(module, fn_table, SIMPLE, &[Type::Ptr], Type::Void);
}

/// The entry by the callback's static type, as `queueMicrotask` picks.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    let [cb] = args else {
        return None;
    };
    let cb = ctx.lower_expr(*cb);
    let entry = match ctx.operand_ty(&cb) {
        Type::Closure(_) => CLOSURE,
        Type::FnSig(_) => SIMPLE,
        other => {
            panic!("ssa-lower: __torajs_next_tick cb expected Closure or FnSig, got {other:?}")
        }
    };
    let f = ctx
        .fn_table
        .kernel(entry)
        .expect("declared with its kernel");
    let cur_block = ctx.cur_block;
    ctx.f
        .append_inst(cur_block, InstKind::call(f, vec![cb]), Type::Void, None);
    Some(Operand::ConstI64(0))
}
