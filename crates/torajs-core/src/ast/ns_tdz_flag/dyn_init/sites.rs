//! Every occurrence of the deferred bindings' names that resolves to
//! one of them, all bindings in one walk, scope by scope: a function,
//! arrow, block, `try` / `catch` / `finally` list, switch, `for` head,
//! for-of variable, catch parameter, class or named function
//! expression that rebinds a name owns what is inside it for that
//! name. A scope's declarations are read once on entry and counted
//! against the names they shadow.

use std::collections::HashMap;
use std::ops::Range;

use crate::ast::desugar_generators_tdz_flag::Site;
use crate::ast::desugar_with::walk::{expr_children, stmt_children_ref, stmt_exprs};
use crate::ast::hoist_gen_fn_exprs_self_write::ctor_field_inits;
use crate::ast::{Ast, Expr, ExprId, Param, StaticInit, Stmt};

mod scope;
use scope::{Scope, for_head_names};

pub(super) struct Sites<'a> {
    ast: &'a Ast,
    scope: Scope<'a>,
    writes: HashMap<ExprId, usize>,
    /// the top-level statement being walked, and how many writes it
    /// has run so far
    top_at: usize,
    ran: u32,
    at: Vec<Option<Init>>,
    out: Vec<Vec<Site>>,
    writes_out: Vec<(usize, Site)>,
}

/// each name's reads and updates, all writes in walk order, the inits
type Found = (Vec<Vec<Site>>, Vec<(usize, Site)>, Vec<Init>);

/// Where a binding is initialized: its evaluation function (a top-level
/// statement) and the write's 1-based place among that function's writes.
#[derive(Clone, Copy)]
pub(super) struct Init {
    pub(super) top: usize,
    pub(super) ordinal: u32,
}

impl<'a> Sites<'a> {
    /// `names[i]` is initialized by the statement `writes[i]`.
    pub(super) fn new(ast: &'a Ast, names: &'a [String], writes: &[ExprId]) -> Self {
        Sites {
            ast,
            scope: Scope::new(names),
            writes: writes.iter().enumerate().map(|(i, w)| (*w, i)).collect(),
            top_at: 0,
            ran: 0,
            at: vec![None; names.len()],
            out: names.iter().map(|_| Vec::new()).collect(),
            writes_out: Vec::new(),
        }
    }

    /// The sites of each name, in `names` order, over the program's
    /// top-level statements: a deferred declaration's initializer is
    /// skipped (it runs at the write), and what follows a write in the
    /// evaluation function holding it runs initialized.
    pub(super) fn walk(mut self, stmts: &[Stmt]) -> Found {
        for s in stmts {
            self.top(s);
        }
        let mut at = Vec::with_capacity(self.at.len());
        for (i, a) in self.at.iter().enumerate() {
            let Some(a) = a else {
                let name = self.scope.name_of(i);
                panic!("dyn_init_tdz: no evaluation function writes `{name}`");
            };
            at.push(*a);
        }
        (self.out, self.writes_out, at)
    }

    fn top(&mut self, s: &Stmt) {
        match s {
            Stmt::Multi(v) => v.iter().for_each(|c| self.top(c)),
            Stmt::LetDecl { name, init, .. } if self.ast.deferred_inits.get(name) == Some(init) => {
            }
            other => {
                self.top_at += 1;
                self.ran = 0;
                self.stmt(other);
                self.scope.unwrite();
            }
        }
    }

    fn list(&mut self, l: &[Stmt]) {
        if self.scope.live == 0 {
            return;
        }
        let b = self.scope.bind_list(l, 0..0);
        for s in l {
            self.stmt(s);
        }
        self.scope.unbind(b);
    }

    /// A function's defaults and body, its `skip` statements left out
    /// (a constructor's field initializers, walked apart).
    fn function(&mut self, params: &[Param], body: &[Stmt], skip: Range<usize>) {
        if self.scope.live == 0 {
            return;
        }
        let p = self.scope.bind(params.iter().map(|p| p.name.as_str()));
        let b = self.scope.bind_list(body, skip.clone());
        // a default is code of the function (§10.2.11)
        for d in params.iter().filter_map(|p| p.default) {
            self.expr(d);
        }
        for (i, s) in body.iter().enumerate() {
            if !skip.contains(&i) {
                self.stmt(s);
            }
        }
        self.scope.unbind(b);
        self.scope.unbind(p);
    }

    fn generic(&mut self, s: &Stmt) {
        for e in stmt_exprs(s) {
            self.expr(e);
        }
        for c in stmt_children_ref(s) {
            self.stmt(c);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        if self.scope.live == 0 {
            return;
        }
        match s {
            Stmt::Expr(e) if self.writes.contains_key(e) => {
                let i = self.writes[e];
                if let Expr::Assign { value, .. } = self.ast.get_expr(*e) {
                    self.expr(*value);
                }
                self.ran += 1;
                self.at[i] = Some(Init {
                    top: self.top_at,
                    ordinal: self.ran,
                });
                self.scope.write(i);
            }
            Stmt::FnDecl { params, body, .. } => self.function(params, body, 0..0),
            Stmt::Block(l) => self.list(l),
            Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. } => {
                let b = self.scope.bind([var_name.as_str()]);
                self.generic(s);
                self.scope.unbind(b);
            }
            Stmt::For {
                init: Some(init), ..
            } => {
                let mut names = Vec::new();
                for_head_names(init, &mut names);
                let b = self.scope.bind(names);
                self.generic(s);
                self.scope.unbind(b);
            }
            Stmt::Try {
                body,
                catch_param,
                catch_body,
                finally_body,
                ..
            } => {
                self.list(body);
                let b = self.scope.bind(catch_param.as_deref());
                self.list(catch_body);
                self.scope.unbind(b);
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
                let clauses: Vec<&Vec<Stmt>> =
                    cases.iter().map(|c| &c.body).chain(default).collect();
                let b: Vec<_> = clauses
                    .iter()
                    .map(|c| self.scope.bind_list(c, 0..0))
                    .collect();
                for c in cases {
                    self.expr(c.value);
                }
                for c in clauses.into_iter().flatten() {
                    self.stmt(c);
                }
                b.into_iter().for_each(|b| self.scope.unbind(b));
            }
            Stmt::ClassDecl { .. } => self.class(s),
            _ => self.generic(s),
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
        let b = self.scope.bind([name.as_str()]);
        if let Some(p) = parent {
            self.expr(*p);
        }
        if let Some(c) = ctor {
            let fields = ctor_field_inits(self.ast, &c.body);
            for f in &c.body[fields.clone()] {
                self.stmt(f);
            }
            self.function(&c.params, &c.body, fields);
        }
        for m in methods.iter().chain(static_methods) {
            self.function(&m.params, &m.body, 0..0);
        }
        for i in static_init {
            match i {
                StaticInit::Field(f) => self.expr(f.init),
                StaticInit::Block(b) => self.function(&[], b, 0..0),
            }
        }
        self.scope.unbind(b);
    }

    fn expr(&mut self, eid: ExprId) {
        if self.scope.live == 0 {
            return;
        }
        let ast = self.ast;
        let target = match ast.get_expr(eid) {
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => {
                match ast.get_expr(*target) {
                    Expr::Ident(n) => self.scope.resolve(n),
                    _ => None,
                }
            }
            _ => None,
        };
        match (ast.get_expr(eid), target) {
            (Expr::Ident(n), _) => {
                if let Some(i) = self.scope.resolve(n) {
                    self.out[i].push(Site::Read(eid));
                }
            }
            (Expr::Assign { value, .. }, Some(i)) => {
                let site = Site::Write {
                    assign: eid,
                    value: *value,
                };
                self.writes_out.push((i, site));
                self.expr(*value);
            }
            (
                Expr::PostIncr {
                    is_inc, is_prefix, ..
                },
                Some(i),
            ) => self.out[i].push(Site::Incr {
                node: eid,
                is_inc: *is_inc,
                is_prefix: *is_prefix,
            }),
            // a named function expression's own name binds in its scope
            // (§15.2.5)
            (Expr::ArrowFn { params, body, .. }, _) => {
                let self_name = ast.fn_expr_self_names.get(&eid).map(String::as_str);
                let b = self.scope.bind(self_name);
                self.function(params, body, 0..0);
                self.scope.unbind(b);
            }
            _ => {
                for c in expr_children(ast, eid) {
                    self.expr(c);
                }
            }
        }
    }
}
