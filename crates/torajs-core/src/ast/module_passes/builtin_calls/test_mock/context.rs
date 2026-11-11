//! The members of a test's context no code reads go, with the part of
//! the runner that runs what such a member adds.
//!
//! The walk of [`super::uses`] reads every member the functions `test`
//! is handed read off their context; when it followed every value of
//! the module, no other code holds a context. Each member of
//! [`ON_DEMAND`] not read then leaves `TestContext`, and the statement
//! of the runner labeled with the name it gives (in a function's body,
//! a context method's, or a `try` block there) leaves the runner. A
//! test's `plan` option reads as its context's `plan`. Both
//! are taken out whole, so a program that reads none of them links what
//! it would without them, down to the names of the declarations.

use crate::ast::{AccessorKind, Ast, ClassMethod, Stmt};
use crate::modules::TestDecls;
use std::collections::HashSet;

/// The context members that go when unread, and the label of the
/// runner's statement that runs what the member adds, when there is one.
pub(super) const ON_DEMAND: [(&str, Option<&str>); 9] = [
    ("plan", Some("__plan")),
    ("assert", Some("__assert")),
    ("diagnostic", Some("__diagnostics")),
    ("skip", None),
    ("todo", None),
    ("before", Some("__before_hooks")),
    ("after", Some("__after_hooks")),
    ("beforeEach", None),
    ("afterEach", None),
];

/// Drop the members of [`ON_DEMAND`] not in `read`; whether any went.
pub(super) fn drop_unread_members(
    ast: &mut Ast,
    decls: &TestDecls,
    read: &HashSet<&'static str>,
) -> bool {
    let gone: Vec<(&str, Option<&str>)> = (ON_DEMAND.iter().copied())
        .filter(|(m, _)| !read.contains(m))
        .collect();
    if gone.is_empty() {
        return false;
    }
    let is_gone = |m: &ClassMethod| {
        m.accessor_kind != Some(AccessorKind::Setter)
            && m.name
                .as_str()
                .is_some_and(|n| gone.iter().any(|g| g.0 == n))
    };
    let labeled = |label: &str| gone.iter().any(|g| g.1 == Some(label));
    let mut dropped = false;
    for s in ast.stmts.iter_mut() {
        match s {
            Stmt::ClassDecl { name, methods, .. }
                if decls.test.contains(name) && name.ends_with("TestContext") =>
            {
                let before = methods.len();
                methods.retain(|m| !is_gone(m));
                dropped |= methods.len() != before;
                for m in methods.iter_mut() {
                    dropped |= drop_labeled(&mut m.body, &labeled);
                }
            }
            Stmt::FnDecl { name, body, .. } if decls.test.contains(name) => {
                dropped |= drop_labeled(body, &labeled);
            }
            _ => {}
        }
    }
    dropped
}

/// Drop the statements of `body`, and of a `try` block in it, whose
/// label `gone` names; whether any went.
fn drop_labeled(body: &mut Vec<Stmt>, gone: &impl Fn(&str) -> bool) -> bool {
    let before = body.len();
    body.retain(|s| !matches!(s, Stmt::Labeled { label, .. } if gone(label)));
    let mut dropped = body.len() != before;
    for s in body.iter_mut() {
        if let Stmt::Try { body, .. } = s {
            dropped |= drop_labeled(body, gone);
        }
    }
    dropped
}
