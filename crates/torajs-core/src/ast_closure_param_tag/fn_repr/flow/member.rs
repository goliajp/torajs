//! Member calls that reach class methods (see the m3 sibling of the
//! solver): each argument flows into the matching parameter of every
//! class that declares the method.

use super::super::graph::Slot;
use super::super::m3::{holders, user_param};
use super::super::value::{Val, leaves, value};
use super::Flow;
use crate::ast::{Expr, ExprId};

impl Flow<'_, '_> {
    /// The edges of a member call to unrelated classes' methods; false
    /// when the callee is not one.
    pub(super) fn member_call(&mut self, callee: ExprId, args: &[ExprId]) -> bool {
        let Expr::Member { name, .. } = self.ast.get_expr(callee) else {
            return false;
        };
        let callees = holders(self.ast, name, &|c| self.decls.contains_key(c));
        if callees.is_empty() {
            return false;
        }
        for (i, a) in args.iter().enumerate() {
            if matches!(self.ast.get_expr(*a), Expr::Spread { .. }) {
                self.sink(*a, "extern-arg");
                continue;
            }
            for c in &callees {
                let Some(j) = self.user_param(c, i) else {
                    continue;
                };
                let dest = self.dest_of(&Slot::Param { f: c.clone(), i: j });
                self.edge_stat(*a, c, j, "M3");
                self.flow_to(*a, dest);
            }
        }
        true
    }

    fn user_param(&self, f: &str, i: usize) -> Option<usize> {
        user_param(self.decls.get(f)?.params, i)
    }

    /// One `unknown` record per leaf of unknown shape reaching a slot:
    /// the expression's kind, its source offset, the function it sits
    /// in and the slot.
    pub(super) fn unknown_stat(&self, leaf: ExprId, dest: u32) {
        let kind = match self.ast.get_expr(leaf) {
            Expr::Ident(_) | Expr::UndefSlot(_) => "name",
            Expr::Member { .. } | Expr::OptChain { .. } => "member-read",
            Expr::Call { .. } | Expr::OptCall { .. } => "call",
            Expr::ArrowFn { .. } => "arrow",
            Expr::NewDynamic { .. } => "new",
            Expr::Super { .. } => "super",
            _ => "other",
        };
        let at = (self.ast.expr_spans.get(leaf.0 as usize)).map_or(0, |s| s.start);
        let slot = format!("{:?}", self.g.keys[dest as usize]);
        let f = if self.f.is_empty() {
            "-"
        } else {
            self.f.as_str()
        };
        super::super::emit(&["unknown", kind, &at.to_string(), f, &slot]);
    }

    /// One `sedge` record per declared function an argument may hand to
    /// parameter `j` of `f`.
    pub(super) fn edge_stat(&mut self, a: ExprId, f: &str, j: usize, label: &str) {
        let mut ls = Vec::new();
        leaves(self.ast, a, &mut ls);
        for l in ls {
            if let Val::Named(g) = value(self.ast, self.res, &mut self.g, l) {
                super::super::emit(&["sedge", f, &j.to_string(), &g, label]);
            }
        }
    }
}
