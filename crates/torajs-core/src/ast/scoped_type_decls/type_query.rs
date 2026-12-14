//! Type queries (TS §3.8.10): `typeof x` in a type position is the type
//! of the value binding `x` visible there. The parser spells the query
//! as `__typeof(x)`; this module replaces each one with the annotation
//! the binding carries, during the same scope walk that resolves
//! nested type declarations, so every reader downstream sees an
//! ordinary annotation.
//!
//! What a binding answers:
//! - an annotated `let` / `const` / parameter / `for-of` variable: its
//!   annotation;
//! - an unannotated one: the annotation its initializer statically
//!   infers to (the same sniff unannotated function returns use);
//! - a function declaration or arrow initializer: its signature, the
//!   return read off the declaration or inferred from the body;
//! - a class: the class value, which every binding holding a class
//!   (`const K = C`) already types as `any` — there is no constructor
//!   type to name. `InstanceType<typeof C>` is the instance type `C`.
//!
//! A binding's annotation means what it means where the binding is
//! declared, so each scope's bindings are settled against that scope
//! (its type names, its queries) before a query anywhere reads them.
//!
//! A query the walk cannot answer (a name with nothing to infer from, a
//! generic function, a qualified name `a.b`, a name declared nowhere in
//! scope) reads `any`, except as the whole annotation of a declaration
//! with an initializer, which then keeps the initializer's own type.
//!
//! Tracking bindings costs a map per scope, so the walk first runs
//! without it and only notes whether any annotation holds a query; the
//! resolving walk runs only for a program that has one.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use collect::{Collect, Kind};

use super::stream_names::StreamTypeNames;
use crate::ast::scalar_alias_spell::inline_ann;
use crate::ast::type_ann::kw;
use crate::ast::{Expr, Param, Stmt};

/// The marker the parser spells a type query with, closed by `)`.
pub(crate) const TYPE_QUERY: &str = "__typeof(";

#[derive(Clone)]
enum Value {
    /// a class declaration, by the name its instance type is spelled
    Class(String),
    Ann(String),
    /// declared, with nothing to infer a type from; shadows outer names
    Opaque,
}

struct Frame {
    vars: HashMap<String, Value>,
    parent: Option<Rc<Frame>>,
}

/// The value bindings visible at a point, when the walk tracks them.
#[derive(Clone, Default)]
pub(super) struct Values {
    frame: Option<Rc<Frame>>,
    tracking: bool,
    seen: Rc<Seen>,
}

/// What one walk has met, shared by every scope of it.
#[derive(Default)]
struct Seen {
    query: Cell<bool>,
    streams: Cell<StreamTypeNames>,
}

impl Values {
    pub(super) fn tracking() -> Values {
        Values {
            tracking: true,
            ..Values::default()
        }
    }

    pub(super) fn is_tracking(&self) -> bool {
        self.tracking
    }

    /// Whether the untracked walk met a query.
    pub(super) fn seen(&self) -> bool {
        self.seen.query.get()
    }

    /// The stream class names the walk's annotations have spelled.
    pub(super) fn streams(&self) -> StreamTypeNames {
        self.seen.streams.get()
    }

    pub(super) fn note_streams(&self, names: StreamTypeNames) {
        if names.any() {
            let s = &self.seen.streams;
            s.set(s.get().with(names));
        }
    }

    fn push(&self, vars: HashMap<String, Value>) -> Values {
        if vars.is_empty() {
            return self.clone();
        }
        Values {
            frame: Some(Rc::new(Frame {
                vars,
                parent: self.frame.clone(),
            })),
            ..self.clone()
        }
    }

    /// The bindings the statement lists of one scope declare, whose
    /// type names `names` spells.
    pub(super) fn declare<'s>(
        &self,
        exprs: &[Expr],
        async_fns: &HashSet<String>,
        lists: impl Iterator<Item = &'s [Stmt]>,
        names: &HashMap<String, String>,
    ) -> Values {
        if !self.tracking {
            return self.clone();
        }
        let mut c = Collect::new(exprs, async_fns, Kind::All);
        for list in lists {
            c.list(list);
        }
        self.settle(c, names)
    }

    /// The bindings of a function body a return annotation sees: its
    /// lexical ones, not its `var`s.
    pub(super) fn declare_lexical(
        &self,
        exprs: &[Expr],
        async_fns: &HashSet<String>,
        body: &[Stmt],
        names: &HashMap<String, String>,
    ) -> Values {
        self.lexical(Collect::new(exprs, async_fns, Kind::Lexical), body, names)
    }

    fn lexical<'s>(
        &self,
        mut c: Collect<'s>,
        body: &'s [Stmt],
        names: &HashMap<String, String>,
    ) -> Values {
        if !self.tracking {
            return self.clone();
        }
        c.list(body);
        self.settle(c, names)
    }

    /// What a function's parameter annotations see: its parameters,
    /// spelled with the signature's type names, and the function and
    /// class declarations of its body, spelled with the body's.
    pub(super) fn params(
        &self,
        exprs: &[Expr],
        async_fns: &HashSet<String>,
        lists: (&[Param], &[Stmt]),
        names: (&HashMap<String, String>, &HashMap<String, String>),
    ) -> Values {
        self.callable(Collect::new(exprs, async_fns, Kind::Callable), lists, names)
    }

    fn callable<'s>(
        &self,
        mut c: Collect<'s>,
        (params, body): (&[Param], &'s [Stmt]),
        (sig_names, body_names): (&HashMap<String, String>, &HashMap<String, String>),
    ) -> Values {
        if !self.tracking {
            return self.clone();
        }
        for p in params {
            let a = param_ann(p);
            let a = inline_ann(&a, sig_names).unwrap_or(a);
            c.vars.insert(p.name.clone(), Value::Ann(a));
            c.spelled.insert(p.name.clone());
        }
        c.list(body);
        self.settle(c, body_names)
    }

    /// One binding outside a statement list (a `for-of` variable, a
    /// catch parameter), its annotation already resolved.
    pub(super) fn single(&self, name: &str, ann: Option<&String>) -> Values {
        if !self.tracking {
            return self.clone();
        }
        let v = ann.map_or(Value::Opaque, |a| Value::Ann(a.clone()));
        self.push(HashMap::from([(name.to_string(), v)]))
    }

    /// The frame of one scope's bindings, each annotation spelled with
    /// the scope's type names and its queries answered in the scope, so
    /// a reader in a deeper scope never re-reads them there.
    fn settle(&self, mut c: Collect<'_>, names: &HashMap<String, String>) -> Values {
        let spell = |a: &mut String| {
            if let Some(i) = inline_ann(a, names) {
                *a = i;
            }
        };
        let mut vars = std::mem::take(&mut c.vars);
        for (n, v) in vars.iter_mut() {
            match v {
                Value::Ann(a) if !c.spelled.contains(n) => spell(a),
                Value::Class(a) => spell(a),
                _ => {}
            }
        }
        let (raw, sigs) = self.raw_frame(&c, &vars, names);
        for (name, v) in vars.iter_mut() {
            let Value::Ann(a) = v else { continue };
            let mut ok = true;
            let r = raw.rewrite(a, 0, &mut ok);
            *v = match (c.fallback.get(name), sigs.get(name)) {
                (None, Some(s)) => Value::Ann(s.clone()),
                (Some(None), _) if !ok => Value::Opaque,
                (Some(Some(_)), Some(s)) if !ok => Value::Ann(s.clone()),
                (Some(Some(f)), _) if !ok => {
                    let mut f = f.clone();
                    spell(&mut f);
                    Value::Ann(raw.rewrite(&f, 0, &mut ok))
                }
                _ => Value::Ann(r),
            };
        }
        self.push(vars)
    }

    /// Replace every query in `ann`. False when a query found nothing
    /// to answer with and read `any`.
    pub(super) fn resolve(&self, ann: &mut String) -> bool {
        if !ann.contains(TYPE_QUERY) {
            return true;
        }
        if !self.tracking {
            self.seen.query.set(true);
            return true;
        }
        let mut ok = true;
        *ann = self.rewrite(ann, 0, &mut ok);
        ok
    }
}

/// Whether an annotation is one query and nothing else.
pub(super) fn lone_query(a: &str) -> bool {
    a.starts_with(TYPE_QUERY) && a.ends_with(')') && a.matches(TYPE_QUERY).count() == 1
}

/// Whether a type declaration's fields hold a query.
pub(super) fn in_fields(fields: &[(crate::ast::PropKey, String)]) -> bool {
    fields.iter().any(|(_, t)| t.contains(TYPE_QUERY))
}

/// A parameter's type as its body sees it: an unannotated one is
/// `any` (a rest parameter, `any[]`).
fn param_ann(p: &Param) -> String {
    match &p.type_ann {
        Some(a) => a.clone(),
        None if p.is_rest => kw::any_array(),
        None => kw::any(),
    }
}

mod collect;
mod rewrite;
mod sig;
