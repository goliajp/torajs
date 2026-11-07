//! Where each node's value lands: one walk over the statements, the
//! position of a node met twice (or never) unknown.

use std::collections::{HashMap, HashSet};

use super::Pos;
use crate::ast::desugar_with::walk::stmt_exprs;
use crate::ast::{Ast, Expr, ExprId, Param, Stmt};

mod expr;

/// a node that is a call's callee
pub(super) const CALLEE: u8 = 1;
/// a node that is an assignment's target
pub(super) const TARGET: u8 = 2;
/// the scope of a name bound at the top level, or assigned where no
/// binding of it is declared
pub(super) const GLOBAL: u32 = u32::MAX;

pub(super) struct Walk<'a> {
    ast: &'a Ast,
    pub(super) pos: Vec<Pos>,
    pub(super) flags: Vec<u8>,
    /// the function each node sits in (0: the top level)
    pub(super) owner: Vec<u32>,
    pub(super) fns: Vec<&'a str>,
    /// (scope, name, value) of each binding and assignment to a name
    pub(super) binds: Vec<(u32, &'a str, ExprId)>,
    locals: HashSet<(u32, &'a str)>,
    /// every name some binding in some scope spells
    names: HashSet<&'a str>,
    /// the closures capturing each name
    captures: HashMap<&'a str, Vec<&'a str>>,
    fn_index: HashMap<&'a str, u32>,
    /// `new.target` read other than to forward it
    pub(super) new_target: bool,
}

impl<'a> Walk<'a> {
    pub(super) fn run(ast: &'a Ast, pending: &'a [Stmt]) -> Self {
        let mut w = Walk {
            ast,
            pos: vec![Pos::Unseen; ast.exprs.len()],
            flags: vec![0; ast.exprs.len()],
            owner: vec![0; ast.exprs.len()],
            fns: vec![""],
            binds: Vec::new(),
            locals: HashSet::new(),
            names: HashSet::new(),
            captures: HashMap::new(),
            fn_index: HashMap::new(),
            new_target: false,
        };
        w.stmts(&ast.stmts, 0, None);
        w.stmts(pending, 0, None);
        w.names.extend(w.locals.iter().map(|&(_, n)| n));
        w.names.extend(w.fns.iter().copied());
        for (i, e) in ast.exprs.iter().enumerate() {
            match e {
                Expr::NewTarget => w.new_target = true,
                Expr::Closure { fn_name, captures } if w.pos[i] != Pos::Unseen => {
                    for n in captures {
                        w.captures.entry(n.as_str()).or_default().push(fn_name);
                    }
                }
                _ => {}
            }
        }
        w
    }

    /// The functions of the closures capturing `name`.
    pub(super) fn capturers(&self, name: &str) -> Vec<u32> {
        (self.captures.get(name).into_iter().flatten())
            .filter_map(|f| self.fn_index.get(f).copied())
            .collect()
    }

    /// Does a binding in some scope spell `name`?
    pub(super) fn binds_name(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    /// `f`: the function the statements sit in; `ret`: the function a
    /// `return` leaves (none in an arrow body or at the top level).
    fn stmts(&mut self, ss: &'a [Stmt], f: u32, ret: Option<u32>) {
        for s in ss {
            self.stmt(s, f, ret);
        }
    }

    fn stmt(&mut self, s: &'a Stmt, f: u32, ret: Option<u32>) {
        if let Stmt::ForOf { var_name: n, .. }
        | Stmt::ForOfSplitIter { var_name: n, .. }
        | Stmt::UsingDecl { name: n, .. } = s
        {
            self.names.insert(n);
        }
        match s {
            Stmt::FnDecl {
                name, params, body, ..
            } => {
                let g = self.fns.len() as u32;
                self.fns.push(name);
                self.fn_index.insert(name, g);
                self.params(params, g);
                self.stmts(body, g, Some(g));
                return;
            }
            Stmt::LetDecl { name, init, .. } => {
                self.locals.insert((f, name.as_str()));
                let scope = if f == 0 { GLOBAL } else { f };
                self.bind(scope, name, *init, f, ret);
                return;
            }
            Stmt::Return(Some(e)) => {
                let p = ret.map_or(Pos::Unsafe, Pos::Ret);
                return self.expr(*e, p, f, ret);
            }
            Stmt::Expr(_)
            | Stmt::If { .. }
            | Stmt::While { .. }
            | Stmt::DoWhile { .. }
            | Stmt::For { .. }
            | Stmt::Switch { .. } => {
                for e in stmt_exprs(s) {
                    self.expr(e, Pos::Safe, f, ret);
                }
            }
            Stmt::Try {
                catch_param: Some(n),
                ..
            } => drop(self.locals.insert((f, n.as_str()))),
            Stmt::ExportDecl {
                default_expr: Some(e),
                ..
            } => self.expr(*e, Pos::Unsafe, f, ret),
            _ => {
                for e in stmt_exprs(s) {
                    self.expr(e, Pos::Unsafe, f, ret);
                }
            }
        }
        match s {
            Stmt::Block(v) | Stmt::Multi(v) => self.stmts(v, f, ret),
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                self.stmt(then_branch, f, ret);
                if let Some(e) = else_branch {
                    self.stmt(e, f, ret);
                }
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::Labeled { body, .. }
            | Stmt::ForOf { body, .. }
            | Stmt::ForOfSplitIter { body, .. } => self.stmt(body, f, ret),
            Stmt::For { init, body, .. } => {
                if let Some(i) = init {
                    self.stmt(i, f, ret);
                }
                self.stmt(body, f, ret);
            }
            Stmt::Switch { cases, default, .. } => {
                for c in cases {
                    self.stmts(&c.body, f, ret);
                }
                if let Some(d) = default {
                    self.stmts(d, f, ret);
                }
            }
            Stmt::Try {
                body,
                catch_body,
                finally_body,
                ..
            } => {
                self.stmts(body, f, ret);
                self.stmts(catch_body, f, ret);
                if let Some(b) = finally_body {
                    self.stmts(b, f, ret);
                }
            }
            Stmt::ExportDecl { inner: Some(s), .. } => self.stmt(s, f, ret),
            _ => {}
        }
    }

    fn params(&mut self, params: &'a [Param], f: u32) {
        for p in params {
            self.locals.insert((f, p.name.as_str()));
            if let Some(d) = p.default {
                self.expr(d, Pos::Unsafe, f, None);
            }
        }
    }

    fn bind(&mut self, scope: u32, name: &'a str, value: ExprId, f: u32, ret: Option<u32>) {
        let i = self.binds.len() as u32;
        self.binds.push((scope, name, value));
        self.expr(value, Pos::Bind(i), f, ret);
    }
}
