//! Which declaration each `Ident` read and assignment target names, by
//! scope: block, function and capture scopes, `var` hoisted to its
//! function, a lifted closure seeing its defining scope through its
//! captures, a lifted nested declaration's defaults read where it is
//! called. The walk has the shape of the slot-read walk beside it; its
//! frames name declarations instead of what they hold.

use super::graph::Slot;
use crate::ast::desugar_async_sm_walk::visit_expr_children;
use crate::ast::{Ast, Expr, ExprId, Param, Stmt};
use crate::ast_closure_param_tag::push_child_stmts;
use std::collections::HashMap;

/// What a name resolves to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Target {
    Slot(Slot),
    /// a function declaration, by its name
    Fn(String),
    /// a binding that never holds a function the analysis tracks
    /// (a catch parameter, a desugared loop counter)
    Other,
}

type Frame = HashMap<String, Target>;

pub(super) struct Resolved {
    pub(super) targets: HashMap<ExprId, Target>,
    /// the functions lifted out of a closure literal
    pub(super) lifted: HashMap<String, usize>,
}

/// Every body the program has: the top level (`""`) and each function
/// declaration, with its parameters.
pub(super) fn bodies(ast: &Ast) -> Vec<(&str, &[Stmt], &[Param])> {
    let mut out: Vec<(&str, &[Stmt], &[Param])> = vec![("", &ast.stmts, &[])];
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::FnDecl {
            name, params, body, ..
        } = s
        {
            out.push((name, body, params));
        }
        push_child_stmts(s, &mut stack);
    }
    out
}

pub(super) fn resolve(ast: &Ast) -> Resolved {
    let all = bodies(ast);
    let mut lifted: HashMap<&str, &[Param]> = (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Closure { fn_name, .. } => Some((fn_name.as_str(), &[][..])),
            _ => None,
        })
        .collect();
    let mut padded: HashMap<&str, &[Param]> = HashMap::new();
    for (name, _, params) in &all {
        if let Some(ps) = lifted.get_mut(name) {
            *ps = *params;
        }
        if ast.nested_fn_names.contains_key(*name) {
            padded.insert(*name, *params);
        }
    }
    let mut top = Frame::new();
    declare_block(&mut top, "", &ast.stmts.iter().collect::<Vec<_>>());
    hoisted_vars("", &ast.stmts, &mut top);
    let mut inherited: HashMap<String, Frame> = HashMap::new();
    loop {
        let mut w = Walk {
            ast,
            f: String::new(),
            frames: Vec::new(),
            targets: HashMap::new(),
            inherited: HashMap::new(),
            lifted: &lifted,
            padded: &padded,
        };
        for (name, body, params) in &all {
            w.f = name.to_string();
            w.frames = vec![top.clone()];
            w.frames.extend(inherited.get(*name).cloned());
            let mut own: Frame = (params.iter().enumerate())
                .map(|(i, p)| (p.name.clone(), param_target(name, i)))
                .collect();
            hoisted_vars(name, body, &mut own);
            w.frames.push(own);
            if !lifted.contains_key(name) && !padded.contains_key(name) {
                w.defaults(params);
            }
            w.block(body);
        }
        if w.inherited == inherited {
            let lifted = lifted.iter().map(|(n, p)| (n.to_string(), p.len()));
            return Resolved {
                targets: w.targets,
                lifted: lifted.collect(),
            };
        }
        inherited = w.inherited;
    }
}

fn param_target(f: &str, i: usize) -> Target {
    Target::Slot(Slot::Param {
        f: f.to_string(),
        i,
    })
}

/// The lexical declarations of one block.
fn declare_block(frame: &mut Frame, f: &str, stmts: &[&Stmt]) {
    let mut decls: Vec<&Stmt> = stmts.to_vec();
    while let Some(s) = decls.pop() {
        match s {
            Stmt::Multi(inner) => decls.extend(inner),
            Stmt::ExportDecl { inner: Some(i), .. } => decls.push(i),
            Stmt::LetDecl {
                name,
                init,
                is_var: false,
                ..
            } => {
                let slot = Slot::Let {
                    f: f.to_string(),
                    name: name.clone(),
                    init: *init,
                };
                frame.insert(name.clone(), Target::Slot(slot));
            }
            Stmt::FnDecl { name, .. } => {
                frame.insert(name.clone(), Target::Fn(name.clone()));
            }
            Stmt::UsingDecl { name, .. } => {
                frame.insert(name.clone(), Target::Other);
            }
            _ => {}
        }
    }
}

/// A body's `var` declarations, hoisted to its own frame.
fn hoisted_vars(f: &str, body: &[Stmt], out: &mut Frame) {
    let mut stack: Vec<&Stmt> = body.iter().collect();
    while let Some(s) = stack.pop() {
        match s {
            Stmt::FnDecl { .. } => continue,
            Stmt::LetDecl {
                name,
                init,
                is_var: true,
                ..
            } => {
                let slot = Slot::Let {
                    f: f.to_string(),
                    name: name.clone(),
                    init: *init,
                };
                out.insert(name.clone(), Target::Slot(slot));
            }
            _ => {}
        }
        push_child_stmts(s, &mut stack);
    }
}

struct Walk<'a> {
    ast: &'a Ast,
    f: String,
    /// innermost last
    frames: Vec<Frame>,
    targets: HashMap<ExprId, Target>,
    inherited: HashMap<String, Frame>,
    lifted: &'a HashMap<&'a str, &'a [Param]>,
    padded: &'a HashMap<&'a str, &'a [Param]>,
}

impl Walk<'_> {
    fn lookup(&self, n: &str) -> Option<&Target> {
        self.frames.iter().rev().find_map(|f| f.get(n))
    }

    /// The names in scope among `names`, with what they resolve to.
    fn seen<'n>(&self, names: impl Iterator<Item = &'n String>) -> Frame {
        let found = names.filter_map(|n| self.lookup(n).map(|t| (n.clone(), t.clone())));
        found.collect()
    }

    fn inherit(&mut self, f: &str, names: Frame) {
        let into = self.inherited.entry(f.to_string()).or_default();
        into.extend(names);
    }

    fn block(&mut self, stmts: &[Stmt]) {
        let refs: Vec<&Stmt> = stmts.iter().collect();
        self.scope(&refs, |_| {});
    }

    fn scope(&mut self, stmts: &[&Stmt], rest: impl FnOnce(&mut Self)) {
        let mut frame = Frame::new();
        declare_block(&mut frame, &self.f.clone(), stmts);
        self.frames.push(frame);
        for s in stmts {
            self.stmt(s);
        }
        rest(self);
        self.frames.pop();
    }

    fn with(&mut self, frame: Frame, f: impl FnOnce(&mut Self)) {
        self.frames.push(frame);
        f(self);
        self.frames.pop();
    }

    fn defaults(&mut self, params: &[Param]) {
        let ds = params.iter().filter_map(|p| p.default);
        ds.for_each(|d| self.expr(d));
    }

    fn sub(&mut self, s: &Stmt) {
        match s {
            Stmt::Block(b) => self.block(b),
            _ => self.block(std::slice::from_ref(s)),
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Expr(e) | Stmt::Throw(e) | Stmt::Yield(e) | Stmt::Return(Some(e)) => {
                self.expr(*e)
            }
            Stmt::LetDecl { init, .. } | Stmt::UsingDecl { init, .. } => self.expr(*init),
            Stmt::YieldInto { value, .. } => self.expr(*value),
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr(*cond);
                self.sub(then_branch);
                if let Some(b) = else_branch {
                    self.sub(b);
                }
            }
            Stmt::While { cond, body } | Stmt::DoWhile { body, cond } => {
                self.expr(*cond);
                self.sub(body);
            }
            Stmt::Switch {
                scrutinee,
                cases,
                default,
                ..
            } => {
                self.expr(*scrutinee);
                let bodies = cases.iter().flat_map(|c| &c.body);
                let all: Vec<&Stmt> = bodies.chain(default.iter().flatten()).collect();
                self.scope(&all, |w| cases.iter().for_each(|c| w.expr(c.value)));
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                let head: Vec<&Stmt> = init.iter().map(|i| &**i).collect();
                self.scope(&head, |w| {
                    cond.iter().chain(step.iter()).for_each(|e| w.expr(*e));
                    w.sub(body);
                });
            }
            _ => self.stmt_rest(s),
        }
    }

    fn stmt_rest(&mut self, s: &Stmt) {
        let other = |n: &String| (n.clone(), Target::Other);
        match s {
            Stmt::ForOfSplitIter {
                var_name,
                parent,
                sep,
                body,
            } => {
                self.expr(*parent);
                self.expr(*sep);
                self.with([other(var_name)].into(), |w| w.sub(body));
            }
            Stmt::ForOf {
                var_name,
                src_ident,
                i_ident,
                elem_expr,
                body,
                forin_obj,
                ..
            } => {
                if let Some(o) = forin_obj {
                    self.expr(*o);
                }
                let heads: Frame = [other(src_ident), other(i_ident)].into();
                self.with(heads, |w| w.expr(*elem_expr));
                let bind = Slot::Bind {
                    f: self.f.clone(),
                    name: var_name.clone(),
                    at: *elem_expr,
                };
                let frame = [(var_name.clone(), Target::Slot(bind))].into();
                self.with(frame, |w| w.sub(body));
            }
            Stmt::Labeled { body, .. } => self.sub(body),
            Stmt::Try {
                body,
                catch_param,
                catch_body,
                finally_body,
                ..
            } => {
                self.block(body);
                let cp: Frame = catch_param.iter().map(other).collect();
                self.with(cp, |w| w.block(catch_body));
                if let Some(f) = finally_body {
                    self.block(f);
                }
            }
            Stmt::Block(b) => self.block(b),
            Stmt::Multi(b) => b.iter().for_each(|s| self.stmt(s)),
            Stmt::FnDecl { name, .. } if !self.lifted.contains_key(name.as_str()) => {
                let all: Vec<&String> = self.frames.iter().flat_map(|f| f.keys()).collect();
                let seen = self.seen(all.into_iter());
                self.inherit(name, seen);
            }
            Stmt::ExportDecl {
                inner,
                default_expr,
                ..
            } => {
                if let Some(i) = inner {
                    self.stmt(i);
                }
                if let Some(e) = default_expr {
                    self.expr(*e);
                }
            }
            _ => {}
        }
    }

    fn expr(&mut self, e: ExprId) {
        match self.ast.get_expr(e) {
            Expr::Ident(n) => {
                if let Some(t) = self.lookup(n).cloned() {
                    self.targets.insert(e, t);
                }
            }
            Expr::Call { callee, .. } => {
                if let Expr::Ident(f) = self.ast.get_expr(*callee)
                    && let Some(params) = self.padded.get(f.as_str()).copied()
                {
                    self.defaults(params);
                }
            }
            Expr::Closure { fn_name, captures } => {
                let caught = self.seen(captures.iter());
                self.inherit(fn_name, caught);
                // a default the closure kept reads names where the closure
                // is written; they need not be among its captures
                let params = self.lifted.get(fn_name.as_str()).copied().unwrap_or(&[]);
                let own = (params.iter().enumerate())
                    .map(|(i, p)| (p.name.clone(), param_target(fn_name, i)));
                self.with(own.collect(), |w| w.defaults(params));
            }
            _ => {}
        }
        visit_expr_children(self.ast, e, &mut |c| self.expr(c));
    }
}
