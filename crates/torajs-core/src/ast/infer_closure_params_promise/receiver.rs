//! Receivers whose settled type is written on a declaration: a binding
//! annotated `Promise<T>`, and a call of a function whose return type
//! is written `Promise<T>`.

use super::super::desugar_with::walk::stmt_children_ref;
use super::super::infer_closure_params::{
    AnnScopes, SoleBindings, own_method_fn, resolve_receiver_ann,
};
use super::super::{Ast, ExprId, Stmt};
use crate::ast::type_ann::kw;
use crate::ast_desugar_builtin_new::promise::context::{promise_inner, settled};
use crate::check_type_of_call_promise_then::is_reject_mint;
use std::cell::Cell;
use std::collections::HashMap;

/// What a receiver's inner type is read from.
pub(in crate::ast) struct PromiseTables<'a> {
    /// the receiver table — read, at the call being resolved, for a
    /// `Promise.resolve(x)` argument and for whether a name is bound
    pub scopes: &'a AnnScopes,
    pub fn_ret_anns: &'a HashMap<String, Option<String>>,
    pub bindings: &'a SoleBindings<'a>,
    /// the callee table, which says what declaration a handler name
    /// reads; without it only a name the program binds once does
    pub sigs: Option<&'a crate::ast::infer_closure_params_helpers::CalleeSigs>,
    /// how deep the reading of initializers and returns has gone; a
    /// binding whose initializer reads itself stops it
    depth: Cell<u32>,
}

/// How many initializers and returns one receiver reading follows.
const MAX_DEPTH: u32 = 32;

impl<'a> PromiseTables<'a> {
    pub(in crate::ast) fn new(
        scopes: &'a AnnScopes,
        fn_ret_anns: &'a HashMap<String, Option<String>>,
        bindings: &'a SoleBindings<'a>,
    ) -> Self {
        PromiseTables {
            scopes,
            fn_ret_anns,
            bindings,
            sigs: None,
            depth: Cell::new(0),
        }
    }

    /// A binding annotated `Promise<T>` settles with a T, whatever
    /// initialized it. Read through the program-wide count of bindings,
    /// not the flat table, which keeps the last of several same-named
    /// declarations.
    pub(super) fn binding_inner(&self, ast: &Ast, name: &str) -> Option<String> {
        let d = self.bindings.sole(name)?;
        let inner = promise_inner(d.ann?)?;
        if d.init.is_some_and(|e| self.settles_any(ast, e)) {
            return Some(kw::any());
        }
        self.seedable(ast, &inner).then_some(inner)
    }

    /// Does the promise `e` evaluates to settle a value of any kind, as
    /// far as its spelling shows? A `Promise<T>` annotation over such a
    /// promise has no runtime meaning (§27.2.4.7 settles the value as it
    /// is), and the checker gives the binding or the call the promise's
    /// `Promise<any>` face (`check_stmt_let_decl::any_promise_slot`,
    /// `check_entry::hidden_any`), so a handler on it is seeded `any`.
    fn settles_any(&self, ast: &Ast, e: ExprId) -> bool {
        // a rejected promise fulfils with nothing (`never`)
        !is_reject_mint(ast, e)
            && (self.deeper(|| super::resolve_promise_inner_ann(ast, e, self)))
                .is_some_and(|i| kw::is_any(&i))
    }

    /// `read` one level further into initializers and returns, or
    /// nothing once the reading is [`MAX_DEPTH`] deep.
    pub(super) fn deeper<R>(&self, read: impl FnOnce() -> Option<R>) -> Option<R> {
        let d = self.depth.get();
        if d >= MAX_DEPTH {
            return None;
        }
        self.depth.set(d + 1);
        let r = read();
        self.depth.set(d);
        r
    }

    /// A call of a function whose return type is written `Promise<T>`.
    /// The function must be the program's only binding of `f`: a local
    /// `const f = …` or a parameter `f` in some other scope shadows the
    /// declaration there, and the call reads that binding instead.
    pub(super) fn call_inner(&self, ast: &Ast, f: &str) -> Option<String> {
        let d = self.bindings.sole(f)?;
        if d.ann.is_some() || d.init.is_some() {
            return None;
        }
        let (inner, body) = declared_return(ast, f)?;
        let inner = promise_inner(inner)?;
        // an async function settles what its body returns, as it is
        // (§27.7.5.3); only one whose returns the sniff proved are `T`
        // (`desugar_async::sniff`) — for any arguments, or for the
        // declared parameter types the call is checked against — settles
        // a `T`, so any other may settle a value of any kind
        if ast.async_fns.contains(f) {
            if !ast.async_proved_returns.contains_key(f) {
                return Some(kw::any());
            }
        } else if (returns(body).into_iter())
            .filter(|e| !ast.synth_promise_static_calls.contains(e))
            .any(|e| self.settles_any(ast, e))
        {
            return Some(kw::any());
        }
        self.seedable(ast, &inner).then_some(inner)
    }
}

impl PromiseTables<'_> {
    /// The function `recv.m(..)` at `call` runs when `recv`'s type, read
    /// where the call is, is a class declaring `m` itself; the callee a
    /// rewrite by the method's name gave the call is not that evidence.
    pub(super) fn own_method_of(
        &self,
        ast: &Ast,
        call: ExprId,
        recv: ExprId,
        m: &str,
    ) -> Option<String> {
        let ann = resolve_receiver_ann(ast, recv, self.scopes.at(ast, call), None)?;
        own_method_fn(ast, &ann, m)
    }
}

impl PromiseTables<'_> {
    /// Is `inner` a type a handler can be seeded with from a binding's
    /// or a return's annotation? A primitive, or an instance of a
    /// nominal class. Any other object or array element type reaches
    /// the handler with the widths of whatever built the value, which
    /// the handler's own typed parameter does not follow — `v[0].right`
    /// on a `Promise<{ right: number }[]>` read the raw bits of 0.25.
    /// The host `Response` cell is an exception too: only the fetch
    /// kernel builds one, always at the same layout. A `Response` the
    /// program declares (or the injection does) is a class like any
    /// other.
    fn seedable(&self, ast: &Ast, inner: &str) -> bool {
        settled(inner).is_some()
            || nominal_class(ast, inner)
            || (inner == RESPONSE
                && !self.bindings.declared(RESPONSE)
                && !declares_type(ast, RESPONSE))
    }
}

const RESPONSE: &str = "Response";

/// Some top-level type or class declaration is named `name`.
fn declares_type(ast: &Ast, name: &str) -> bool {
    (super::super::toplevel_stmts_flat(ast).into_iter()).any(|s| {
        matches!(s, Stmt::TypeDecl { name: n, .. } | Stmt::ClassDecl { name: n, .. } if n == name)
    })
}

/// Is `name` the program's one class of that name, non-generic, whose
/// constructor returns no other object, and whose instances carry a
/// private name? Only an object the class's constructor initialized
/// has that private name, so only such an object is assignable to the
/// class type: a value settling a `Promise<name>` has the layout the
/// class gives its instances, whoever built it.
fn nominal_class(ast: &Ast, name: &str) -> bool {
    if !ast.class_parents.contains_key(name)
        || ast
            .class_type_params
            .get(name)
            .is_some_and(|t| !t.is_empty())
        || ast.ctor_return_override.contains(name)
    {
        return false;
    }
    let private = format!("__priv_{name}__");
    let mut decls = (super::super::toplevel_stmts_flat(ast).into_iter()).filter_map(|s| match s {
        Stmt::TypeDecl {
            name: n, fields, ..
        } if n == name => Some(fields),
        _ => None,
    });
    let (Some(fields), None) = (decls.next(), decls.next()) else {
        return false;
    };
    fields.iter().any(|(k, _)| k.lossy().starts_with(&private))
}

/// The written return type of the program's one non-generic function
/// `name`. A generic function's `Promise<T>` names a type parameter the
/// callback does not have in scope, and a sniffed return is a guess, so
/// neither answers.
pub(super) fn declared_return<'a>(ast: &'a Ast, name: &str) -> Option<(&'a str, &'a [Stmt])> {
    let mut found = None;
    for s in &ast.stmts {
        if let Stmt::FnDecl {
            name: n,
            type_params,
            return_type,
            body,
            ..
        } = s
            && n == name
        {
            if found.is_some() || !type_params.is_empty() {
                return None;
            }
            found = Some((return_type.as_deref()?, body.as_slice()));
        }
    }
    found
}

/// The values a function body returns; a nested function's returns are
/// its own.
pub(super) fn returns(body: &[Stmt]) -> Vec<ExprId> {
    let mut out = Vec::new();
    let mut stack: Vec<&Stmt> = body.iter().collect();
    while let Some(s) = stack.pop() {
        match s {
            Stmt::Return(Some(e)) => out.push(*e),
            Stmt::FnDecl { .. } => {}
            s => stack.extend(stmt_children_ref(s)),
        }
    }
    out
}
