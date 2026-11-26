//! Which statements and expressions are inert: they run no user code,
//! shorten no array and write neither guard name.

use super::{Census, Ctx};
use crate::ast::{BinOp, Expr, ExprId, Stmt, UnaryOp};
use crate::check::Type;

/// `Math` statics that take and return numbers and call nothing.
const MATH_FNS: &[&str] = &[
    "abs", "acos", "acosh", "asin", "asinh", "atan", "atan2", "atanh", "cbrt", "ceil", "clz32",
    "cos", "cosh", "exp", "expm1", "floor", "fround", "hypot", "imul", "log", "log10", "log1p",
    "log2", "max", "min", "pow", "random", "round", "sign", "sin", "sinh", "sqrt", "tan", "tanh",
    "trunc",
];

impl Census {
    /// Is every expression of this statement inert, and does it bind
    /// neither guard name?
    pub(in crate::num_width) fn stmt_inert(&self, a: &Ctx, s: &Stmt) -> bool {
        match s {
            Stmt::Expr(e) => self.expr_inert(a, *e),
            Stmt::Return(o) => o.is_none_or(|e| self.expr_inert(a, e)),
            Stmt::Break(_) | Stmt::Continue(_) => true,
            Stmt::LetDecl { name, init, .. } => {
                name != a.i && name != a.xs && self.expr_inert(a, *init)
            }
            Stmt::Block(v) | Stmt::Multi(v) => v.iter().all(|s| self.stmt_inert(a, s)),
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr_inert(a, *cond)
                    && self.stmt_inert(a, then_branch)
                    && else_branch.as_ref().is_none_or(|e| self.stmt_inert(a, e))
            }
            Stmt::While { cond, body } | Stmt::DoWhile { body, cond } => {
                self.expr_inert(a, *cond) && self.stmt_inert(a, body)
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                init.as_ref().is_none_or(|s| self.stmt_inert(a, s))
                    && cond.is_none_or(|e| self.expr_inert(a, e))
                    && step.is_none_or(|e| self.expr_inert(a, e))
                    && self.stmt_inert(a, body)
            }
            Stmt::Labeled { body, .. } => self.stmt_inert(a, body),
            _ => false,
        }
    }

    /// Runs no user code, shortens no array, writes neither guard
    /// name. Every operand type comes from the checker; an expression
    /// without one is not inert.
    fn expr_inert(&self, a: &Ctx, eid: ExprId) -> bool {
        let ast = a.ast;
        if self.hooks {
            return matches!(
                ast.get_expr(eid),
                Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Null
            );
        }
        let ty = |e: ExprId| a.types.get(&e);
        let prim = |e: ExprId| matches!(ty(e), Some(Type::Number | Type::Boolean));
        let string = |e: ExprId| matches!(ty(e), Some(Type::String));
        let array = |e: ExprId| matches!(ty(e), Some(Type::Array(_)));
        let inert = |e: ExprId| self.expr_inert(a, e);
        let local = |n: &str| n != a.i && n != a.xs && self.declared.contains(n);
        match ast.get_expr(eid) {
            Expr::Number(_)
            | Expr::String(_)
            | Expr::Bool(_)
            | Expr::Null
            | Expr::Uninit
            | Expr::BigInt { .. } => true,
            Expr::Ident(n) => {
                self.declared.contains(n) || matches!(n.as_str(), "undefined" | "NaN" | "Infinity")
            }
            Expr::Assign { target, value } => {
                inert(*value)
                    && match ast.get_expr(*target) {
                        Expr::Ident(n) => local(n),
                        Expr::Index { obj, index } => {
                            a.grows && array(*obj) && prim(*index) && inert(*obj) && inert(*index)
                        }
                        _ => false,
                    }
            }
            Expr::PostIncr { target, .. } => {
                prim(*target)
                    && match ast.get_expr(*target) {
                        Expr::Ident(n) => local(n),
                        Expr::Index { obj, index } => {
                            a.grows && array(*obj) && prim(*index) && inert(*obj) && inert(*index)
                        }
                        _ => false,
                    }
            }
            Expr::BinOp { op, left, right } => {
                let (l, r) = (*left, *right);
                inert(l)
                    && inert(r)
                    && match op {
                        BinOp::Eq | BinOp::Neq | BinOp::LAnd | BinOp::LOr => true,
                        BinOp::Add
                        | BinOp::Lt
                        | BinOp::Gt
                        | BinOp::Le
                        | BinOp::Ge
                        | BinOp::LooseEq
                        | BinOp::LooseNeq => (prim(l) && prim(r)) || (string(l) && string(r)),
                        _ => prim(l) && prim(r),
                    }
            }
            Expr::Unary { op, expr } => inert(*expr) && (*op == UnaryOp::Not || prim(*expr)),
            Expr::TypeOf { expr } | Expr::As { expr, .. } => inert(*expr),
            Expr::Nullish {
                lhs: left,
                rhs: right,
            }
            | Expr::Sequence { left, right } => inert(*left) && inert(*right),
            Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            } => inert(*cond) && inert(*then_branch) && inert(*else_branch),
            Expr::Index { obj, index } => {
                (array(*obj) || string(*obj)) && prim(*index) && inert(*obj) && inert(*index)
            }
            Expr::Member { obj, name } => {
                name == "length" && (array(*obj) || string(*obj)) && inert(*obj)
            }
            Expr::Call { callee, args } => self.call_inert(a, *callee, args),
            _ => false,
        }
    }

    /// A call is inert only as a `Math` static over primitives, or as
    /// the builtin `push` / `charCodeAt` on an inert receiver.
    fn call_inert(&self, a: &Ctx, callee: ExprId, args: &[ExprId]) -> bool {
        let ast = a.ast;
        let ty = |e: ExprId| a.types.get(&e);
        let prim = |e: ExprId| matches!(ty(e), Some(Type::Number | Type::Boolean));
        let string = |e: ExprId| matches!(ty(e), Some(Type::String));
        let array = |e: ExprId| matches!(ty(e), Some(Type::Array(_)));
        let inert = |e: ExprId| self.expr_inert(a, e);
        let Expr::Member { obj, name } = ast.get_expr(callee) else {
            return false;
        };
        let args_inert = args.iter().all(|e| inert(*e));
        let math = matches!(ast.get_expr(*obj), Expr::Ident(m) if m == "Math")
            && !self.math_opaque
            && !self.declared.contains("Math")
            && MATH_FNS.contains(&name.as_str())
            && !self.shadow.writes_static("Math", name)
            && args.iter().all(|e| prim(*e));
        let push =
            a.grows && name == "push" && array(*obj) && !self.shadow.shadows("Array", "push");
        let char_code = name == "charCodeAt"
            && string(*obj)
            && !self.shadow.shadows("String", "charCodeAt")
            && args.iter().all(|e| prim(*e));
        args_inert && (math || ((push || char_code) && inert(*obj)))
    }
}
