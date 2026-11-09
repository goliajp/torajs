//! The members of a test's context no code reads go, with the part of
//! the runner that runs what such a member adds.
//!
//! The walk of [`super::uses`] reads every member the functions `test`
//! is handed read off their context; when it followed every value of
//! the module, no other code holds a context. Each member of
//! [`ON_DEMAND`] not read then leaves `TestContext`, and the statement
//! of the runner labeled with the name it gives leaves the runner. Both
//! are taken out whole, so a program that reads none of them links what
//! it would without them, down to the names of the declarations.

use crate::ast::{Ast, ClassMethod, Stmt};
use crate::modules::TestDecls;
use std::collections::HashSet;

/// The context members that go when unread, and the label of the
/// runner's statement that runs what the member adds, when there is one.
pub(super) const ON_DEMAND: [(&str, Option<&str>); 7] = [
    ("diagnostic", None),
    ("skip", None),
    ("todo", None),
    ("before", None),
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
        m.accessor_kind.is_none()
            && m.name
                .as_str()
                .is_some_and(|n| gone.iter().any(|g| g.0 == n))
    };
    let labeled = |s: &Stmt| match s {
        Stmt::Labeled { label, .. } => gone.iter().any(|g| g.1 == Some(label.as_str())),
        _ => false,
    };
    let mut dropped = false;
    for s in ast.stmts.iter_mut() {
        match s {
            Stmt::ClassDecl { name, methods, .. }
                if decls.test.contains(name) && name.ends_with("TestContext") =>
            {
                let before = methods.len();
                methods.retain(|m| !is_gone(m));
                dropped |= methods.len() != before;
            }
            Stmt::FnDecl { name, body, .. } if decls.test.contains(name) => {
                let before = body.len();
                body.retain(|s| !labeled(s));
                dropped |= body.len() != before;
            }
            _ => {}
        }
    }
    dropped
}
