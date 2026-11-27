//! The binding → annotation map the return sniff reads.
//!
//! The map is flat, one entry per name, while `let` and `const` are
//! block scoped: in `let n = 3; { let n = x; return n; }` the return
//! reads the inner `n`. So a name keeps its entry only while every
//! declaration of it the body makes names the same type — counting a
//! declaration in a nested statement over a name the caller seeded (a
//! parameter, a capture) — and a declaration whose initializer the
//! sniff cannot name drops the name for the rest of the body, as does
//! a `for … of` variable or a `catch` parameter, which no initializer
//! names. Every statement a return can sit in is entered; the walk
//! keeps the scoped view of the published returns ([`ScopedSigs`]) in
//! step, so an initializer's call reads the binding in scope.

use std::collections::{HashMap, HashSet};

use super::scoped_sigs::ScopedSigs;
use super::{AstExprsView, binds_to_params, infer_expr_ann_with};
use crate::ast::Stmt;
use crate::ast::desugar_with::walk::stmt_children_ref;

/// Register in `binds` each binding `body` declares, as above.
pub(super) fn collect(
    exprs: AstExprsView,
    body: &[Stmt],
    binds: &mut HashMap<String, String>,
    sigs: &mut ScopedSigs,
) {
    let mut scan = Scan {
        exprs,
        sigs,
        declared: HashSet::new(),
        dropped: HashSet::new(),
    };
    for s in body {
        scan.stmt(s, 0, binds);
    }
}

struct Scan<'a, 's, 't> {
    exprs: AstExprsView<'a>,
    sigs: &'s mut ScopedSigs<'t>,
    /// the names a declaration of `body` has bound so far
    declared: HashSet<String>,
    /// the names whose declarations disagree or resist the sniff
    dropped: HashSet<String>,
}

impl Scan<'_, '_, '_> {
    /// `depth` counts the statements `s` sits in below the body.
    fn stmt(&mut self, s: &Stmt, depth: u32, binds: &mut HashMap<String, String>) {
        match s {
            Stmt::LetDecl {
                name,
                type_ann,
                init,
                ..
            }
            | Stmt::UsingDecl {
                name,
                type_ann,
                init,
                ..
            } => self.declare(name, type_ann.as_ref(), Some(*init), depth, binds),
            _ => {}
        }
        self.sigs.declare(s, binds);
        let scope = !matches!(s, Stmt::Multi(_));
        if scope {
            self.sigs.enter();
        }
        match s {
            // bindings no initializer names: the next element, the thrown value
            Stmt::ForOf { var_name: v, .. }
            | Stmt::ForOfSplitIter { var_name: v, .. }
            | Stmt::Try {
                catch_param: Some(v),
                ..
            } => {
                self.declare(v, None, None, depth + 1, binds);
                self.sigs.bind(v, binds);
            }
            _ => {}
        }
        let depth = if scope { depth + 1 } else { depth };
        for c in stmt_children_ref(s) {
            self.stmt(c, depth, binds);
        }
        if scope {
            self.sigs.leave();
        }
    }

    fn declare(
        &mut self,
        name: &str,
        written: Option<&String>,
        init: Option<crate::ast::ExprId>,
        depth: u32,
        binds: &mut HashMap<String, String>,
    ) {
        if self.dropped.contains(name) {
            return;
        }
        // an explicit annotation wins; else the initializer's shape, read
        // with the bindings registered so far (`let x = 3; let y = x + 1`)
        let ann = written.cloned().or_else(|| {
            let params = binds_to_params(binds);
            infer_expr_ann_with(self.exprs, init?, &params, binds, self.sigs.view())
        });
        let prior = binds.get(name);
        let shadows = self.declared.contains(name) || (depth > 0 && prior.is_some());
        self.declared.insert(name.to_string());
        match ann {
            Some(a) if !shadows || prior == Some(&a) => {
                binds.insert(name.to_string(), a);
            }
            _ => {
                binds.remove(name);
                self.dropped.insert(name.to_string());
            }
        }
    }
}
