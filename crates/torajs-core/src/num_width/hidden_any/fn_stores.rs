//! The fn-typed outer bindings a closure that may be called through
//! `any` stores its own parameters into (`Checker::twin_fn_stores`).
//!
//! `let fail = (e: any): void => {}; new Promise((ok, no) => { fail =
//! no; ... })`: the executor is handed the promise's resolving
//! functions, which have only the boxed entry, so it runs through its
//! all-`any` twin; the twin stores its `any` parameter into `fail` as
//! it is (§13.15.2), which a fn-typed slot cannot hold. Such a binding
//! is retyped `any`, and a call through it calls whatever it holds.

use super::{Graph, Node, Origin};
use crate::ast::{Expr, ExprId};
use crate::num_width::{Analysis, Scope};

impl Graph<'_> {
    /// Note `n = value` in the body `sc` walks, which writes `dsts`.
    pub(in crate::num_width) fn note_fn_store(
        &mut self,
        a: &Analysis<'_>,
        sc: &Scope,
        (n, value): (&str, ExprId),
        dsts: &[Node],
    ) {
        if a.twin_fn_stores.is_empty() {
            return;
        }
        let Expr::Ident(v) = a.ast.get_expr(value) else {
            return;
        };
        if !sc.params.contains(v) {
            return;
        }
        let pair = (sc.fn_name.to_string(), n.to_string());
        if !a.twin_fn_stores.contains(&pair) {
            return;
        }
        // the parameter itself, not an inner binding of its spelling
        let own = Node::Read(a.keys.param(sc.fn_name, v));
        if self.resolve(a, v, sc).reads() == [own] {
            self.fn_stores.extend(dsts.iter().cloned());
        }
    }

    /// The initializers of the declarations [`Self::note_fn_store`]
    /// reached: a store through a slot key reaches every declaration of
    /// that key. A `const` is never stored.
    pub(super) fn fn_store_inits(&self) -> Vec<ExprId> {
        if self.fn_stores.is_empty() {
            return Vec::new();
        }
        let reached = |i: usize| {
            let key = self.decls[i].key;
            self.fn_stores.iter().any(|n| match n {
                Node::Decl(j) => *j == i,
                Node::Write(k) => *k == key,
                _ => false,
            })
        };
        (0..self.decls.len())
            .filter(|&i| reached(i))
            .filter_map(|i| match self.decls[i].origin {
                Origin::Open(init) => Some(init),
                _ => None,
            })
            .collect()
    }
}
