//! The value returns a body can reach, each named by the sniff
//! ([`super::infer_expr_ann_with`]): the walk recurses through the
//! statements a `return` can sit in and stops at a nested declaration,
//! which owns its own returns.

use super::{AstExprsView, binds_to_params, infer_expr_ann_with};
use crate::ast::Stmt;

/// Returns false on first disagreement / un-inferable return; on
/// success, `acc` holds the unique annotation across all returns.
pub(super) fn collect_return_anns(
    exprs: AstExprsView,
    body: &[Stmt],
    binds: &std::collections::HashMap<String, String>,
    fn_sigs: &std::collections::HashMap<String, String>,
    acc: &mut Option<String>,
) -> bool {
    for s in body {
        if !collect_return_anns_stmt(exprs, s, binds, fn_sigs, acc) {
            return false;
        }
    }
    true
}

fn collect_return_anns_stmt(
    exprs: AstExprsView,
    s: &Stmt,
    binds: &std::collections::HashMap<String, String>,
    fn_sigs: &std::collections::HashMap<String, String>,
    acc: &mut Option<String>,
) -> bool {
    match s {
        Stmt::Return(Some(eid)) => {
            let bs = binds_to_params(binds);
            let Some(ann) = infer_expr_ann_with(exprs, *eid, &bs, binds, fn_sigs) else {
                return false;
            };
            match acc {
                None => *acc = Some(ann),
                Some(prev) if *prev == ann => {}
                Some(_) => return false,
            }
            true
        }
        Stmt::Return(None) => true,
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            if !collect_return_anns_stmt(exprs, then_branch, binds, fn_sigs, acc) {
                return false;
            }
            if let Some(eb) = else_branch
                && !collect_return_anns_stmt(exprs, eb, binds, fn_sigs, acc)
            {
                return false;
            }
            true
        }
        Stmt::While { body, .. } | Stmt::DoWhile { body, .. } => {
            collect_return_anns_stmt(exprs, body, binds, fn_sigs, acc)
        }
        Stmt::Labeled { body, .. } => collect_return_anns_stmt(exprs, body, binds, fn_sigs, acc),
        Stmt::For { init, body, .. } => {
            if let Some(i) = init
                && !collect_return_anns_stmt(exprs, i, binds, fn_sigs, acc)
            {
                return false;
            }
            collect_return_anns_stmt(exprs, body, binds, fn_sigs, acc)
        }
        Stmt::Block(stmts) | Stmt::Multi(stmts) => {
            collect_return_anns(exprs, stmts, binds, fn_sigs, acc)
        }
        Stmt::Try {
            body,
            catch_body,
            finally_body,
            ..
        } => {
            if !collect_return_anns(exprs, body, binds, fn_sigs, acc) {
                return false;
            }
            if !collect_return_anns(exprs, catch_body, binds, fn_sigs, acc) {
                return false;
            }
            if let Some(fb) = finally_body
                && !collect_return_anns(exprs, fb, binds, fn_sigs, acc)
            {
                return false;
            }
            true
        }
        // The iteration statements the `_` arm used to
        // swallow. A `return` inside them is a return like any other,
        // and losing it typed the whole function `Void`: the
        // `(function () { for (var x of it) { return 34; } throw … })()`
        // shape (test262 for-of/return*, Iterator helpers, the JSON
        // replacer) was rejected with "function expects Void, got
        // Number" — while the same loop written C-style or as a
        // `while` inferred Number, because those arms exist.
        Stmt::ForOf { body, .. } | Stmt::ForOfSplitIter { body, .. } => {
            collect_return_anns_stmt(exprs, body, binds, fn_sigs, acc)
        }
        Stmt::Switch { cases, default, .. } => {
            for c in cases {
                if !collect_return_anns(exprs, &c.body, binds, fn_sigs, acc) {
                    return false;
                }
            }
            match default {
                Some(d) => collect_return_anns(exprs, d, binds, fn_sigs, acc),
                None => true,
            }
        }
        // A nested declaration owns its own returns.
        Stmt::FnDecl { .. } => true,
        _ => true,
    }
}
