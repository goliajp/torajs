//! The any-widen clone a by-name method call was retargeted to.

use crate::ast::ExprId;
use crate::ssa::FuncId;
use crate::ssa_lower::LowerCtx;

/// The clone of `fn_name` taking some scalar parameters as `any` that
/// the checker retargeted call `eid` to
/// (`check_type_of_call::any_widen::member`), if any.
pub(super) fn clone_of(ctx: &LowerCtx<'_>, eid: ExprId, fn_name: &str) -> Option<FuncId> {
    let mono = ctx.call_retargets.get(&eid)?;
    mono.strip_prefix(fn_name)?.strip_prefix("$$anyw")?;
    ctx.fn_table.get(mono).copied()
}
