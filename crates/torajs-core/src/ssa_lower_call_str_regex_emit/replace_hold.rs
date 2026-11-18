//! What a replace walk with a callback must hold while it runs: the
//! mode word of the guarded runtime entries (`torajs-regex`
//! `walk_pin.rs`), or 0 for the unguarded ones.
//!
//! A callback runs between two matches. It can release the last
//! reference to the regex or the subject only when the operand came
//! from a place the callback can rewrite; it can swap the regex's body
//! only when the program may reach Annex B `compile`. Every other walk
//! needs nothing, and the caller's binding holds both operands for the
//! whole call.

use crate::ast::{Expr, ExprId};
use crate::ssa_lower::LowerCtx;

/// Hold a reference to the regex for the walk.
pub(crate) const HOLD_RE: i64 = 1;
/// Hold a reference to the subject for the walk.
pub(crate) const HOLD_STR: i64 = 2;
/// Register on the regex's cell so a `compile` in a callback keeps the
/// body the walk searches with.
pub(crate) const WALK: i64 = 4;

/// The mode of the walk over `regex`; `hold_subject` when the subject
/// may lose its last reference to a callback and the caller does not
/// hold it for the walk already.
pub(crate) fn walk_mode(ctx: &LowerCtx<'_>, regex: ExprId, hold_subject: bool) -> i64 {
    let mut mode = 0;
    if callback_may_release(ctx, regex) {
        mode |= HOLD_RE;
    }
    if hold_subject {
        mode |= HOLD_STR;
    }
    let reach = *(ctx.scans.replace_compile_reach).get_or_init(|| {
        crate::ast::regex_compile_reach::compile_reachable_typed(ctx.ast, ctx.expr_types)
    });
    if reach {
        mode |= WALK;
    }
    mode
}

/// Whether a callback may drop the last reference to what `e` reads.
/// A literal is held by its static cell or its function's stake, and a
/// temporary by this call. A local this function owns can be rewritten
/// by a callback only through a capture, and a let a closure captures
/// and writes lives in a capture box. Every other place — a parameter
/// or capture the caller or the environment holds, a for-of binding,
/// an alias let, an undeclared name, a property, an element — has an
/// owner the callback may reach, so it holds.
pub(crate) fn callback_may_release(ctx: &LowerCtx<'_>, e: ExprId) -> bool {
    match ctx.ast.get_expr(e) {
        Expr::As { expr, .. } => callback_may_release(ctx, *expr),
        Expr::String(_) | Expr::Regex { .. } => false,
        Expr::Ident(n) => ctx.locals.get(n).is_none_or(|l| l.borrowed || l.boxed),
        _ => !ctx.expr_owned_shape(e),
    }
}
