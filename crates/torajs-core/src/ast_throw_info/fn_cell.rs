//! A bare function value of no static origin that crosses into a slot
//! holding fn objects finds its object by its code address at run
//! time, and raises a TypeError when nothing minted one for it
//! (`ssa_lower_call_fn_cell::dynamic`). The crossings are the right
//! arm of a join (`o ?? g(c)`, `o || g(c)`), an argument to a
//! parameter the closure tag gave the closure representation, and an
//! assignment. Whether a join or an assignment target holds fn objects
//! is only settled while lowering, so those two are judged on the
//! value alone: over-marking costs a caller one cold check, a miss
//! strands the TypeError past the caller's `try`.

use super::Scan;
use crate::ast::type_ann::fnsig;
use crate::ast::{Ast, BinOp, Expr, ExprId, Stmt};
use crate::check::Type;
use std::collections::{HashMap, HashSet};

/// The program's fn-valued names the throw scan cannot follow.
pub(crate) struct FnNames {
    /// Fn-typed `let`s, whose value is only known at run time.
    pub(crate) lets: HashSet<String>,
    /// Each FnDecl's parameter positions in the closure representation.
    pub(crate) cls_params: HashMap<String, Vec<usize>>,
}

/// The parameter positions each top-level FnDecl gives the closure
/// representation; FnDecls without one are left out.
pub(crate) fn closure_params(ast: &Ast) -> HashMap<String, Vec<usize>> {
    let mut out = HashMap::new();
    for s in &ast.stmts {
        if let Stmt::FnDecl { name, params, .. } = s {
            let at: Vec<usize> = (params.iter().enumerate())
                .filter(|(_, p)| closure_ann(p.type_ann.as_deref()))
                .map(|(i, _)| i)
                .collect();
            if !at.is_empty() {
                out.insert(name.clone(), at);
            }
        }
    }
    out
}

/// The annotation spellings the lowering reads as `Type::Closure`.
fn closure_ann(ann: Option<&str>) -> bool {
    let Some(t) = ann.map(str::trim_start) else {
        return false;
    };
    let t = crate::ast::type_ann::nullish::nullish_marker(t)
        .map(|(_, r)| r)
        .unwrap_or(t);
    fnsig::is_cls(t) || fnsig::is_mth(t) || (fnsig::is_bare_fn(t) && fnsig::has_rest(t))
}

impl Scan<'_> {
    /// Does the join `eid` (`??`, `||`, `&&`) hand a bare function of
    /// no static origin to a slot that may hold fn objects?
    pub(crate) fn join_arm_raises(&self, eid: ExprId) -> bool {
        match self.ast.get_expr(eid) {
            Expr::BinOp {
                op: BinOp::LOr | BinOp::LAnd,
                right: arm,
                ..
            }
            | Expr::Nullish { rhs: arm, .. } => self.unbound_fn(*arm),
            _ => false,
        }
    }

    /// Does a call to `callee` pass a bare function of no static origin
    /// to a closure-repr parameter?
    pub(crate) fn args_reach_fn_cells(&self, callee: ExprId, args: &[ExprId]) -> bool {
        let Expr::Ident(n) = self.ast.get_expr(callee) else {
            return false;
        };
        (self.fn_names.cls_params.get(n)).is_some_and(|at| {
            !self.fn_values.contains(n)
                && (at.iter()).any(|&i| args.get(i).is_some_and(|&a| self.unbound_fn(a)))
        })
    }

    /// Is `e` a function value the lowering cannot name statically: not
    /// a function literal, not a top-level function, nor a choice among
    /// those?
    pub(crate) fn unbound_fn(&self, e: ExprId) -> bool {
        match self.ast.get_expr(e) {
            Expr::ArrowFn { .. }
            | Expr::Closure { .. }
            | Expr::Number(_)
            | Expr::String(_)
            | Expr::Bool(_)
            | Expr::Null
            | Expr::UndefSlot(_) => false,
            Expr::As { expr, .. } => self.unbound_fn(*expr),
            // the type first: most values are not functions
            Expr::Ident(n) => {
                self.fn_typed(e) && (self.fn_values.contains(n) || self.fn_names.lets.contains(n))
            }
            Expr::Ternary {
                then_branch: l,
                else_branch: r,
                ..
            }
            | Expr::BinOp {
                op: BinOp::LOr | BinOp::LAnd,
                left: l,
                right: r,
            }
            | Expr::Nullish { lhs: l, rhs: r } => self.unbound_fn(*l) || self.unbound_fn(*r),
            Expr::BinOp { .. } => false,
            _ => self.fn_typed(e),
        }
    }

    fn fn_typed(&self, e: ExprId) -> bool {
        fn has_fn(t: &Type) -> bool {
            match t {
                Type::Function(..) => true,
                Type::Nullable(t, _) => has_fn(t),
                Type::Union(ts) => ts.iter().any(has_fn),
                _ => false,
            }
        }
        self.expr_types.get(&e).is_some_and(has_fn)
    }
}
