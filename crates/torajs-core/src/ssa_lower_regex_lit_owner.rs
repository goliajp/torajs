//! Who owns the value a regex literal lowers to.
//!
//! Every site that decides whether to retain or release a regex
//! literal's value asks [`LowerCtx::regex_lit_owner`] instead of
//! matching `Expr::Regex` itself, so the answer lives in one place.
//! A literal lowers to the object its function constructs once in the
//! entry block (`ssa_lower_lit::lower_regex`); outside `main` the frame
//! holds that object's one reference and releases it at every exit,
//! and `main`'s objects live to process exit. Each occurrence is a
//! borrow of that reference: a reader neither retains nor releases
//! it, and a consumer that keeps the value (a binding, a box, a
//! returned value) takes its own +1.

use crate::ast::{Expr, ExprId};
use crate::ssa_lower::LowerCtx;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RegexLitOwner {
    /// The function's entry-block object; the occurrence borrows it.
    FnHeldSingleton,
}

impl<'a> LowerCtx<'a> {
    /// `Some` when `eid`, read through value-transparent `as` casts and
    /// commas, is a regex literal.
    pub(crate) fn regex_lit_owner(&self, eid: ExprId) -> Option<RegexLitOwner> {
        let eid = crate::ssa_lower_return_borrow::peel_passthrough(self.ast, eid);
        matches!(self.ast.get_expr(eid), Expr::Regex { .. })
            .then_some(RegexLitOwner::FnHeldSingleton)
    }

    /// True when `eid` lowers to a borrow of the function's regex
    /// literal object.
    pub(crate) fn is_held_regex_lit(&self, eid: ExprId) -> bool {
        self.regex_lit_owner(eid) == Some(RegexLitOwner::FnHeldSingleton)
    }
}
