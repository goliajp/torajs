//! The value returns a body can reach, each named by the sniff
//! ([`super::infer_expr_ann_with`]): the walk recurses through the
//! statements a `return` can sit in and stops at a nested declaration,
//! which owns its own returns. It keeps the scoped view of the
//! published returns ([`ScopedSigs`]) in step, so a returned call reads
//! the binding in scope at the `return`.

use std::collections::HashMap;

use super::scoped_sigs::ScopedSigs;
use super::{AstExprsView, binds_to_params, infer_expr_ann_with};
use crate::ast::Stmt;

/// Returns false on first disagreement / un-inferable return; on
/// success, `acc` holds the unique annotation across all returns.
pub(super) fn collect_return_anns(
    exprs: AstExprsView,
    body: &[Stmt],
    binds: &HashMap<String, String>,
    sigs: &mut ScopedSigs,
    acc: &mut Option<String>,
) -> bool {
    Walk {
        exprs,
        binds,
        sigs,
        acc,
    }
    .list(body)
}

struct Walk<'w, 't> {
    exprs: AstExprsView<'w>,
    binds: &'w HashMap<String, String>,
    sigs: &'w mut ScopedSigs<'t>,
    acc: &'w mut Option<String>,
}

impl Walk<'_, '_> {
    fn list(&mut self, list: &[Stmt]) -> bool {
        list.iter().all(|s| self.stmt(s))
    }

    /// A statement list that is a scope of its own; `bound` names the
    /// lexical binding no statement of it declares (a loop variable, a
    /// `catch` parameter).
    fn scope(&mut self, bound: Option<&String>, run: impl FnOnce(&mut Self) -> bool) -> bool {
        self.sigs.enter();
        if let Some(b) = bound {
            self.sigs.bind(b, self.binds);
        }
        let ok = run(self);
        self.sigs.leave();
        ok
    }

    fn stmt(&mut self, s: &Stmt) -> bool {
        self.sigs.declare(s, self.binds);
        match s {
            Stmt::Return(Some(eid)) => self.ret(*eid),
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => self.stmt(then_branch) && else_branch.as_ref().is_none_or(|e| self.stmt(e)),
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::Labeled { body, .. } => {
                self.stmt(body)
            }
            Stmt::For { init, body, .. } => self.scope(None, |w| {
                init.as_ref().is_none_or(|i| w.stmt(i)) && w.stmt(body)
            }),
            Stmt::Block(stmts) => self.scope(None, |w| w.list(stmts)),
            Stmt::Multi(stmts) => self.list(stmts),
            Stmt::Try {
                body,
                catch_param,
                catch_body,
                finally_body,
                ..
            } => {
                self.scope(None, |w| w.list(body))
                    && self.scope(catch_param.as_ref(), |w| w.list(catch_body))
                    && finally_body
                        .as_ref()
                        .is_none_or(|f| self.scope(None, |w| w.list(f)))
            }
            // The iteration statements the `_` arm used to
            // swallow. A `return` inside them is a return like any other,
            // and losing it typed the whole function `Void`: the
            // `(function () { for (var x of it) { return 34; } throw … })()`
            // shape (test262 for-of/return*, Iterator helpers, the JSON
            // replacer) was rejected with "function expects Void, got
            // Number" — while the same loop written C-style or as a
            // `while` inferred Number, because those arms exist.
            Stmt::ForOf { var_name, body, .. } | Stmt::ForOfSplitIter { var_name, body, .. } => {
                self.scope(Some(var_name), |w| w.stmt(body))
            }
            // the clauses share one scope (§14.12.4)
            Stmt::Switch { cases, default, .. } => self.scope(None, |w| {
                (cases.iter().map(|c| &c.body))
                    .chain(default.as_ref())
                    .all(|l| w.list(l))
            }),
            // A nested declaration owns its own returns.
            _ => true,
        }
    }

    fn ret(&mut self, eid: crate::ast::ExprId) -> bool {
        let bs = binds_to_params(self.binds);
        let Some(ann) = infer_expr_ann_with(self.exprs, eid, &bs, self.binds, self.sigs.view())
        else {
            return false;
        };
        match self.acc {
            None => *self.acc = Some(ann),
            Some(prev) if *prev == ann => {}
            Some(_) => return false,
        }
        true
    }
}
