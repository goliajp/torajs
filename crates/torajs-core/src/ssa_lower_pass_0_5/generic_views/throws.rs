//! The functions a generic view's by-name access can make throw, for
//! the may-throw fixed point (`ast_throw_info`).

use std::collections::{HashMap, HashSet};

use super::{GenericViews, class_ref};
use crate::ast::{Ast, ExprId};
use crate::check::Type;

impl GenericViews {
    /// The method bodies whose `this` is a view that may hold another
    /// instance: their entry check can call the instance's own body by
    /// name and throw what that throws (`ssa_lower_fn::this_guard`).
    pub(crate) fn entered_across(&self, ast: &Ast) -> Vec<String> {
        let views: HashSet<&str> = self.views.iter().map(|v| v.name.as_str()).collect();
        (ast.stmts.iter())
            .filter_map(|s| match s {
                crate::ast::Stmt::FnDecl { name, params, .. } if name.starts_with("__cm_") => {
                    let this = params.first().filter(|p| p.name == "__this")?;
                    views
                        .contains(this.type_ann.as_deref()?)
                        .then(|| name.clone())
                }
                _ => None,
            })
            .collect()
    }

    /// The functions whose own frame reads, writes or calls a member of
    /// a view: the access may go by name, and the checked cast that
    /// brings its answer back throws a TypeError for a value the view's
    /// type cannot hold, whatever the body it reaches.
    fn view_sites(&self, ast: &Ast, expr_types: &HashMap<ExprId, Type>) -> Vec<String> {
        use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
        let views: HashSet<&str> = self.views.iter().map(|v| v.name.as_str()).collect();
        let on_view = |e: ExprId| match ast.get_expr(e) {
            crate::ast::Expr::Member { obj, .. } | crate::ast::Expr::OptChain { obj, .. } => {
                (expr_types.get(obj).and_then(class_ref))
                    .is_some_and(|n| views.contains(n.as_str()))
            }
            _ => false,
        };
        let mut out = Vec::new();
        for s in &ast.stmts {
            let crate::ast::Stmt::FnDecl { name, body, .. } = s else {
                continue;
            };
            let mut todo: Vec<ExprId> = Vec::new();
            for st in body {
                visit_stmt_exprs(st, &mut |e| todo.push(e));
            }
            let mut hit = false;
            while let Some(e) = todo.pop() {
                if on_view(e) {
                    hit = true;
                    break;
                }
                visit_expr_children(ast, e, &mut |c| todo.push(c));
            }
            if hit {
                out.push(name.clone());
            }
        }
        out
    }

    /// The program's may-throw facts (`ast_throw_info`), with every
    /// [`Self::entered_across`] body and every [`Self::view_sites`]
    /// function seeding the fixed point: a caller of one, and its
    /// callers, check for what its by-name access throws.
    pub(crate) fn may_throw_fns(
        &self,
        ast: &Ast,
        expr_types: &HashMap<ExprId, Type>,
        widths: &crate::num_width::WidthTable,
        (names, cross): (
            (&crate::ssa_lower_pass_0_5::live_field_census::Live, bool),
            &crate::ssa_lower::proofs::crossed::Cross<'_>,
        ),
    ) -> crate::ast_throw_info_fixpoint::ThrowFacts {
        let mut entered = self.entered_across(ast);
        if !self.views.is_empty() {
            entered.extend(self.view_sites(ast, expr_types));
        }
        let program = (names, entered.as_slice(), cross);
        crate::ast_throw_info::compute_may_throw_fns(ast, expr_types, widths, program)
    }
}
