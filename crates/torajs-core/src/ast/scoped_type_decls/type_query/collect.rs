//! The value bindings one scope declares, with the annotation each
//! carries as written there; [`super::Values`] settles them against the
//! scope before a query elsewhere reads them.

use std::collections::{HashMap, HashSet};

use super::{TYPE_QUERY, Value, lone_query, param_ann};
use crate::ast::scalar_alias_spell::type_words;
use crate::ast::type_ann::{kw, marker};
use crate::ast::{Expr, ExprId, Param, Stmt};

/// Which declarations of a statement list a scope sees.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    /// every binding, `var`s nested in blocks included
    All,
    /// a function body as its return annotation sees it: no `var`s
    Lexical,
    /// a function body as its parameter annotations see it: only its
    /// function and class declarations, which are not variables
    Callable,
}

/// One scope's bindings; `binds` mirrors the annotated ones for the
/// initializer sniff.
pub(super) struct Collect<'a> {
    pub(super) exprs: &'a [Expr],
    pub(super) async_fns: &'a HashSet<String>,
    kind: Kind,
    pub(super) vars: HashMap<String, Value>,
    /// a declaration whose whole annotation is a query keeps its
    /// initializer's type when the query reads nothing
    pub(super) fallback: HashMap<String, Option<String>>,
    binds: HashMap<String, String>,
    /// the function bindings whose signature holds a query, which the
    /// function's own parameter and body scopes answer
    pub(super) sigs: HashMap<String, Sig<'a>>,
    /// the bindings whose annotation is already spelled
    pub(super) spelled: HashSet<String>,
    /// the types the list declares itself, which the names it is read
    /// with cannot spell
    hidden: HashSet<String>,
}

/// A function's signature as written, with the scopes its queries read.
pub(super) struct Sig<'a> {
    pub(super) params: &'a [Param],
    pub(super) body: &'a [Stmt],
    /// the return annotation, or the one the body infers to
    pub(super) ret: String,
}

impl<'a> Collect<'a> {
    pub(super) fn new(exprs: &'a [Expr], async_fns: &'a HashSet<String>, kind: Kind) -> Self {
        Collect {
            exprs,
            async_fns,
            kind,
            vars: HashMap::new(),
            fallback: HashMap::new(),
            binds: HashMap::new(),
            sigs: HashMap::new(),
            spelled: HashSet::new(),
            hidden: HashSet::new(),
        }
    }

    /// Read from outside `list`: a binding whose type names a type
    /// `list` declares has no type there to answer with.
    pub(super) fn hiding(mut self, list: &[Stmt]) -> Self {
        self.hidden = type_decl_names(list).collect();
        self
    }

    fn hides(&self, a: &str) -> bool {
        type_words(a).any(|w| self.hidden.contains(w))
    }

    pub(super) fn list(&mut self, list: &'a [Stmt]) {
        for s in list {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::ClassDecl { name, .. } => {
                self.bind(name, None);
                self.vars.insert(name.clone(), Value::Class(name.clone()));
            }
            Stmt::FnDecl { .. } => self.fn_decl(s),
            Stmt::ExportDecl { inner: Some(i), .. } => self.stmt(i),
            Stmt::Multi(v) => self.list(v),
            _ if self.kind == Kind::Callable => {}
            Stmt::LetDecl { is_var: true, .. } if self.kind == Kind::Lexical => {}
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
            } => self.decl(name, type_ann.as_ref(), Some(*init)),
            Stmt::YieldInto { var, type_ann, .. } => self.decl(var, type_ann.as_ref(), None),
            _ if self.kind == Kind::Lexical => {}
            _ => self.nested_vars(s, &HashSet::new()),
        }
    }

    fn fn_decl(&mut self, s: &'a Stmt) {
        let Stmt::FnDecl {
            name,
            type_params,
            params,
            return_type,
            body,
            is_generator,
            ..
        } = s
        else {
            return;
        };
        let plain = !(*is_generator || self.async_fns.contains(name));
        let sig = (type_params.is_empty() && (return_type.is_some() || plain))
            .then(|| Sig::new(self.exprs, params, return_type, body))
            .flatten();
        self.bind(name, sig.as_ref().map(Sig::written));
        self.keep_sig(name, sig);
    }

    fn decl(&mut self, name: &str, ann: Option<&String>, init: Option<ExprId>) {
        let arrow = init.and_then(|i| self.arrow_sig(i));
        let inferred = match (&arrow, init) {
            (Some(sig), _) => sig.as_ref().map(Sig::written),
            (None, Some(i)) => {
                crate::ast::infer_expr_ann_with(self.exprs, i, &[], &self.binds, &HashMap::new())
            }
            (None, None) => None,
        };
        match ann {
            Some(a) if lone_query(a) => {
                self.bind(name, Some(a.clone()));
                let inferred = inferred.filter(|i| !self.hides(i));
                self.fallback.insert(name.to_string(), inferred);
            }
            Some(a) => return self.bind(name, Some(a.clone())),
            None => self.bind(name, inferred),
        }
        self.keep_sig(name, arrow.flatten());
    }

    /// An arrow initializer's signature; `Some(None)` when the arrow's
    /// return resists the static sniff.
    fn arrow_sig(&self, init: ExprId) -> Option<Option<Sig<'a>>> {
        match self.exprs.get(init.0 as usize) {
            Some(Expr::ArrowFn {
                params,
                return_type,
                body,
            }) => Some(Sig::new(self.exprs, params, return_type, body)),
            _ => None,
        }
    }

    fn keep_sig(&mut self, name: &str, sig: Option<Sig<'a>>) {
        if let Some(s) = sig.filter(|s| {
            let w = s.written();
            w.contains(TYPE_QUERY) && !self.hides(&w)
        }) {
            self.sigs.insert(name.to_string(), s);
        }
    }

    fn bind(&mut self, name: &str, ann: Option<String>) {
        self.fallback.remove(name);
        self.sigs.remove(name);
        self.spelled.remove(name);
        match ann.filter(|a| !self.hides(a)) {
            Some(a) => {
                self.binds.insert(name.to_string(), a.clone());
                self.vars.insert(name.to_string(), Value::Ann(a));
            }
            None => {
                self.binds.remove(name);
                self.vars.insert(name.to_string(), Value::Opaque);
            }
        }
    }

    /// A `var` nested in a block, branch, loop, try or switch binds in
    /// the enclosing function's scope (ECMA-262 §14.3.2 VarScopedDeclarations),
    /// so the list that opens that scope declares it; a nested function
    /// has its own.
    /// A type the var's annotation names from a block between, still in
    /// place there, is spelled only by that block, so such a `var` has
    /// no type here to answer with.
    fn nested_vars(&mut self, s: &'a Stmt, local: &HashSet<String>) {
        crate::ast::stmt_nested_lists::for_each_nested_list(s, &mut |inner| {
            let mut local = local.clone();
            local.extend(type_decl_names(inner));
            for t in inner {
                match t {
                    Stmt::LetDecl {
                        is_var: true,
                        name,
                        type_ann: Some(a),
                        ..
                    } if type_words(a).any(|w| local.contains(w)) => self.bind(name, None),
                    Stmt::LetDecl { is_var: true, .. } => self.stmt(t),
                    Stmt::FnDecl { .. } | Stmt::ClassDecl { .. } => {}
                    _ => self.nested_vars(t, &local),
                }
            }
        });
    }
}

fn type_decl_names(list: &[Stmt]) -> impl Iterator<Item = String> + '_ {
    list.iter().filter_map(|t| match t {
        Stmt::TypeDecl { name, .. } => Some(name.clone()),
        _ => None,
    })
}

impl<'a> Sig<'a> {
    /// `None` when the return has no annotation and resists the static
    /// sniff.
    fn new(
        exprs: &[Expr],
        params: &'a [Param],
        ret: &Option<String>,
        body: &'a [Stmt],
    ) -> Option<Self> {
        let ret = match ret {
            Some(r) => r.clone(),
            None if !crate::ast::body_has_value_return(body) => kw::void(),
            None => crate::ast::infer_return_ann(exprs, body, params, &HashMap::new())?,
        };
        Some(Sig { params, body, ret })
    }

    /// `__fn(P|..)->(R)` as written.
    fn written(&self) -> String {
        self.spelled(param_ann, self.ret.clone())
    }

    /// `__fn(P|..)->(R)`, each parameter's type as `param` gives it.
    pub(super) fn spelled(&self, mut param: impl FnMut(&Param) -> String, ret: String) -> String {
        let ps: Vec<String> = self
            .params
            .iter()
            .map(|p| match param(p) {
                a if p.is_rest => marker::rest(&a),
                a => a,
            })
            .collect();
        crate::ast::type_ann::fnsig::fn_type_ann("__fn", &ps.join("|"), &ret)
    }
}
