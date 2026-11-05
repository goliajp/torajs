//! The expression half of the class flag's walk: which nodes read the
//! class's name, and how each is guarded.

use super::Walk;
use crate::ast::desugar_generators_tdz_flag::{Site, Step};
use crate::ast::desugar_with::walk::expr_children;
use crate::ast::{Expr, ExprId};

impl Walk<'_> {
    /// One expression. A guarded node's head, the child that holds the
    /// name, stays bare (a member's index is still walked); the rest of
    /// its children are walked as usual.
    pub(super) fn expr(&mut self, eid: ExprId) {
        let (site, head) = match self.ast.get_expr(eid) {
            Expr::Ident(n) if n == self.name => (Step::Site(Site::Read(eid)), None),
            // a named function expression binds its own name around its
            // parameters and body (§15.2.5)
            Expr::ArrowFn { .. }
                if self.ast.fn_expr_self_names.get(&eid).map(String::as_str) == Some(self.name) =>
            {
                return;
            }
            Expr::Ident(n) if self.lifted.iter().any(|l| l == n) => (Step::Wrap(eid), None),
            Expr::ArrowFn { .. } => {
                let Expr::ArrowFn { params, body, .. } = &mut self.ast.exprs[eid.0 as usize] else {
                    unreachable!()
                };
                let params = params.clone();
                let mut body = std::mem::take(body);
                let heritage = self.heritage.take();
                self.function(&params, &mut body);
                self.heritage = heritage;
                if let Expr::ArrowFn { body: b, .. } = &mut self.ast.exprs[eid.0 as usize] {
                    *b = body;
                }
                return;
            }
            Expr::Assign { target, value } if self.is_name(*target) => {
                let site = Site::Write {
                    assign: eid,
                    value: *value,
                };
                (Step::Site(site), Some(*target))
            }
            Expr::PostIncr {
                target,
                is_inc,
                is_prefix,
            } if self.is_name(*target) => {
                let site = Site::Incr {
                    node: eid,
                    is_inc: *is_inc,
                    is_prefix: *is_prefix,
                };
                (Step::Site(site), Some(*target))
            }
            Expr::Assign { target: t, .. }
            | Expr::PostIncr { target: t, .. }
            | Expr::Call { callee: t, .. }
                if self.on_name(*t) =>
            {
                (Step::Wrap(eid), Some(*t))
            }
            Expr::Member { obj, .. } | Expr::Index { obj, .. } if self.is_name(*obj) => {
                (Step::Wrap(eid), Some(*obj))
            }
            Expr::New { class_name, .. } if class_name == self.name => (Step::Wrap(eid), None),
            Expr::InstanceOf { expr, rhs } if self.is_name(*rhs) => {
                let site = Step::InstanceOf {
                    node: eid,
                    operand: *expr,
                };
                (site, Some(*rhs))
            }
            _ => {
                for c in expr_children(self.ast, eid) {
                    self.expr(c);
                }
                return;
            }
        };
        match &mut self.heritage {
            Some(hit) => *hit = true,
            None => self.sites.push(site),
        }
        for c in expr_children(self.ast, eid) {
            if Some(c) != head {
                self.expr(c);
            } else if let Expr::Index { obj, index } = self.ast.get_expr(c)
                && self.is_name(*obj)
            {
                self.expr(*index);
            }
        }
    }

    /// `name.x` / `name[k]`: a member read off the name.
    fn on_name(&self, e: ExprId) -> bool {
        matches!(self.ast.get_expr(e),
            Expr::Member { obj, .. } | Expr::Index { obj, .. } if self.is_name(*obj))
    }
}
