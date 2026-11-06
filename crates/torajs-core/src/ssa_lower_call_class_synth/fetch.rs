//! The kernel call behind `fetch` read as a value
//! (`ast::inject_web_globals`): the injected `function fetch(input)`
//! calls `__torajs_fetch(input)`, which lowers exactly as a direct
//! `fetch(url)` does, so both reach the one runtime entry.

use crate::ast::ExprId;
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

/// The callee name this file lowers.
pub(crate) const KERNEL: &str = "__torajs_fetch";

/// The checker's type of the kernel name: a direct call's.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    (name == KERNEL).then(|| {
        T::Function(
            vec![T::String],
            Box::new(T::Promise(Box::new(T::Object("Response")))),
        )
    })
}

pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    crate::ssa_lower_call_bun_runtime::lower_fetch(ctx, args)
}
