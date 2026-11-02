//! Which `var` names a scope declares, and how often: a name declared
//! more than once never keeps a typed slot.

use std::collections::HashMap;

use crate::ast::{ExprId, Stmt};

/// Count every `var`-declared name in this stmt list, recursing the
/// same nested positions the rewrite walks (FnDecl bodies excluded —
/// their own hoist pass counts separately). Feeds the multi-decl
/// escape-hatch gate of the hoist.
pub(crate) fn count_var_names(stmts: &[Stmt], counts: &mut HashMap<String, Vec<ExprId>>) {
    for s in stmts {
        count_var_names_stmt(s, counts);
    }
}

fn count_var_names_stmt(s: &Stmt, counts: &mut HashMap<String, Vec<ExprId>>) {
    match s {
        Stmt::LetDecl {
            name,
            init,
            is_var: true,
            ..
        } => counts.entry(name.clone()).or_default().push(*init),
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            count_var_names_stmt(then_branch, counts);
            if let Some(eb) = else_branch.as_deref() {
                count_var_names_stmt(eb, counts);
            }
        }
        Stmt::Block(b) | Stmt::Multi(b) => count_var_names(b, counts),
        Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::Labeled { body, .. } => {
            count_var_names_stmt(body, counts)
        }
        Stmt::For { init, body, .. } => {
            if let Some(init_box) = init.as_deref() {
                count_var_names_stmt(init_box, counts);
            }
            count_var_names_stmt(body, counts);
        }
        Stmt::ForOfSplitIter { body, .. } | Stmt::ForOf { body, .. } => {
            count_var_names_stmt(body, counts)
        }
        Stmt::Try {
            body,
            catch_body,
            finally_body,
            ..
        } => {
            count_var_names(body, counts);
            count_var_names(catch_body, counts);
            if let Some(fb) = finally_body {
                count_var_names(fb, counts);
            }
        }
        Stmt::Switch { cases, default, .. } => {
            for case in cases {
                count_var_names(&case.body, counts);
            }
            if let Some(dflt) = default {
                count_var_names(dflt, counts);
            }
        }
        _ => {}
    }
}
