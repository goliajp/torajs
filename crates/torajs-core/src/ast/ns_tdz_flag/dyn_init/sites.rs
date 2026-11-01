//! Every occurrence of one binding's name that resolves to it, scope
//! by scope: a function, arrow, block, `try` / `catch` / `finally`
//! list, switch, `for` head, for-of variable, catch parameter, class
//! or named function expression that rebinds the name owns what is
//! inside it.

use crate::ast::desugar_generators_tdz_flag::Site;
use crate::ast::desugar_with::walk::{expr_children, stmt_children_ref, stmt_exprs};
use crate::ast::hoist_gen_fn_exprs_self_write::{ctor_field_inits, list_declares};
use crate::ast::{Ast, Expr, ExprId, Param, StaticInit, Stmt};

pub(super) struct Sites<'a> {
    pub(super) ast: &'a Ast,
    pub(super) name: &'a str,
    pub(super) out: Vec<Site>,
}

impl Sites<'_> {
    /// The statements of a list the walk has already found free of a
    /// declaration of the name.
    fn list(&mut self, l: &[Stmt]) {
        if !list_declares(l, self.name) {
            for s in l {
                self.stmt(s);
            }
        }
    }

    fn function(&mut self, params: &[Param], body: &[Stmt]) {
        if params.iter().any(|p| p.name == self.name) || list_declares(body, self.name) {
            return;
        }
        // a default is code of the function (§10.2.11)
        for d in params.iter().filter_map(|p| p.default) {
            self.expr(d);
        }
        for s in body {
            self.stmt(s);
        }
    }

    pub(super) fn stmt(&mut self, s: &Stmt) {
        let name = self.name;
        match s {
            Stmt::FnDecl { params, body, .. } => self.function(params, body),
            Stmt::Block(l) => self.list(l),
            Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. }
                if var_name == name => {}
            Stmt::For {
                init: Some(init), ..
            } if for_head_declares(init, name) => {}
            Stmt::Try {
                body,
                catch_param,
                catch_body,
                finally_body,
                ..
            } => {
                self.list(body);
                if catch_param.as_deref() != Some(name) {
                    self.list(catch_body);
                }
                if let Some(f) = finally_body {
                    self.list(f);
                }
            }
            Stmt::Switch {
                scrutinee,
                cases,
                default,
                ..
            } => {
                self.expr(*scrutinee);
                let clauses = cases.iter().map(|c| &c.body).chain(default);
                if clauses.clone().any(|b| list_declares(b, name)) {
                    return;
                }
                for c in cases {
                    self.expr(c.value);
                }
                for c in clauses.flatten() {
                    self.stmt(c);
                }
            }
            Stmt::ClassDecl { .. } => self.class(s),
            _ => {
                for e in stmt_exprs(s) {
                    self.expr(e);
                }
                for c in stmt_children_ref(s) {
                    self.stmt(c);
                }
            }
        }
    }

    /// A class's members are functions; the heritage expression runs in
    /// the enclosing code, and the instance field initializers the
    /// parser spliced into the constructor run in the class body's
    /// scope, not the constructor's (§15.7.10).
    fn class(&mut self, s: &Stmt) {
        let Stmt::ClassDecl {
            name,
            parent,
            static_init,
            ctor,
            methods,
            static_methods,
            ..
        } = s
        else {
            return;
        };
        if name == self.name {
            return;
        }
        if let Some(p) = parent {
            self.expr(*p);
        }
        if let Some(c) = ctor {
            let fields = ctor_field_inits(self.ast, &c.body);
            for f in &c.body[fields.clone()] {
                self.stmt(f);
            }
            let rest: Vec<Stmt> = c
                .body
                .iter()
                .enumerate()
                .filter(|(i, _)| !fields.contains(i))
                .map(|(_, s)| s.clone())
                .collect();
            self.function(&c.params, &rest);
        }
        for m in methods.iter().chain(static_methods) {
            self.function(&m.params, &m.body);
        }
        for i in static_init {
            match i {
                StaticInit::Field(f) => self.expr(f.init),
                StaticInit::Block(b) => self.function(&[], b),
            }
        }
    }

    pub(super) fn expr(&mut self, eid: ExprId) {
        let (ast, name) = (self.ast, self.name);
        let is_name = |e: ExprId| matches!(ast.get_expr(e), Expr::Ident(n) if n == name);
        match ast.get_expr(eid) {
            Expr::Ident(n) if n == name => self.out.push(Site::Read(eid)),
            Expr::Assign { target, value } if is_name(*target) => {
                self.out.push(Site::Write {
                    assign: eid,
                    value: *value,
                });
                self.expr(*value);
            }
            Expr::PostIncr {
                target,
                is_inc,
                is_prefix,
            } if is_name(*target) => self.out.push(Site::Incr {
                node: eid,
                is_inc: *is_inc,
                is_prefix: *is_prefix,
            }),
            // a named function expression's own name binds in its scope
            // (§15.2.5)
            Expr::ArrowFn { params, body, .. } => {
                if ast.fn_expr_self_names.get(&eid).map(String::as_str) != Some(name) {
                    self.function(params, body);
                }
            }
            _ => {
                for c in expr_children(ast, eid) {
                    self.expr(c);
                }
            }
        }
    }
}

/// §14.7.4.2 — a `for` head's declaration scopes the test, the step
/// and the body.
fn for_head_declares(init: &Stmt, name: &str) -> bool {
    match init {
        Stmt::LetDecl { name: n, .. } => n == name,
        Stmt::Block(list) | Stmt::Multi(list) => list.iter().any(|s| for_head_declares(s, name)),
        _ => false,
    }
}
