//! The split-iterator head of a `for (… of <expr>.split(<lit>))` loop,
//! split out of its parent (file size).

use super::*;

impl<'a> Parser<'a> {
    /// P-iter — the `(parent, sep)` of a `for (… of <expr>.split(<lit>))`
    /// loop that lowers as `Stmt::ForOfSplitIter`: a SplitIter over the
    /// parent with a per-iteration Substr borrow, no Array<Substr>.
    ///
    /// The separator must be a string literal, so the iter's borrow of
    /// it is a STATIC global that outlives the loop. The loop variable
    /// is a read-only borrow there, so a `let` head the body (or a
    /// closure in it) writes takes the array lane instead: its variable
    /// is an ordinary mutable binding. A `const` head's writes throw.
    pub(super) fn split_iter_source(
        &mut self,
        kind: &str,
        src: ExprId,
        head_is_const: bool,
        var_name: &str,
        body: &Stmt,
    ) -> Option<(ExprId, ExprId)> {
        let Expr::Call { callee, args } = self.ast.get_expr(src) else {
            return None;
        };
        let Expr::Member { obj, name } = self.ast.get_expr(*callee) else {
            return None;
        };
        let lit_sep = args.len() == 1 && matches!(self.ast.get_expr(args[0]), Expr::String(_));
        if kind != "of" || name != "split" || !lit_sep {
            return None;
        }
        let (obj, sep) = (*obj, args[0]);
        // a receiver the checker found not to be a string takes the
        // array lane, whose `split` call is the receiver's own
        if crate::ast::sfi_safe::split_loop_asked(&mut self.ast, obj, src) {
            return None;
        }
        let written = !head_is_const
            && crate::ssa_lower_closure_captures::collect_assigned_names_scoped(
                &self.ast,
                std::iter::once(body),
                &[],
            )
            .contains(var_name);
        (!written).then_some((obj, sep))
    }
}
