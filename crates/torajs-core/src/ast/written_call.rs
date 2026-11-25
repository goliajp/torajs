//! A call read as the program wrote it.
//!
//! The class desugar rewrites `x.m(a)` into `__cm_<C>__m(x, a)` or
//! `__dispatch_m(x, a)` by the method's name alone, before any type is
//! known, and keeps the original member call as a detached node
//! (`Ast::speculative_cm_rewrites`). The rewritten callee says only
//! that some class declares `m`; it is no evidence of what `x` is.
//! Whatever reads a call's shape for typing evidence before the
//! checker has decided reads it through [`written_member_call`], which
//! answers the member call the source wrote, rewritten or not.

use super::type_ann::marker;
use super::{Ast, Expr, ExprId};

/// `recv.method(args)` as written.
pub(crate) struct WrittenCall<'a> {
    pub recv: ExprId,
    pub method: &'a str,
    /// the user arguments, without the receiver the rewrite prepends;
    /// the same nodes in both shapes
    pub args: &'a [ExprId],
    /// a type asserted on the method read (`(x.m as F)(a)`), which the
    /// call's arguments are typed against instead of the method's own
    pub face: Option<&'a str>,
}

/// Is `eid` a member call in the source, and of what? A rewritten call
/// reads its recorded original; a call through `this` that the rewrite
/// does not record, and every plain function call, is not one.
pub(crate) fn written_member_call(ast: &Ast, eid: ExprId) -> Option<WrittenCall<'_>> {
    let at = ast
        .speculative_cm_rewrites
        .get(&eid)
        .copied()
        .unwrap_or(eid);
    let Expr::Call { callee, args } = ast.get_expr(at) else {
        return None;
    };
    let mut c = *callee;
    let mut face = None;
    while let Expr::As { expr, ty_ann } = ast.get_expr(c) {
        if !marker::is_nonnull(ty_ann) && face.is_none() {
            face = Some(ty_ann.as_str());
        }
        c = *expr;
    }
    let Expr::Member { obj, name } = ast.get_expr(c) else {
        return None;
    };
    Some(WrittenCall {
        recv: *obj,
        method: name,
        args,
        face,
    })
}

/// The detached originals, which are no site of their own: their
/// rewritten call stands in the statement tree for them.
pub(crate) fn detached_originals(ast: &Ast) -> std::collections::HashSet<ExprId> {
    ast.speculative_cm_rewrites.values().copied().collect()
}
