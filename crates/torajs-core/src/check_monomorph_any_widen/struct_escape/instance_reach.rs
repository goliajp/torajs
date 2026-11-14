//! Which classes may have an instance reach an `any` value.
//!
//! A call off an `any` value (`o.m()`) runs a class's method with
//! the arguments as passed only when `o` holds one of its instances,
//! so [`super::class_lossy`] mints the twin of a class whose instances
//! never reach `any` for no such call. A value reaches `any` through a
//! conversion: a binding, parameter, return, field or element of
//! another type, an argument, a spread, a throw, a yield. The checker
//! types every expression, so an instance stays out of `any` when every
//! expression whose type may hold one sits where the value lands in a
//! slot whose type holds it too:
//! - a statement of its own, a condition, a `switch` operand, an
//!   operand of an operator that does not answer it (of `instanceof`,
//!   against a class or builtin no `@@hasInstance` handler answers
//!   for);
//! - the object of a member read or write (not `__proto__`,
//!   `constructor` or `prototype`, nor a read by a computed key that
//!   may spell one), or of a call to a method its
//!   class or an ancestor declares, which runs with it as `this`;
//! - the receiver argument of a direct `__cm_` call taking its class;
//! - a binding's initializer or an assignment, when every reference
//!   to that name in the scope (and in the closures capturing it) has
//!   a type holding it; a `return`, against the declared return type;
//! - an element, field, branch or cast whose own type holds it.
//!
//! Everything else counts as reaching `any`, a node the walk does not
//! meet included, and so do: a read or call result typed `any` off a
//! value holding it, a `__this` whose references do not hold its class,
//! a class object (or one of its static members) read as a value
//! (`new K()` through `any`; ast `StaticReach`, and a read of its
//! `__class_` / `__proto_` cell outside the class prologue),
//! `new.target`, `eval`.
//! An instance's own fields, method signatures and `extends` chain go
//! with it ([`classes`]).

use std::collections::{HashMap, HashSet};

use crate::ast::{Ast, Expr, ExprId, Stmt, is_class_prologue};
use crate::check::{Checker, Type};
use classes::{Bits, Classes};
use walk::Walk;

mod classes;
mod sites;
mod walk;

/// The classes whose instances may reach `any`.
pub(super) struct InstanceReach {
    /// the classes no instance of which reaches `any`
    kept: HashSet<String>,
}

impl InstanceReach {
    pub(super) fn new(
        c: &Checker,
        ast: &Ast,
        pending: &[Stmt],
        retargets: &HashMap<ExprId, String>,
    ) -> Self {
        let k = Classes::new(c, ast);
        let w = Walk::run(ast, pending);
        let reach = ast.static_reach_now(|i| {
            w.pos[i] == Pos::Unseen || is_class_prologue(ast, w.fns[w.owner[i] as usize])
        });
        let mut out = if w.new_target { k.all() } else { k.none() };
        for i in 0..k.names.len() {
            if reach.object_or_member_read(k.names[i]) {
                out.set(i);
                // and what its static methods hand back or take
                let prefix = format!("__sm_{}__", k.names[i]);
                for (g, t) in &c.globals {
                    if g.starts_with(&prefix) {
                        k.mention(t, &mut out);
                    }
                }
            }
        }
        // a class object or prototype read by its cell, other than by
        // the class prologue and the class's own outer binding
        for (i, e) in ast.exprs.iter().enumerate() {
            let Expr::Ident(n) = e else { continue };
            let cls = (n.strip_prefix("__class_")).or_else(|| n.strip_prefix("__proto_"));
            let Some(&j) = cls.and_then(|c| k.index.get(c)) else {
                continue;
            };
            let own = match w.pos[i] {
                Pos::Bind(b) => Some(w.binds[b as usize].1) == cls,
                _ => false,
            };
            if !own && !is_class_prologue(ast, w.fns[w.owner[i] as usize]) {
                out.set(j);
            }
        }
        let mut ev = Eval {
            c,
            ast,
            w: &w,
            k,
            out,
            retargets,
            handlers: None,
        };
        ev.run();
        let out = ev.k.close(&ev.out);
        let kept = (0..ev.k.names.len())
            .filter(|&i| !out.get(i))
            .map(|i| ev.k.names[i].to_string())
            .collect();
        InstanceReach { kept }
    }

    /// May an instance of `class` reach an `any` value?
    pub(super) fn may_reach_any(&self, class: &str) -> bool {
        !self.kept.contains(class)
    }
}

struct Eval<'a> {
    c: &'a Checker,
    ast: &'a Ast,
    w: &'a Walk<'a>,
    k: Classes<'a>,
    out: Bits,
    retargets: &'a HashMap<ExprId, String>,
    /// may some value carry an `@@hasInstance` handler, once asked
    handlers: Option<bool>,
}

impl Eval<'_> {
    fn ty(&self, e: ExprId) -> Option<&Type> {
        self.c.expr_types.get(&e)
    }

    /// The classes a value of type `t` may hold, closed.
    fn deep(&mut self, t: &Type) -> Bits {
        let mut b = self.k.none();
        self.k.mention(t, &mut b);
        if b.is_empty() {
            return b;
        }
        self.k.close(&b)
    }

    /// [`Self::deep`] of node `e`'s type; a struct-typed value other
    /// than a literal may be an instance of a class of that struct.
    fn deep_of(&mut self, e: ExprId) -> Bits {
        let c = self.c;
        let Some(t) = c.expr_types.get(&e) else {
            return self.k.none();
        };
        let mut b = self.k.none();
        self.k.mention(t, &mut b);
        if !matches!(self.ast.get_expr(e), Expr::ObjectLit { .. }) {
            self.k.struct_owners(c, t, &mut b);
        }
        if b.is_empty() {
            return b;
        }
        self.k.close(&b)
    }

    fn run(&mut self) {
        let refs = self.refs();
        let binds: Vec<bool> = (0..self.w.binds.len())
            .map(|i| self.bind_holds(i, &refs))
            .collect();
        self.receivers(&refs);
        let (c, w) = (self.c, self.w);
        let typed: Vec<ExprId> = c.expr_types.keys().copied().collect();
        for e in typed {
            if e.0 as usize >= w.pos.len() {
                continue;
            }
            self.results(e);
            let d = self.deep_of(e);
            if d.is_empty() {
                continue;
            }
            let held = match w.pos[e.0 as usize] {
                Pos::Unseen | Pos::Unsafe => false,
                Pos::Safe => true,
                Pos::Cover(o) => d.within(&self.deep_of(o)),
                Pos::Ret(f) => match c.globals.get(w.fns[f as usize]) {
                    Some(Type::Function(_, r)) if f != 0 => d.within(&self.deep(r)),
                    _ => false,
                },
                Pos::Recv(call) => self.recv_holds(call, &d),
                Pos::Obj(m) => self.obj_holds(m),
                Pos::Bind(i) => binds[i as usize],
                Pos::Tested(t) => self.tested_holds(t),
            };
            if !held {
                self.out.union(&d);
            }
        }
    }

    /// Per (scope, name), and per name across scopes, the classes every
    /// reference's type holds.
    fn refs(&mut self) -> Refs {
        let (ast, w) = (self.ast, self.w);
        let mut r = Refs::default();
        for (i, e) in ast.exprs.iter().enumerate() {
            let Expr::Ident(n) = e else { continue };
            if w.pos[i] == Pos::Unseen {
                continue;
            }
            let d = self.deep_of(ExprId(i as u32));
            match r.scoped.get_mut(&(w.owner[i], n.clone())) {
                Some(s) => s.meet(&d),
                None => drop(r.scoped.insert((w.owner[i], n.clone()), d.clone())),
            }
            match r.global.get_mut(n) {
                Some(s) => s.meet(&d),
                None => drop(r.global.insert(n.clone(), d)),
            }
        }
        r
    }

    /// Does every reference to the name bound at `binds[i]` hold what it is bound to?
    fn bind_holds(&mut self, i: usize, refs: &Refs) -> bool {
        let w = self.w;
        let (f, name, value) = w.binds[i];
        let d = self.deep_of(value);
        if d.is_empty() {
            return true;
        }
        if f == walk::GLOBAL {
            return refs.global.get(name).is_none_or(|r| d.within(r));
        }
        let mut scopes = std::iter::once(f).chain(w.capturers(name));
        scopes.all(|g| (refs.scoped.get(&(g, name.to_string()))).is_none_or(|r| d.within(r)))
    }

    /// A method's `__this` whose references do not hold its class lets
    /// the receiver out.
    fn receivers(&mut self, refs: &Refs) {
        let w = self.w;
        for (f, name) in w.fns.iter().enumerate() {
            let Some(rest) = name.strip_prefix("__cm_") else {
                continue;
            };
            for (at, _) in rest.match_indices("__") {
                let Some(&i) = self.k.index.get(&rest[..at]) else {
                    continue;
                };
                let mut d = self.k.none();
                d.set(i);
                let d = self.k.close(&d);
                let mut scopes = std::iter::once(f as u32).chain(w.capturers("__this"));
                let holds = scopes.all(|g| {
                    let r = refs.scoped.get(&(g, "__this".to_string()));
                    r.is_none_or(|r| d.within(r))
                });
                if !holds {
                    self.out.union(&d);
                }
            }
        }
    }
}

/// Where a node's value lands.
#[derive(Clone, Copy, PartialEq)]
enum Pos {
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
    /// the operand `instanceof` node `.0` tests, handed to the target's
    /// `[Symbol.hasInstance]` if it has one
    Tested(ExprId),
}

#[derive(Default)]
struct Refs {
    scoped: HashMap<(u32, String), Bits>,
    global: HashMap<String, Bits>,
}
