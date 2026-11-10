//! The kernel call behind the printing of the injected `Blob` and
//! `File` classes (`ast::injected_globals::inject_blob`):
//! `__torajs_blob_inspect_install("<class>", file)` tells the runtime's
//! value printer which class tags are a `Blob` or a `File`, one call
//! for each tag an instance of the named class can wear. The hook lives
//! in its own archive, torajs-blob-rt; the link stubs the install out
//! while no struct printer is live. Routed here from the
//! synthesized-name dispatch in `ssa_lower_call_class_synth`.

use crate::ssa::id_hash::HashMap;

use crate::ast::{Expr, ExprId};
use crate::ssa::{FuncId, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

pub(crate) const INSTALL: &str = "__torajs_blob_inspect_install";

/// The checker's type of the kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    (name == INSTALL).then(|| T::Function(vec![T::String, T::Number], Box::new(T::Void)))
}

/// Declare the kernel; the caller does so only when the program names
/// it.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    declare_intrinsic(
        module,
        fn_table,
        INSTALL,
        &[Type::I64, Type::I64],
        Type::Void,
    );
    module.blob_inspect_install = true;
}

/// The class named by the first argument, a string literal, and the
/// second, the constant saying whether it is `File`.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    let [class, file] = args else {
        return None;
    };
    let Expr::String(class) = ctx.ast.get_expr(*class) else {
        return None;
    };
    let class = class.as_str()?.to_string();
    let file = i64::from(matches!(ctx.ast.get_expr(*file), Expr::Number(n) if *n != 0.0));
    Some(super::url::install_per_tag(
        ctx,
        INSTALL,
        &class,
        &[Operand::ConstI64(file)],
    ))
}
