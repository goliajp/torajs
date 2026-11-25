//! The unannotated bindings an `await` initializes. Such a binding
//! holds what the awaited promise settles (§27.7.5.3), which the
//! declarations prove only once the table that reads them is built:
//! the callee's returns read receivers through it. So the answers sit
//! beside the scopes, filled in declaration order (`const b = await
//! a.leaf()` reads the `a` filled before it), and a read meets one only
//! where the binding's own scope has no annotation for the name.
//!
//! A flat table answers by bare name and has no scopes; a program that
//! has candidates walks its scopes once, and those answer only the
//! awaited names the flat table does not hold.

use super::super::sole_bindings::Lazy;
use super::{AnnScopes, ROOT, Walked, walk};
use crate::ast::infer_closure_params_promise::{PromiseTables, awaited_ann};
use crate::ast::stmt_nested_lists::for_each_nested_list;
use crate::ast::{Ast, ExprId, Stmt};
use std::collections::HashMap;

/// An unannotated `let` / `const` whose initializer is an `await`.
#[derive(Clone)]
pub(super) struct Await {
    pub scope: u32,
    pub name: String,
    pub init: ExprId,
    /// a `let`, which an assignment may give another value
    pub reassignable: bool,
}

pub(super) struct Awaited {
    /// the flat table's own walk; the scoped table's answers use its
    /// scopes
    pub walked: Option<Walked>,
    answers: HashMap<u32, HashMap<String, String>>,
}

impl Awaited {
    pub(super) fn answer(&self, scope: u32, name: &str) -> Option<&String> {
        self.answers.get(&scope)?.get(name)
    }

    /// The answer for `name` in the nearest scope around `scope` that
    /// declares it.
    pub(super) fn flat_get(&self, scope: Option<u32>, name: &str) -> Option<&String> {
        let w = self.walked.as_ref()?;
        let mut s = Some(scope.unwrap_or(ROOT));
        while let Some(i) = s {
            let sc = &w.scopes[i as usize];
            if sc.names.contains_key(name) {
                return self.answer(i, name);
            }
            s = sc.parent;
        }
        None
    }
}

/// Does some list declare an unannotated `let` / `const` an `await`
/// initializes? Statements only, so a program that awaits only inside
/// expressions pays no walk of its scopes.
fn has_candidate(ast: &Ast, list: &[Stmt]) -> bool {
    list.iter().any(|s| match s {
        Stmt::LetDecl {
            type_ann: None,
            init,
            is_var: false,
            ..
        } => ast.await_value_reads.contains(init),
        _ => {
            let mut hit = false;
            for_each_nested_list(s, &mut |l| hit = hit || has_candidate(ast, l));
            hit
        }
    })
}

impl AnnScopes {
    /// Give each awaited binding the type its promise settles, where
    /// the declarations prove one. A `let` some assignment anywhere
    /// writes may hold another value when it is read, so it takes none;
    /// program-wide by name is the conservative side.
    pub(in crate::ast::infer_closure_params) fn settle_awaits<'a>(
        &mut self,
        ast: &'a Ast,
        declared_rets: &HashMap<String, String>,
        fn_ret_anns: &HashMap<String, Option<String>>,
        lazy: &mut Lazy<'a>,
    ) {
        if ast.await_value_reads.is_empty() || !has_candidate(ast, &ast.stmts) {
            return;
        }
        let (own, awaits) = match &self.scoped {
            Some(p) => {
                let w = p.walked.get_or_init(|| walk(ast, &p.declared_rets));
                (None, w.awaits.clone())
            }
            None => {
                let w = walk(ast, declared_rets);
                let awaits = w.awaits.clone();
                (Some(w), awaits)
            }
        };
        if awaits.is_empty() {
            return;
        }
        let assigned = if awaits.iter().any(|a| a.reassignable) {
            crate::ast_throw_info_fixpoint::assigned_names(ast)
        } else {
            Default::default()
        };
        let sole = lazy.sole(ast);
        self.awaited = Some(Awaited {
            walked: own,
            answers: HashMap::new(),
        });
        for a in awaits {
            if a.reassignable && assigned.contains(&a.name) {
                continue;
            }
            let ann = awaited_ann(ast, a.init, &PromiseTables::new(self, fn_ret_anns, sole));
            if let (Some(ann), Some(aw)) = (ann, self.awaited.as_mut()) {
                aw.answers.entry(a.scope).or_default().insert(a.name, ann);
            }
        }
    }
}
