//! Which declaration each `x = [...]` store reaches. Every body is
//! walked block by block, and a name resolves to the innermost
//! declaration in scope (§9.1.2.1), so a store into one of two
//! same-named bindings reaches only that one. A lifted closure reaches
//! a captured name through the declaration each of its construction
//! sites resolves the name to.

use std::collections::{HashMap, HashSet};

use crate::ast::desugar_async_sm_walk::visit_expr_children;
use crate::ast::{Ast, Expr, ExprId, Param, StaticInit, Stmt};

/// What a name in scope is bound to.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Slot {
    /// An unannotated mutable `let` / `var`, by its initializer.
    Open(ExprId),
    /// A name the lifted closure (first) captures (second).
    Captured(String, String),
    /// Any other binding, or none: a store to it widens nothing.
    Fixed,
}

/// What a store into a name hands it.
#[derive(Clone, Copy)]
pub(super) enum Stored<'a> {
    /// A non-empty array literal, by its elements.
    Literal(&'a [ExprId]),
    /// Any other value.
    Other(ExprId),
}

struct Walk<'a> {
    ast: &'a Ast,
    /// The captured names of each lifted closure.
    closures: HashMap<&'a str, &'a [String]>,
    frames: Vec<HashMap<String, Slot>>,
    /// The frame each enclosing function's `var`s live in.
    var_frames: Vec<usize>,
    stores: Vec<(Slot, Stored<'a>)>,
    /// What each construction site of a lifted closure resolves a
    /// captured name to.
    caps: HashMap<(String, String), Vec<Slot>>,
}

/// Every store into an unannotated mutable `let` / `var`, by that
/// declaration's initializer; empty when no store hands a name a
/// non-empty array literal.
pub(super) fn stores(ast: &Ast) -> HashMap<ExprId, Vec<Stored<'_>>> {
    let mut closures = HashMap::new();
    let mut any_store = false;
    for e in &ast.exprs {
        match e {
            Expr::Closure { fn_name, captures } => {
                closures.insert(fn_name.as_str(), captures.as_slice());
            }
            Expr::Assign { target, value } => {
                any_store |= matches!(ast.get_expr(*target), Expr::Ident(_))
                    && matches!(ast.get_expr(*value), Expr::Array(v) if !v.is_empty());
            }
            _ => {}
        }
    }
    if !any_store {
        return HashMap::new();
    }
    let mut w = Walk {
        ast,
        closures,
        frames: Vec::new(),
        var_frames: Vec::new(),
        stores: Vec::new(),
        caps: HashMap::new(),
    };
    w.function(None, &[], ast.stmts.iter().collect());
    let mut out: HashMap<ExprId, Vec<Stored>> = HashMap::new();
    for (slot, stored) in &w.stores {
        for init in w.reach(slot) {
            out.entry(init).or_default().push(*stored);
        }
    }
    out
}

impl<'a> Walk<'a> {
    /// The declarations `slot` stands for, through every construction
    /// site of the closures it is captured by.
    fn reach(&self, slot: &Slot) -> HashSet<ExprId> {
        let (mut out, mut seen) = (HashSet::new(), HashSet::new());
        let mut stack = vec![slot];
        while let Some(s) = stack.pop() {
            match s {
                Slot::Open(init) => {
                    out.insert(*init);
                }
                Slot::Captured(f, n) if seen.insert((f, n)) => {
                    let sites = self.caps.get(&(f.clone(), n.clone()));
                    stack.extend(sites.into_iter().flatten());
                }
                _ => {}
            }
        }
        out
    }

    fn resolve(&self, n: &str) -> Slot {
        (self.frames.iter().rev().find_map(|f| f.get(n)))
            .cloned()
            .unwrap_or(Slot::Fixed)
    }

    /// One function body: a lifted closure's captured names first, then
    /// its parameters and `var`s, then its blocks.
    fn function(&mut self, name: Option<&str>, params: &[Param], body: Vec<&'a Stmt>) {
        let base = self.frames.len();
        if let Some((f, caps)) = name.and_then(|n| Some((n, *self.closures.get(n)?))) {
            let slot = |c: &String| Slot::Captured(f.to_string(), c.clone());
            self.frames
                .push(caps.iter().map(|c| (c.clone(), slot(c))).collect());
        }
        // a named function expression's own name is immutable inside it
        // and shadows any outer binding of that name (§15.2.5)
        if let Some(own) = name.and_then(|n| self.ast.closure_self_names.get(n)) {
            self.frames
                .push(HashMap::from([(own.clone(), Slot::Fixed)]));
        }
        let params = params.iter().map(|p| (p.name.clone(), Slot::Fixed));
        self.frames.push(params.collect());
        self.var_frames.push(self.frames.len() - 1);
        self.block(body);
        self.var_frames.pop();
        self.frames.truncate(base);
    }

    fn block(&mut self, stmts: Vec<&'a Stmt>) {
        self.frames.push(HashMap::new());
        self.predeclare(&stmts);
        for s in stmts {
            self.stmt(s);
        }
        self.frames.pop();
    }

    /// The bindings of one block exist from its start (§14.2.2); a
    /// `var` lives in its function's frame, and one declared twice is
    /// one binding.
    fn predeclare(&mut self, stmts: &[&'a Stmt]) {
        for s in stmts {
            let (name, slot, at) = match s {
                Stmt::LetDecl {
                    name,
                    type_ann,
                    init,
                    is_var,
                    mutable,
                } => {
                    let open = *mutable && type_ann.is_none();
                    let slot = if open { Slot::Open(*init) } else { Slot::Fixed };
                    let at = match is_var {
                        true => *self.var_frames.last().unwrap_or(&0),
                        false => self.frames.len() - 1,
                    };
                    (name, slot, at)
                }
                Stmt::UsingDecl { name, .. }
                | Stmt::FnDecl { name, .. }
                | Stmt::ClassDecl { name, .. } => (name, Slot::Fixed, self.frames.len() - 1),
                Stmt::Multi(v) => {
                    self.predeclare(&v.iter().collect::<Vec<_>>());
                    continue;
                }
                Stmt::ExportDecl { inner: Some(i), .. } => {
                    self.predeclare(&[&**i]);
                    continue;
                }
                _ => continue,
            };
            self.frames[at].entry(name.clone()).or_insert(slot);
        }
    }

    /// A frame of its own holding the loop or catch binding `n`, around `body`.
    fn bound(&mut self, n: &str, body: Vec<&'a Stmt>) {
        self.frames
            .push(HashMap::from([(n.to_string(), Slot::Fixed)]));
        self.block(body);
        self.frames.pop();
    }

    fn stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::LetDecl { init: e, .. }
            | Stmt::UsingDecl { init: e, .. }
            | Stmt::Expr(e)
            | Stmt::Throw(e)
            | Stmt::Yield(e)
            | Stmt::Return(Some(e))
            | Stmt::YieldInto { value: e, .. } => self.exprs(*e),
            Stmt::Labeled { body, .. } => self.stmt(body),
            Stmt::Block(v) => self.block(v.iter().collect()),
            Stmt::Multi(v) => v.iter().for_each(|st| self.stmt(st)),
            Stmt::ExportDecl {
                inner,
                default_expr,
                ..
            } => {
                inner.iter().for_each(|i| self.stmt(i));
                default_expr.iter().for_each(|e| self.exprs(*e));
            }
            Stmt::FnDecl {
                name, params, body, ..
            } => self.function(Some(name), params, body.iter().collect()),
            Stmt::ClassDecl { .. } => self.class(s),
            _ => self.compound(s),
        }
    }

    fn class(&mut self, s: &'a Stmt) {
        let Stmt::ClassDecl {
            ctor,
            methods,
            static_methods,
            static_init,
            ..
        } = s
        else {
            return;
        };
        if let Some(c) = ctor {
            self.function(None, &c.params, c.body.iter().collect());
        }
        for m in methods.iter().chain(static_methods) {
            self.function(None, &m.params, m.body.iter().collect());
        }
        for si in static_init {
            match si {
                StaticInit::Block(b) => self.function(None, &[], b.iter().collect()),
                StaticInit::Field(f) => self.exprs(f.init),
            }
        }
    }

    /// The branches, each arm a block of its own.
    fn compound(&mut self, s: &'a Stmt) {
        match s {
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.exprs(*cond);
                self.block(vec![then_branch]);
                if let Some(e) = else_branch {
                    self.block(vec![e]);
                }
            }
            Stmt::Switch {
                scrutinee,
                cases,
                default,
                ..
            } => {
                self.exprs(*scrutinee);
                cases.iter().for_each(|c| self.exprs(c.value));
                let arms = (cases.iter().flat_map(|c| &c.body)).chain(default.iter().flatten());
                self.block(arms.collect());
            }
            Stmt::Try {
                body,
                catch_param,
                catch_body,
                finally_body,
                ..
            } => {
                self.block(body.iter().collect());
                match catch_param {
                    Some(p) => self.bound(p, catch_body.iter().collect()),
                    None => self.block(catch_body.iter().collect()),
                }
                if let Some(f) = finally_body {
                    self.block(f.iter().collect());
                }
            }
            _ => self.loops(s),
        }
    }

    /// The loops, each binding and body a block of its own.
    fn loops(&mut self, s: &'a Stmt) {
        match s {
            Stmt::While { cond, body } | Stmt::DoWhile { cond, body } => {
                self.exprs(*cond);
                self.block(vec![body]);
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                self.frames.push(HashMap::new());
                if let Some(i) = init {
                    self.predeclare(&[i]);
                    self.stmt(i);
                }
                cond.iter().chain(step).for_each(|e| self.exprs(*e));
                self.block(vec![body]);
                self.frames.pop();
            }
            Stmt::ForOfSplitIter {
                var_name,
                parent,
                sep,
                body,
            } => {
                self.exprs(*parent);
                self.exprs(*sep);
                self.bound(var_name, vec![body]);
            }
            Stmt::ForOf {
                var_name,
                elem_expr,
                forin_obj,
                body,
                ..
            } => {
                std::iter::once(elem_expr)
                    .chain(forin_obj)
                    .for_each(|e| self.exprs(*e));
                self.bound(var_name, vec![body]);
            }
            _ => {}
        }
    }

    /// The stores, closure constructions and function expressions under `root`.
    fn exprs(&mut self, root: ExprId) {
        let ast = self.ast;
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            match ast.get_expr(e) {
                Expr::Assign { target, value } => {
                    if let Expr::Ident(n) = ast.get_expr(*target) {
                        let stored = match ast.get_expr(*value) {
                            Expr::Array(elems) if !elems.is_empty() => Stored::Literal(elems),
                            _ => Stored::Other(*value),
                        };
                        self.stores.push((self.resolve(n), stored));
                    }
                }
                Expr::Closure { fn_name, captures } => {
                    for n in captures {
                        let at = self.resolve(n);
                        let key = (fn_name.clone(), n.clone());
                        self.caps.entry(key).or_default().push(at);
                    }
                }
                Expr::ArrowFn { params, body, .. } => {
                    let own = ast.fn_expr_self_names.get(&e);
                    let own = own.map(|n| HashMap::from([(n.clone(), Slot::Fixed)]));
                    self.frames.extend(own.clone());
                    self.function(None, params, body.iter().collect());
                    self.frames
                        .truncate(self.frames.len() - usize::from(own.is_some()));
                }
                _ => {}
            }
            visit_expr_children(ast, e, &mut |c| stack.push(c));
        }
    }
}
