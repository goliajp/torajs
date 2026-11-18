//! The edges: every place a value moves into a slot joins the slot's
//! class with the value's, and every place that takes only closure
//! cells marks the classes that reach it. One walk over every body;
//! the edges do not depend on the answer, so nothing iterates.

use super::graph::{Graph, Proj, Slot};
use super::scopes::{Resolved, Target, bodies};
use super::value::{Val, call_or_apply, leaves, named_fn, slot_of, value};
use crate::ast::{Ast, BinOp, Expr, ExprId, Param, Stmt};
use crate::ast_closure_param_tag::push_child_stmts;
use crate::lexer::Span;
use std::collections::{BTreeSet, HashMap, HashSet};

/// A declared function, as its callers see it.
pub(super) struct Decl<'a> {
    pub(super) params: &'a [Param],
    pub(super) ret: Option<&'a str>,
    pub(super) span: Span,
}

impl Decl<'_> {
    /// Lifted closures take their environment first.
    fn env(&self) -> usize {
        usize::from(self.params.first().is_some_and(|p| p.name == "__env"))
    }
}

pub(super) struct Solved<'a> {
    pub(super) g: Graph,
    pub(super) decls: HashMap<&'a str, Decl<'a>>,
    /// initializers two declarations share
    pub(super) shared_inits: usize,
}

/// Where a value moving into a declaration goes.
#[derive(Clone, Copy)]
enum Dest {
    Slot(u32),
    Sink(&'static str),
    Drop,
}

fn is_any_ann(a: &str) -> bool {
    matches!(a.trim(), "any" | "unknown")
}

pub(super) fn solve<'a>(ast: &'a Ast, res: &Resolved) -> Solved<'a> {
    let mut decls: HashMap<&str, Decl> = HashMap::new();
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::FnDecl {
            name,
            params,
            return_type,
            span,
            ..
        } = s
        {
            let ret = return_type.as_deref();
            let span = *span;
            decls.insert(name, Decl { params, ret, span });
        }
        push_child_stmts(s, &mut stack);
    }
    let mut w = Flow {
        ast,
        res,
        g: Graph::default(),
        decls: &decls,
        anns: HashMap::new(),
        f: String::new(),
        named_body: false,
        inits: HashSet::new(),
        shared: 0,
        escaped: BTreeSet::new(),
    };
    w.collect_anns();
    w.seed_decls();
    for (f, body, _) in bodies(ast) {
        w.f = f.to_string();
        w.named_body = !f.is_empty() && !res.lifted.contains_key(f);
        w.body(body);
    }
    let (mut g, shared_inits) = (w.g, w.shared);
    super::escape::settle(&mut g, &decls, res, w.escaped);
    Solved {
        g,
        decls,
        shared_inits,
    }
}

struct Flow<'a, 'r> {
    ast: &'a Ast,
    res: &'r Resolved,
    g: Graph,
    decls: &'r HashMap<&'a str, Decl<'a>>,
    anns: HashMap<Slot, Option<&'a str>>,
    f: String,
    /// the body is a declared function's, not the top level's or a
    /// lifted closure's
    named_body: bool,
    inits: HashSet<ExprId>,
    shared: usize,
    /// functions handed straight to a sink that calls them from elsewhere
    escaped: BTreeSet<String>,
}

impl<'a> Flow<'a, '_> {
    /// The annotation of every let and for-of binding, so an
    /// assignment reads its target's before the declaration is walked.
    fn collect_anns(&mut self) {
        for (f, body, _) in bodies(self.ast) {
            let mut stack: Vec<&'a Stmt> = body.iter().collect();
            while let Some(s) = stack.pop() {
                match s {
                    Stmt::FnDecl { .. } => continue,
                    Stmt::LetDecl {
                        name,
                        type_ann,
                        init,
                        ..
                    } => {
                        let (f, name, init) = (f.to_string(), name.clone(), *init);
                        self.anns
                            .insert(Slot::Let { f, name, init }, type_ann.as_deref());
                    }
                    Stmt::ForOf {
                        var_name,
                        var_type_ann,
                        elem_expr,
                        ..
                    } => {
                        let (f, name, at) = (f.to_string(), var_name.clone(), *elem_expr);
                        self.anns
                            .insert(Slot::Bind { f, name, at }, var_type_ann.as_deref());
                    }
                    _ => {}
                }
                push_child_stmts(s, &mut stack);
            }
        }
    }

    /// Function-typed parameters and returns, unit entries, defaults.
    fn seed_decls(&mut self) {
        let decls = self.decls;
        for (f, d) in decls {
            for (i, p) in d.params.iter().enumerate() {
                let slot = Slot::Param {
                    f: f.to_string(),
                    i,
                };
                if let Some(cls) = super::ann_repr(p.type_ann.as_deref()) {
                    let id = self.g.slot(&slot);
                    self.g.facts(id).fnish = true;
                    if cls {
                        self.g.facts(id).sinks.insert("ann-cls");
                    }
                    if self.ast.units.is_entry(f) {
                        self.g.facts(id).sinks.insert("unit-entry");
                    }
                }
                if let Some(e) = p.default {
                    let dest = self.dest_of(&slot);
                    self.flow_to(e, dest);
                }
            }
            if let Some(cls) = super::ann_repr(d.ret) {
                let id = self.g.slot(&Slot::Ret { f: f.to_string() });
                self.g.facts(id).fnish = true;
                if cls {
                    self.g.facts(id).sinks.insert("ann-cls");
                }
            }
        }
    }

    fn ann_dest(&mut self, ann: Option<&str>, slot: &Slot) -> Dest {
        match ann {
            None => Dest::Slot(self.g.slot(slot)),
            Some(a) if super::ann_repr(Some(a)).is_some() => {
                let id = self.g.slot(slot);
                self.g.facts(id).fnish = true;
                if super::ann_repr(Some(a)) == Some(true) {
                    self.g.facts(id).sinks.insert("ann-cls");
                }
                Dest::Slot(id)
            }
            Some(a) if is_any_ann(a) => Dest::Sink("any"),
            Some(_) => Dest::Drop,
        }
    }

    fn dest_of(&mut self, slot: &Slot) -> Dest {
        let ann = self.ann_of(slot);
        self.ann_dest(ann, slot)
    }

    /// The annotation the declaration of node `id` carries.
    fn slot_ann(&self, id: u32) -> Option<&'a str> {
        let key = self.g.keys.get(id as usize)?.as_ref()?;
        self.ann_of(key)
    }

    fn ann_of(&self, slot: &Slot) -> Option<&'a str> {
        match slot {
            Slot::Let { .. } | Slot::Bind { .. } => self.anns.get(slot).copied().flatten(),
            Slot::Param { f, i } => {
                let d = self.decls.get(f.as_str());
                d.and_then(|d| d.params.get(*i))
                    .and_then(|p| p.type_ann.as_deref())
            }
            Slot::Ret { f } => self.decls.get(f.as_str()).and_then(|d| d.ret),
        }
    }

    /// Where the `i`-th argument of a direct call of `g` goes.
    fn param_dest(&mut self, g: &str, i: usize) -> Dest {
        let Some(d) = self.decls.get(g) else {
            return Dest::Sink("extern-arg");
        };
        let j = i + d.env();
        match d.params.get(j) {
            Some(p) if !p.is_rest => self.dest_of(&Slot::Param {
                f: g.to_string(),
                i: j,
            }),
            _ => Dest::Sink("extern-arg"),
        }
    }

    fn flow_to(&mut self, e: ExprId, dest: Dest) {
        match dest {
            Dest::Slot(id) => self.flow(e, id),
            Dest::Sink(r) => self.sink(e, r),
            Dest::Drop => {}
        }
    }

    fn flow(&mut self, e: ExprId, dest: u32) {
        let mut ls = Vec::new();
        leaves(self.ast, e, &mut ls);
        for l in ls {
            match value(self.ast, self.res, &mut self.g, l) {
                Val::Closure(c) => {
                    let facts = self.g.facts(dest);
                    (facts.cell, facts.fnish) = (true, true);
                    facts.fns.insert(c.clone());
                    self.unify_fn(dest, &c);
                }
                Val::Cell => self.g.facts(dest).cell = true,
                Val::Named(n) => {
                    let facts = self.g.facts(dest);
                    facts.fnish = true;
                    facts.fns.insert(n.clone());
                    self.unify_fn(dest, &n);
                }
                Val::InSlot(s) => match self.slot_ann(s) {
                    // an `any` box carries a callable only as its cell
                    Some(a) if is_any_ann(a) => {
                        self.g.facts(dest).sinks.insert("from-any");
                    }
                    Some(a) if super::ann_repr(Some(a)).is_none() => {}
                    _ => self.g.union(dest, s),
                },
                Val::Unknown => self.g.facts(dest).unknown = true,
                Val::NotFn => {}
            }
        }
    }

    fn sink(&mut self, e: ExprId, reason: &'static str) {
        if let Expr::Spread { expr } = self.ast.get_expr(e) {
            return self.sink(*expr, reason);
        }
        let mut ls = Vec::new();
        leaves(self.ast, e, &mut ls);
        for l in ls {
            match value(self.ast, self.res, &mut self.g, l) {
                Val::InSlot(s) => {
                    self.g.facts(s).sinks.insert(reason);
                }
                Val::Closure(g) | Val::Named(g) if super::escape::ESCAPES.contains(&reason) => {
                    self.escaped.insert(g);
                }
                _ => {}
            }
        }
    }

    /// The function `g` flowing into `dest`: what a call through
    /// `dest` returns and takes is `g`'s.
    fn unify_fn(&mut self, dest: u32, g: &str) {
        let ret = self.g.slot(&Slot::Ret { f: g.to_string() });
        let p = self.g.proj(dest, Proj::Ret);
        self.g.union(p, ret);
        let Some(d) = self.decls.get(g) else {
            return;
        };
        let env = d.env();
        for (j, param) in d.params.iter().enumerate().skip(env) {
            if param.is_rest {
                break;
            }
            let own = self.g.slot(&Slot::Param {
                f: g.to_string(),
                i: j,
            });
            let p = self.g.proj(dest, Proj::Param(j - env));
            self.g.union(p, own);
        }
    }

    fn body(&mut self, body: &'a [Stmt]) {
        let mut stack: Vec<&'a Stmt> = body.iter().collect();
        while let Some(s) = stack.pop() {
            if matches!(s, Stmt::FnDecl { .. }) {
                continue;
            }
            self.stmt(s);
            push_child_stmts(s, &mut stack);
        }
    }

    fn stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::LetDecl {
                name,
                type_ann,
                init,
                mutable,
                ..
            } => {
                if !self.inits.insert(*init) {
                    self.shared += 1;
                    super::emit(&["shared-init", &self.f, name, &init.0.to_string()]);
                }
                let (f, name) = (self.f.clone(), name.clone());
                let slot = Slot::Let {
                    f,
                    name,
                    init: *init,
                };
                let dest = self.ann_dest(type_ann.as_deref(), &slot);
                if *mutable
                    && let Dest::Slot(id) = dest
                    && super::ann_repr(type_ann.as_deref()).is_some()
                {
                    self.g.facts(id).sinks.insert("mutable-ann");
                }
                self.flow_to(*init, dest);
            }
            Stmt::Return(Some(e)) if !self.f.is_empty() => {
                let dest = self.dest_of(&Slot::Ret { f: self.f.clone() });
                self.flow_to(*e, dest);
            }
            Stmt::Throw(e) => self.sink(*e, "throw"),
            Stmt::Yield(e) | Stmt::YieldInto { value: e, .. } => self.sink(*e, "yield"),
            Stmt::ForOf {
                var_name,
                elem_expr,
                ..
            } => {
                let (f, name, at) = (self.f.clone(), var_name.clone(), *elem_expr);
                let dest = self.dest_of(&Slot::Bind { f, name, at });
                self.flow_to(*elem_expr, dest);
            }
            _ => {}
        }
        for e in own_exprs(s) {
            self.expr(e);
        }
    }

    fn expr(&mut self, e: ExprId) {
        match self.ast.get_expr(e) {
            Expr::Ident(_) => {
                if self.named_body
                    && let Some(Target::Slot(s @ Slot::Let { f, .. })) = self.res.targets.get(&e)
                    && f.is_empty()
                {
                    let id = self.g.slot(s);
                    self.g.facts(id).sinks.insert("global-read");
                }
            }
            Expr::Call { callee, args } | Expr::OptCall { callee, args } => {
                self.call(*callee, args)
            }
            Expr::New { args, .. } | Expr::NewDynamic { args, .. } | Expr::Super { args } => {
                args.iter().for_each(|a| self.sink(*a, "extern-arg"))
            }
            Expr::Assign { target, value } => self.assign(*target, *value),
            Expr::Array(xs) => xs.iter().for_each(|x| self.sink(*x, "heap")),
            Expr::ObjectLit { fields } => fields.iter().for_each(|(_, v)| self.sink(*v, "heap")),
            Expr::BinOp {
                op: BinOp::Eq | BinOp::Neq | BinOp::LooseEq | BinOp::LooseNeq,
                left,
                right,
            } => {
                self.sink(*left, "eq");
                self.sink(*right, "eq");
            }
            _ => {}
        }
        let mut kids = Vec::new();
        crate::ast::desugar_async_sm_walk::visit_expr_children(self.ast, e, &mut |c| kids.push(c));
        kids.into_iter().for_each(|c| self.expr(c));
    }

    fn assign(&mut self, target: ExprId, value: ExprId) {
        match self.ast.get_expr(target) {
            Expr::Ident(_) => {
                if let Some(Target::Slot(s)) = self.res.targets.get(&target) {
                    let dest = self.dest_of(&s.clone());
                    self.flow_to(value, dest);
                }
            }
            Expr::Member { .. } | Expr::Index { .. } => self.sink(value, "heap"),
            _ => {}
        }
    }

    fn call(&mut self, callee: ExprId, args: &[ExprId]) {
        if let Some(g) = named_fn(self.ast, self.res, callee) {
            for (i, a) in args.iter().enumerate() {
                let dest = match self.ast.get_expr(*a) {
                    Expr::Spread { .. } => Dest::Sink("extern-arg"),
                    _ => self.param_dest(g, i),
                };
                self.flow_to(*a, dest);
            }
            return;
        }
        if let Some((g, true)) = call_or_apply(self.ast, self.res, callee) {
            for (i, a) in args.iter().enumerate().skip(1) {
                let dest = self.param_dest(g, i - 1);
                self.flow_to(*a, dest);
            }
            return;
        }
        let through = match self.ast.get_expr(callee) {
            Expr::Ident(_) => slot_of(&mut self.g, self.res.targets.get(&callee)),
            Expr::Call { .. } | Expr::OptCall { .. } => {
                match value(self.ast, self.res, &mut self.g, callee) {
                    Val::InSlot(s) => Some(s),
                    _ => None,
                }
            }
            _ => None,
        };
        let member = matches!(
            self.ast.get_expr(callee),
            Expr::Member { .. } | Expr::OptChain { .. }
        );
        for (i, a) in args.iter().enumerate() {
            match (through, self.ast.get_expr(*a)) {
                (Some(s), e) if !matches!(e, Expr::Spread { .. }) => {
                    let p = self.g.proj(s, Proj::Param(i));
                    self.flow(*a, p);
                }
                _ if member => self.sink(*a, "member-arg"),
                _ => self.sink(*a, "extern-arg"),
            }
        }
    }
}

/// The expressions a statement evaluates itself, not through a nested
/// statement.
fn own_exprs(s: &Stmt) -> Vec<ExprId> {
    match s {
        Stmt::Expr(e) | Stmt::Throw(e) | Stmt::Yield(e) | Stmt::Return(Some(e)) => vec![*e],
        Stmt::LetDecl { init, .. } | Stmt::UsingDecl { init, .. } => vec![*init],
        Stmt::YieldInto { value, .. } => vec![*value],
        Stmt::If { cond, .. } | Stmt::While { cond, .. } | Stmt::DoWhile { cond, .. } => {
            vec![*cond]
        }
        Stmt::Switch {
            scrutinee, cases, ..
        } => std::iter::once(*scrutinee)
            .chain(cases.iter().map(|c| c.value))
            .collect(),
        Stmt::For { cond, step, .. } => cond.iter().chain(step.iter()).copied().collect(),
        Stmt::ForOfSplitIter { parent, sep, .. } => vec![*parent, *sep],
        Stmt::ForOf {
            elem_expr,
            forin_obj,
            ..
        } => std::iter::once(*elem_expr).chain(*forin_obj).collect(),
        Stmt::ExportDecl {
            default_expr: Some(e),
            ..
        } => vec![*e],
        _ => Vec::new(),
    }
}
