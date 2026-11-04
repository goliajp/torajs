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
//! A query the walk cannot answer (a name with nothing to infer from, a
//! generic function, a qualified name `a.b`, a name declared nowhere in
//! scope) reads `any`, except as the whole annotation of a declaration
//! with an initializer, which then keeps the initializer's own type.
//!
//! Tracking bindings costs a map per scope, so the walk first runs
//! without it and only notes whether any annotation holds a query; the
//! resolving walk runs only for a program that has one.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::ast::{Expr, ExprId, Param, Stmt};

/// The marker the parser spells a type query with, closed by `)`.
pub(crate) const TYPE_QUERY: &str = "__typeof(";

const INSTANCE_TYPE: &str = "InstanceType<";

#[derive(Clone)]
enum Value {
    Class,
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
    seen: Rc<Cell<bool>>,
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
        self.seen.get()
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

    /// The bindings the statement lists of one scope declare.
    pub(super) fn declare<'s>(
        &self,
        exprs: &[Expr],
        async_fns: &std::collections::HashSet<String>,
        lists: impl Iterator<Item = &'s [Stmt]>,
    ) -> Values {
        if !self.tracking {
            return self.clone();
        }
        self.collect(exprs, async_fns, lists, false)
    }

    /// The bindings of a function body a return annotation sees: its
    /// lexical ones, not its `var`s.
    pub(super) fn declare_lexical(
        &self,
        exprs: &[Expr],
        async_fns: &std::collections::HashSet<String>,
        body: &[Stmt],
    ) -> Values {
        if !self.tracking {
            return self.clone();
        }
        self.collect(exprs, async_fns, std::iter::once(body), true)
    }

    fn collect<'s>(
        &self,
        exprs: &[Expr],
        async_fns: &std::collections::HashSet<String>,
        lists: impl Iterator<Item = &'s [Stmt]>,
        lexical: bool,
    ) -> Values {
        let mut c = Collect {
            exprs,
            async_fns,
            lexical,
            vars: HashMap::new(),
            binds: HashMap::new(),
        };
        for list in lists {
            c.list(list);
        }
        self.push(c.vars)
    }

    /// A function's parameters, seen by its signature and body.
    pub(super) fn params(&self, params: &[Param]) -> Values {
        if !self.tracking {
            return self.clone();
        }
        let vars = params
            .iter()
            .map(|p| (p.name.clone(), Value::Ann(param_ann(p))))
            .collect();
        self.push(vars)
    }

    /// One binding outside a statement list (a `for-of` variable, a
    /// catch parameter).
    pub(super) fn single(&self, name: &str, ann: Option<&String>) -> Values {
        if !self.tracking {
            return self.clone();
        }
        let v = ann.map_or(Value::Opaque, |a| Value::Ann(a.clone()));
        self.push(HashMap::from([(name.to_string(), v)]))
    }

    /// Replace every query in `ann`. False when a query found nothing
    /// to answer with and read `any`.
    pub(super) fn resolve(&self, ann: &mut String) -> bool {
        if !ann.contains(TYPE_QUERY) {
            return true;
        }
        if !self.tracking {
            self.seen.set(true);
            return true;
        }
        let mut ok = true;
        *ann = self.rewrite(ann, 0, &mut ok);
        ok
    }

    fn lookup(&self, name: &str) -> Option<&Value> {
        let mut f = self.frame.as_deref();
        while let Some(fr) = f {
            if let Some(v) = fr.vars.get(name) {
                return Some(v);
            }
            f = fr.parent.as_deref();
        }
        None
    }

    fn rewrite(&self, ann: &str, depth: u8, ok: &mut bool) -> String {
        let mut out = String::with_capacity(ann.len());
        let mut rest = ann;
        while let Some(i) = rest.find(TYPE_QUERY) {
            let after = &rest[i + TYPE_QUERY.len()..];
            let Some(j) = after.find(')') else {
                break;
            };
            let (head, name, tail) = (&rest[..i], &after[..j], &after[j + 1..]);
            let v = self.lookup(name);
            if let (Some(Value::Class), Some(h)) = (v, head.strip_suffix(INSTANCE_TYPE))
                && let Some(t) = tail.strip_prefix('>')
            {
                out.push_str(h);
                out.push_str(name);
                rest = t;
                continue;
            }
            out.push_str(head);
            match v {
                Some(Value::Class) => out.push_str("any"),
                Some(Value::Ann(a)) if depth < 8 => out.push_str(&self.rewrite(a, depth + 1, ok)),
                _ => {
                    *ok = false;
                    out.push_str("any");
                }
            }
            rest = tail;
        }
        out.push_str(rest);
        out
    }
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
        None if p.is_rest => "any[]".to_string(),
        None => "any".to_string(),
    }
}

/// One scope's bindings, its `var`s left out when `lexical`; `binds`
/// mirrors the annotated ones for the initializer sniff.
struct Collect<'a> {
    exprs: &'a [Expr],
    async_fns: &'a std::collections::HashSet<String>,
    lexical: bool,
    vars: HashMap<String, Value>,
    binds: HashMap<String, String>,
}

impl Collect<'_> {
    fn list(&mut self, list: &[Stmt]) {
        for s in list {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        let (name, ann) = match s {
            Stmt::ClassDecl { name, .. } => {
                self.vars.insert(name.clone(), Value::Class);
                self.binds.remove(name);
                return;
            }
            Stmt::FnDecl {
                name,
                type_params,
                params,
                return_type,
                body,
                is_generator,
                ..
            } => {
                let plain = !(*is_generator || self.async_fns.contains(name));
                let sig = (type_params.is_empty() && (return_type.is_some() || plain))
                    .then(|| fn_sig(self.exprs, params, return_type, body))
                    .flatten();
                (name, sig)
            }
            Stmt::LetDecl { is_var: true, .. } if self.lexical => return,
            Stmt::LetDecl {
                name,
                type_ann,
                init,
                ..
            }
            | Stmt::UsingDecl {
                name,
                type_ann,
                init,
                ..
            } => {
                let ann = match type_ann {
                    Some(a) => Some(a.clone()),
                    None => init_ann(self.exprs, *init, &self.binds),
                };
                (name, ann)
            }
            Stmt::ExportDecl { inner: Some(i), .. } => return self.stmt(i),
            Stmt::Multi(v) => return self.list(v),
            _ if self.lexical => return,
            _ => return self.nested_vars(s),
        };
        match ann {
            Some(a) => {
                self.binds.insert(name.clone(), a.clone());
                self.vars.insert(name.clone(), Value::Ann(a));
            }
            None => {
                self.binds.remove(name);
                self.vars.insert(name.clone(), Value::Opaque);
            }
        }
    }
}

impl Collect<'_> {
    /// A `var` nested in a block, branch, loop, try or switch binds in
    /// the enclosing function's scope (ECMA-262 §14.3.2 VarScopedDeclarations),
    /// so the list that opens that scope declares it; a nested function
    /// has its own.
    fn nested_vars(&mut self, s: &Stmt) {
        crate::ast::stmt_nested_lists::for_each_nested_list(s, &mut |inner| {
            for t in inner {
                match t {
                    Stmt::LetDecl { is_var: true, .. } => self.stmt(t),
                    Stmt::FnDecl { .. } | Stmt::ClassDecl { .. } => {}
                    _ => self.nested_vars(t),
                }
            }
        });
    }
}

/// `__fn(P|..)->(R)` for a declared signature; `None` when the return
/// has no annotation and resists the static sniff.
fn fn_sig(exprs: &[Expr], params: &[Param], ret: &Option<String>, body: &[Stmt]) -> Option<String> {
    let ret = match ret {
        Some(r) => r.clone(),
        None if !crate::ast::body_has_value_return(body) => "void".to_string(),
        None => crate::ast::infer_return_ann(exprs, body, params, &HashMap::new())?,
    };
    let ps: Vec<String> = params
        .iter()
        .map(|p| match param_ann(p) {
            a if p.is_rest => format!("__rest({a})"),
            a => a,
        })
        .collect();
    Some(crate::type_ann_fnsig::fn_type_ann(
        "__fn",
        &ps.join("|"),
        &ret,
    ))
}

/// The annotation an unannotated declaration's initializer infers to.
fn init_ann(exprs: &[Expr], init: ExprId, binds: &HashMap<String, String>) -> Option<String> {
    if let Some(Expr::ArrowFn {
        params,
        return_type,
        body,
    }) = exprs.get(init.0 as usize)
    {
        return fn_sig(exprs, params, return_type, body);
    }
    crate::ast::infer_expr_ann_with(exprs, init, &[], binds, &HashMap::new())
}
