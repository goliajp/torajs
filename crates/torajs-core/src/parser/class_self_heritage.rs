//! `class x extends x {}` — the heritage clause reads the class's own
//! binding while it is still uninitialized (ES §15.7.14 class
//! definition evaluation creates the name binding BEFORE evaluating
//! the heritage), so evaluating the definition throws a
//! ReferenceError at runtime.
//!
//! tr's class machinery is compile-time (hoisted class_index, chain
//! walks, global registration) — a self-referential parent used to
//! spin every parent-chain walk forever (the test262
//! `name-binding/in-extends-expression` tr-timeout). The rewrite
//! happens HERE, at parse time, before any hoisting moves the decl
//! away from its evaluation point: the declaration becomes a plain
//! `throw __new_ReferenceError(...)` statement (the
//! `dflt_param_tdz` factory-call shape), which throws exactly where
//! the class definition would have been evaluated.

use super::Parser;
use crate::ast::type_ann::kw;
use std::collections::HashSet;

use crate::ast::desugar_with::walk::expr_children;
use crate::ast::free_vars_write::unbound_sites;
use crate::ast::{Ast, Expr, ExprId, Stmt, UnaryOp};

/// The parent name when the class extends its own name, else None.
/// A non-Ident heritage cannot spell the bare self-name, so it
/// answers None here (its subexpressions referencing the name are
/// the runtime's problem, same as any other capture).
pub(super) fn self_extends(ast: &crate::ast::Ast, stmt: &Stmt) -> Option<String> {
    if let Stmt::ClassDecl { name, parent, .. } = stmt
        && ast.parent_ident_name(*parent) == Some(name.as_str())
    {
        return Some(name.clone());
    }
    None
}

/// Expression-position twin — a named class expression carries a
/// SYNTH binding name (`__ClassExpr%<id>`) with the user's name
/// parked in `class_expr_display_names`, so the self-reference
/// compares the heritage against the display name.
pub(super) fn expr_self_extends(ast: &crate::ast::Ast, stmt: &Stmt) -> Option<String> {
    if let Stmt::ClassDecl { name, parent, .. } = stmt
        && let Some(p) = ast.parent_ident_name(*parent)
        && (p == name || ast.class_own_display_name(name) == Some(p))
    {
        return Some(p.to_string());
    }
    None
}

impl Parser<'_> {
    /// Statement-position class declaration: a self-extending class
    /// becomes `throw __new_ReferenceError("Cannot access '<name>'
    /// before initialization")` in place.
    pub(super) fn finish_class_decl_stmt(&mut self, stmt: Stmt) -> Stmt {
        match self_extends(&self.ast, &stmt) {
            Some(name) => Stmt::Throw(self.tdz_reference_error(&name)),
            None => {
                self.raise_self_heritage_reads(&stmt);
                stmt
            }
        }
    }

    /// A heritage that reads the class's own name inside a larger
    /// expression (`class K extends mix(K)`, `(f(), K)`): §15.7.14
    /// evaluates it after step 3 has bound the name and before the
    /// class initializes it, so each such read raises in place, after
    /// whatever the heritage evaluates ahead of it. A function in the
    /// heritage reads the name only when called, which may be after the
    /// class exists, so its reads are left to the binding. A write of
    /// the name evaluates its value and then raises: PutValue on the
    /// uninitialized binding (§9.1.1.1.5 step 3). A write from inside
    /// such a function lands on the class scope's immutable binding
    /// once the class exists, and class code is strict: a TypeError
    /// after the value (§9.1.1.1.5 step 5, `raise_heritage_fn_writes`).
    pub(super) fn raise_self_heritage_reads(&mut self, stmt: &Stmt) {
        let Stmt::ClassDecl {
            name,
            parent: Some(p),
            ..
        } = stmt
        else {
            return;
        };
        let own = (self.ast.class_own_display_name(name))
            .unwrap_or(name)
            .to_string();
        let is_own = |ast: &crate::ast::Ast, t: ExprId| matches!(ast.get_expr(t), Expr::Ident(n) if *n == own);
        let mut sites = Vec::new();
        let mut writes = Vec::new();
        let mut fns = Vec::new();
        let mut stack = vec![*p];
        while let Some(e) = stack.pop() {
            match self.ast.get_expr(e) {
                Expr::Ident(n) if *n == own => sites.push(e),
                // `new K()` reads K before its arguments, `K++` reads it
                // before the store
                Expr::New { class_name, .. } if *class_name == own => {
                    sites.push(e);
                    continue;
                }
                Expr::PostIncr { target, .. } if is_own(&self.ast, *target) => {
                    sites.push(e);
                    continue;
                }
                Expr::Assign { target, value } if is_own(&self.ast, *target) => {
                    writes.push((e, *value));
                    stack.push(*value);
                    continue;
                }
                Expr::ArrowFn { .. } => fns.push(e),
                _ => {}
            }
            stack.extend(expr_children(&self.ast, e));
        }
        for e in sites {
            let raise = self.class_expr_self_tdz(&own);
            self.ast.exprs[e.0 as usize] = self.ast.get_expr(raise).clone();
        }
        for (e, value) in writes {
            let right = self.class_expr_self_tdz(&own);
            self.ast.exprs[e.0 as usize] = Expr::Sequence { left: value, right };
        }
        self.raise_heritage_fn_writes(&fns, &own);
    }

    /// Each write of `own` from a function in the heritage
    /// (`heritage_fn_writes`) becomes what it evaluates ahead of
    /// PutValue, then a read of `own`, then the TypeError. The read is
    /// the dead-zone check of §9.1.1.1.5 step 3, which comes before
    /// step 5: called while the heritage is still evaluating, the write
    /// raises a ReferenceError instead. An update already reads `own`
    /// first.
    fn raise_heritage_fn_writes(&mut self, fns: &[ExprId], own: &str) {
        for (e, ahead, is_update) in heritage_fn_writes(&self.ast, fns, own) {
            let left = if is_update {
                self.ast.add_expr(Expr::Unary {
                    op: UnaryOp::Plus,
                    expr: ahead,
                })
            } else {
                let read = self.ast.add_expr(Expr::Ident(own.to_string()));
                self.ast.add_expr(Expr::Sequence {
                    left: ahead,
                    right: read,
                })
            };
            let right = self.readonly_write_error();
            self.ast.exprs[e.0 as usize] = Expr::Sequence { left, right };
        }
    }

    /// An immediately-invoked arrow throwing the TypeError a write to
    /// an immutable binding raises in strict code.
    fn readonly_write_error(&mut self) -> ExprId {
        let msg = self.ast.add_expr(Expr::String(
            "Attempted to assign to readonly property.".into(),
        ));
        let factory = self
            .ast
            .add_expr(Expr::Ident("__new_TypeError".to_string()));
        let err = self.ast.add_expr(Expr::Call {
            callee: factory,
            args: vec![msg],
        });
        let arrow = self.ast.add_expr(Expr::ArrowFn {
            params: vec![],
            return_type: Some(kw::any()),
            body: vec![Stmt::Throw(err)],
        });
        self.ast.add_expr(Expr::Call {
            callee: arrow,
            args: vec![],
        })
    }

    /// Expression-position class (`const C = class x extends x {}`,
    /// same TDZ: the inner name binds in the class environment before
    /// the heritage evaluates): an immediately-invoked throwing arrow,
    /// the `dflt_param_tdz::rewrite_to_throw_iife` shape.
    pub(super) fn class_expr_self_tdz(&mut self, name: &str) -> ExprId {
        let err = self.tdz_reference_error(name);
        let arrow = self.ast.add_expr(Expr::ArrowFn {
            params: vec![],
            return_type: Some(kw::any()),
            body: vec![Stmt::Throw(err)],
        });
        self.ast.add_expr(Expr::Call {
            callee: arrow,
            args: vec![],
        })
    }

    /// `__new_ReferenceError("Cannot access '<name>' before
    /// initialization")` — the injected native-error factory call
    /// (resolves at check time; `inject_builtin_classes` provides it
    /// for every program).
    fn tdz_reference_error(&mut self, name: &str) -> ExprId {
        let msg = self.ast.add_expr(Expr::String(
            format!("Cannot access '{name}' before initialization.").into(),
        ));
        let factory = self
            .ast
            .add_expr(Expr::Ident("__new_ReferenceError".to_string()));
        self.ast.add_expr(Expr::Call {
            callee: factory,
            args: vec![msg],
        })
    }
}

/// The writes of `own` inside the functions written in the heritage
/// that no scope between the write and the heritage binds again, each
/// with what the write evaluates before PutValue raises: an assignment
/// its value, an update (the flag) its target, read and converted
/// (`+own`, §13.4.2.1). Class code is strict, so a block's lexical
/// declarations shadow `own` for that block alone; the scoping is the
/// free-name walk's, which also enters the members of a nested class.
fn heritage_fn_writes(ast: &Ast, fns: &[ExprId], own: &str) -> Vec<(ExprId, ExprId, bool)> {
    let roots: Vec<Stmt> = fns.iter().map(|f| Stmt::Expr(*f)).collect();
    let parts: Vec<&Stmt> = roots.iter().collect();
    let free: HashSet<ExprId> = (unbound_sites(ast, &parts, own))
        .expect("no closure is lifted out of the arena at parse time")
        .into_iter()
        .collect();
    if free.is_empty() {
        return Vec::new();
    }
    let at = |i: usize| ExprId(i as u32);
    (ast.exprs.iter().enumerate())
        .filter_map(|(i, e)| match e {
            Expr::Assign { target, value } if free.contains(target) => Some((at(i), *value, false)),
            Expr::PostIncr { target, .. } if free.contains(target) => Some((at(i), *target, true)),
            _ => None,
        })
        .collect()
}
