//! The scope walk behind
//! [`crate::ast_closure_param_tag::slot_bind::resolve`]: block,
//! function and capture scopes over a shared top-level frame, each
//! frame naming the declaration each of its names binds.

use crate::ast::desugar_async_sm_walk::visit_expr_children;
use crate::ast::{Ast, Expr, ExprId, Param, Stmt};
use crate::ast_closure_param_tag::decl_table::{
    DeclId, DeclKind, Frame, Scopes, Site, UNRESOLVED, declare, declare_block,
};
use crate::ast_closure_param_tag::slot_bind::param_bound;
use std::collections::HashMap;

/// What a binding holds, as far as the reads resolving to it care.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Bound {
    #[default]
    Other,
    /// an array or iterable of fn values, by its annotation: each
    /// element read out of it is a closure cell
    FnElems,
    /// initialized from a slot read: a closure cell itself
    SlotRead,
}

pub(crate) struct Walk<'a> {
    pub(crate) ast: &'a Ast,
    /// the top level's bindings, under every body
    pub(crate) top: Frame,
    /// innermost last
    pub(crate) frames: Vec<Frame>,
    pub(crate) scopes: Scopes,
    pub(crate) inherited: HashMap<String, Frame>,
    /// the declarations lifted out of a closure, with their params:
    /// each body sees its defining scope only through its captures
    /// and the top level
    pub(crate) lifted: &'a HashMap<&'a str, &'a [Param]>,
    /// the nested declarations lifted to the top level, with their
    /// params: a default each keeps is pasted into its calls, which sit
    /// in the function it was declared in
    pub(crate) padded: &'a HashMap<&'a str, &'a [Param]>,
}

impl Walk<'_> {
    fn lookup(&self, n: &str) -> Option<DeclId> {
        let found = self.frames.iter().rev().find_map(|f| f.get(n));
        found.or_else(|| self.top.get(n)).copied()
    }

    fn bound(&self, n: &str) -> Bound {
        match self.lookup(n) {
            Some(d) if d != UNRESOLVED => self.scopes.decl(d).bound,
            _ => Bound::default(),
        }
    }

    fn inherit(&mut self, f: &str, names: Frame) {
        self.inherited
            .entry(f.to_string())
            .or_default()
            .extend(names);
    }

    pub(crate) fn block(&mut self, stmts: &[Stmt]) {
        let refs: Vec<&Stmt> = stmts.iter().collect();
        self.scope(&refs, |_| {});
    }

    /// A block scope over `stmts`, whose lexical bindings are in scope
    /// throughout; `rest` runs inside it after them.
    fn scope(&mut self, stmts: &[&Stmt], rest: impl FnOnce(&mut Self)) {
        let mut frame = Frame::new();
        declare_block(self.ast, &mut self.scopes.table, &mut frame, stmts);
        self.frames.push(frame);
        for s in stmts {
            self.stmt(s);
        }
        rest(self);
        self.frames.pop();
    }

    /// A scope binding each name to its declaration.
    fn scoped(&mut self, names: &[(&String, Site, DeclKind, Bound)], f: impl FnOnce(&mut Self)) {
        let mut frame = Frame::new();
        for (n, site, kind, b) in names {
            declare(
                &mut self.scopes.table,
                &mut frame,
                n,
                (site.clone(), kind.clone(), *b),
            );
        }
        self.frames.push(frame);
        f(self);
        self.frames.pop();
    }

    /// The param defaults, read in the params' scope, which has none
    /// of the body's bindings.
    pub(crate) fn defaults(&mut self, params: &[Param]) {
        params
            .iter()
            .filter_map(|p| p.default)
            .for_each(|d| self.expr(d));
    }

    fn sub(&mut self, s: &Stmt) {
        match s {
            Stmt::Block(b) => self.block(b),
            _ => self.block(std::slice::from_ref(s)),
        }
    }

    pub(crate) fn stmt(&mut self, s: &Stmt) {
        let other = |n, site| (n, site, DeclKind::Other, Bound::Other);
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
            Stmt::ForOfSplitIter {
                var_name,
                parent,
                sep,
                body,
            } => {
                self.expr(*parent);
                self.expr(*sep);
                self.scoped(&[other(var_name, Site::Bind(*sep, 2))], |w| w.sub(body));
            }
            Stmt::ForOf {
                var_name,
                var_type_ann,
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
                let heads = [
                    other(src_ident, Site::Bind(*elem_expr, 0)),
                    other(i_ident, Site::Bind(*elem_expr, 1)),
                ];
                self.scoped(&heads, |w| w.expr(*elem_expr));
                // an element of an iterable of fn values is a closure
                // cell, so is the binding it initializes
                let elem = self.bound(src_ident) == Bound::FnElems
                    && (var_type_ann.as_deref())
                        .is_none_or(crate::ast_collect_fn_closure_init::is_fn_slot_ann);
                let b = if elem { Bound::SlotRead } else { Bound::Other };
                let var = (var_name, Site::Bind(*elem_expr, 3), DeclKind::Other, b);
                self.scoped(&[var], |w| w.sub(body));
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
                let site = || Site::Catch(catch_body.as_ptr() as usize);
                let cp: Vec<_> = catch_param.iter().map(|n| other(n, site())).collect();
                self.scoped(&cp, |w| w.block(catch_body));
                if let Some(f) = finally_body {
                    self.block(f);
                }
            }
            Stmt::Block(b) => self.block(b),
            Stmt::Multi(b) => b.iter().for_each(|s| self.stmt(s)),
            Stmt::FnDecl { name, .. } if !self.lifted.contains_key(name.as_str()) => {
                // the top level is under every body already
                let seen = self.frames.iter().flatten().map(|(n, d)| (n.clone(), *d));
                let seen: Frame = seen.collect();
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
            Stmt::FnDecl { .. }
            | Stmt::Return(None)
            | Stmt::Break(_)
            | Stmt::Continue(_)
            | Stmt::TypeDecl { .. }
            | Stmt::AmbientDecl { .. }
            | Stmt::ClassDecl { .. }
            | Stmt::ImportDecl { .. } => {}
        }
    }

    fn expr(&mut self, e: ExprId) {
        match self.ast.get_expr(e) {
            Expr::Ident(n) => {
                let d = self.lookup(n).unwrap_or(UNRESOLVED);
                self.scopes.note(e, d);
            }
            Expr::Call { callee, .. } => {
                if let Expr::Ident(f) = self.ast.get_expr(*callee)
                    && let Some(params) = self.padded.get(f.as_str()).copied()
                {
                    self.defaults(params);
                }
            }
            Expr::Closure { fn_name, captures } => {
                // a capture the defining scope does not resolve stays
                // unresolved in the body, not the top level's
                let caught = captures
                    .iter()
                    .map(|n| (n.clone(), self.lookup(n).unwrap_or(UNRESOLVED)));
                let caught = caught.collect();
                self.inherit(fn_name, caught);
                // a default the closure kept reads names where the closure
                // is written; they need not be among its captures
                let params = self.lifted.get(fn_name.as_str()).copied().unwrap_or(&[]);
                let names: Vec<_> = (params.iter().enumerate())
                    .map(|(i, p)| {
                        let site = Site::Param(fn_name.clone(), i);
                        let kind = DeclKind::Param(fn_name.clone(), i);
                        (&p.name, site, kind, param_bound(p))
                    })
                    .collect();
                self.scoped(&names, |w| w.defaults(params));
            }
            _ => {}
        }
        visit_expr_children(self.ast, e, &mut |c| self.expr(c));
    }
}
