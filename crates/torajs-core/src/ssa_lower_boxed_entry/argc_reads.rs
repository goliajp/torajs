//! The targets whose slots must hand a missing `number` argument to
//! the twin rather than keep the `undefined` sentinel
//! ([`super::fit_tag::SlotTest::undef_misses`]).

use std::collections::HashSet;

use crate::ast::{Ast, Stmt};

/// The targets of one module that read `arguments`: a body that does
/// builds its arguments object from its slots, where a `number` slot's
/// sentinel would read as a number, and so would `typeof` of it.
pub(super) struct ArgumentsReaders<'a> {
    closures: HashSet<&'a str>,
}

impl<'a> ArgumentsReaders<'a> {
    /// One pass over the lifted closures' top-level statements, for
    /// the materialized arguments local.
    pub(super) fn new(ast: &'a Ast) -> Self {
        let reads = |body: &[Stmt]| {
            (body.iter())
                .any(|s| matches!(s, Stmt::LetDecl { name, .. } if name == "__torajs_arguments"))
        };
        let closures = (ast.stmts.iter())
            .filter_map(|s| match s {
                Stmt::FnDecl { name, body, .. }
                    if name.starts_with("__closure_") && reads(body) =>
                {
                    Some(name.as_str())
                }
                _ => None,
            })
            .collect();
        ArgumentsReaders { closures }
    }

    /// Does target `name` read `arguments`: a lifted closure that does,
    /// or a `__forward_<t>` relay whose `t` reads its hidden argc?
    pub(super) fn contains(&self, ast: &Ast, name: &str) -> bool {
        self.closures.contains(name)
            || (name.strip_prefix("__forward_")).is_some_and(|t| ast.headless_argc_fns.contains(t))
    }
}
