//! Where each node's value lands: one walk over the statements, the
//! position of a node met twice (or never) unknown.

use std::collections::{HashMap, HashSet};

use crate::ast::desugar_with::walk::stmt_exprs;
use crate::ast::{Ast, BinOp, Expr, ExprId, Param, Stmt};

/// a node that is a call's callee
pub(super) const CALLEE: u8 = 1;
/// a node that is an assignment's target
pub(super) const TARGET: u8 = 2;
/// the scope of a name bound at the top level, or assigned where no
/// binding of it is declared
pub(super) const GLOBAL: u32 = u32::MAX;

/// Where a node's value lands.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pos {
    Unseen,
    /// nowhere a value of another type takes it
    Safe,
    Unsafe,
    /// into node `.0`, as one of its values
    Cover(ExprId),
    /// returned from function `.0`
    Ret(u32),
    /// the receiver argument of call `.0`
    Recv(ExprId),
    /// the object of member node `.0`
    Obj(ExprId),
    /// bound to a name, `Walk::binds[.0]`
    Bind(u32),
}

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
            captures: HashMap::new(),
            fn_index: HashMap::new(),
            new_target: false,
        };
        w.stmts(&ast.stmts, 0, None);
        w.stmts(pending, 0, None);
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

    /// `f`: the function the statements sit in; `ret`: the function a
    /// `return` leaves (none in an arrow body or at the top level).
    fn stmts(&mut self, ss: &'a [Stmt], f: u32, ret: Option<u32>) {
        for s in ss {
            self.stmt(s, f, ret);
        }
    }

    fn stmt(&mut self, s: &'a Stmt, f: u32, ret: Option<u32>) {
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

    fn expr(&mut self, e: ExprId, p: Pos, f: u32, ret: Option<u32>) {
        let i = e.0 as usize;
        if self.pos[i] != Pos::Unseen {
            self.pos[i] = Pos::Unsafe;
            return;
        }
        self.pos[i] = p;
        self.owner[i] = f;
        let ast = self.ast;
        let go = |w: &mut Self, c: ExprId, p: Pos| w.expr(c, p, f, ret);
        match ast.get_expr(e) {
            Expr::BinOp { op, left, right } => {
                let p = match op {
                    BinOp::LAnd | BinOp::LOr => Pos::Cover(e),
                    _ => Pos::Safe,
                };
                go(self, *left, p);
                go(self, *right, p);
            }
            Expr::Unary { expr, .. }
            | Expr::TypeOf { expr }
            | Expr::Delete { expr }
            | Expr::PostIncr { target: expr, .. } => go(self, *expr, Pos::Safe),
            Expr::InstanceOf { expr, rhs } => {
                go(self, *expr, Pos::Safe);
                go(self, *rhs, Pos::Safe);
            }
            Expr::Member { obj, .. } | Expr::OptChain { obj, .. } => go(self, *obj, Pos::Obj(e)),
            Expr::Index { obj, index } | Expr::OptIndex { obj, index } => {
                go(self, *obj, Pos::Obj(e));
                go(self, *index, Pos::Unsafe);
            }
            Expr::Call { callee, args } | Expr::OptCall { callee, args } => {
                self.flags[callee.0 as usize] |= CALLEE;
                go(self, *callee, Pos::Safe);
                let direct =
                    matches!(ast.get_expr(*callee), Expr::Ident(n) if n.starts_with("__cm_"));
                for (k, a) in args.iter().enumerate() {
                    let forward =
                        k == 1 && matches!(ast.get_expr(*a), Expr::Ident(n) if n == "__new_target");
                    let p = match (direct, k) {
                        (true, 0) => Pos::Recv(e),
                        _ if direct && forward => Pos::Safe,
                        _ => Pos::Unsafe,
                    };
                    go(self, *a, p);
                }
            }
            Expr::Assign { target, value } => {
                self.flags[target.0 as usize] |= TARGET;
                go(self, *target, Pos::Safe);
                if let Expr::Ident(n) = ast.get_expr(*target) {
                    let scope = if f != 0 && self.locals.contains(&(f, n.as_str())) {
                        f
                    } else {
                        GLOBAL
                    };
                    self.bind(scope, n, *value, f, ret);
                } else {
                    go(self, *value, Pos::Cover(*target));
                }
            }
            Expr::Array(items) => items.iter().for_each(|x| go(self, *x, Pos::Cover(e))),
            Expr::ObjectLit { fields } => {
                for (_, v) in fields {
                    if let Some(k) = ast.objlit_computed_keys.get(v) {
                        go(self, *k, Pos::Unsafe);
                    }
                    go(self, *v, Pos::Cover(e));
                }
            }
            Expr::ArrowFn { params, body, .. } => {
                self.params(params, f);
                self.stmts(body, f, None);
            }
            Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            } => {
                go(self, *cond, Pos::Safe);
                go(self, *then_branch, Pos::Cover(e));
                go(self, *else_branch, Pos::Cover(e));
            }
            Expr::Sequence { left, right } => {
                go(self, *left, Pos::Safe);
                go(self, *right, Pos::Cover(e));
            }
            Expr::As { expr, .. } => go(self, *expr, Pos::Cover(e)),
            Expr::Nullish { lhs, rhs } => {
                go(self, *lhs, Pos::Cover(e));
                go(self, *rhs, Pos::Cover(e));
            }
            Expr::Ident(n) if n == "__new_target" && p != Pos::Safe => self.new_target = true,
            e => {
                for c in crate::ast::desugar_with::walk::expr_node_children(e) {
                    go(self, c, Pos::Unsafe);
                }
            }
        }
    }
}
