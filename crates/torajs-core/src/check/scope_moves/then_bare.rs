//! Which declaration a `.then` / `.catch` handler written as a bare
//! name reads.
//!
//! The reaction kernels call a handler through its code address, and a
//! value its parameter lane cannot hold runs the function's any twin,
//! found by that address (torajs-promise `then_twin`). The lowering
//! lists the handlers per argument, so the checker answers here, at the
//! argument's position, what the name reaches: a parameter, a `let` or
//! a capture sharing a top-level function's name holds a value of its
//! own (§9.4.2), never that function.

use super::*;

impl Checker {
    /// Record each handler argument of the `.then` / `.catch` call
    /// `callee(args)` that names a local binding while a top-level
    /// function shares its name.
    pub(crate) fn record_then_scope(&mut self, ast: &Ast, callee: ExprId, args: &[ExprId]) {
        let Expr::Member { name, .. } = ast.get_expr(callee) else {
            return;
        };
        if !matches!(name.as_str(), "then" | "catch") {
            return;
        }
        for &a in args.iter().take(2) {
            if let Expr::Ident(n) = ast.get_expr(a)
                && self.scopes.iter().any(|s| s.contains_key(n))
                && (ast.stmts.iter()).any(|s| matches!(s, Stmt::FnDecl { name, .. } if name == n))
            {
                self.face_slots.then_local.insert(a);
            }
        }
    }

    /// Record the handler argument `arg` of a `.then` / `.catch` over a
    /// `Promise<any>` whose parameter lane a settled value can fail to
    /// fit, when it names a top-level function declaration, directly or
    /// through an immutable `const h = f`.
    pub(crate) fn record_then_bare(&mut self, ast: &Ast, arg: ExprId) {
        let Expr::Ident(n) = ast.get_expr(arg) else {
            return;
        };
        let f = match self.callee_at(ast, n) {
            Callee::TopFn(f) | Callee::ConstOf(f) => f,
            _ => return,
        };
        if !self.closure_fn_names.contains(&f) {
            self.face_slots.then_bare.insert(arg, f);
        }
    }
}
