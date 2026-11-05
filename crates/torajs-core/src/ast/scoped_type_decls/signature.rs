//! A function's signature and the scopes it reads (TS name resolution
//! for function-like declarations). A parameter annotation sits in the
//! parameter scope: it sees the parameters, the function and class
//! declarations of the body (they are not variables), and what is
//! outside, never a variable of the body. The return annotation sees the body's
//! lexical bindings (`let`, `const`, `class`, `function`), but not its
//! `var`s. A type declared in the body fills in a signature name only
//! when nothing outside declares that name, so `type T = string;
//! function f(a: T) { type T = number }` keeps `a` a string.

use super::{Env, Hoist};
use crate::ast::{Ast, Param, Stmt};

impl Hoist {
    pub(super) fn function(
        &mut self,
        ast: &mut Ast,
        tparams: &mut [String],
        params: &mut [Param],
        ret: &mut Option<String>,
        body: &mut Vec<Stmt>,
        env: &Env,
    ) {
        let respelled = self.respell_captured(tparams, env);
        let mut outer = env.under_tparams(tparams);
        outer.names.extend(respelled);
        let named = self.name_decls(ast, &[&mut *body], &outer);
        let mut sig = self.signature_env(&outer, &named);
        sig.values = outer.values.params(
            &ast.exprs,
            &ast.async_fns,
            (&*params, &body[..]),
            (&sig.names, &named.names),
        );
        outer.values = sig.values.clone();
        let inner = self.lift(ast, &mut [&mut *body], &outer, named);
        self.params(ast, params, &sig);
        sig.values =
            outer
                .values
                .declare_lexical(&ast.exprs, &ast.async_fns, &body[..], &inner.names);
        sig.sub_opt(ret);
        self.list(ast, body, &inner);
    }

    /// The type names of the body's scope, with every name the outside
    /// already declares (an outer nested declaration, a type
    /// parameter, a top-level type) read as the outside's, and so the
    /// defaults of a declaration the outside has in scope.
    fn signature_env(&self, outer: &Env, inner: &Env) -> Env {
        let mut sig = inner.clone();
        sig.names
            .retain(|n, _| !outer.tparams.contains_key(n) && !self.top.contains(n));
        sig.names
            .extend(outer.names.iter().map(|(k, v)| (k.clone(), v.clone())));
        (sig.defaults).extend(outer.defaults.iter().map(|(k, v)| (k.clone(), v.clone())));
        sig.values = outer.values.clone();
        sig
    }

    /// A type parameter that a default in scope names gets a name of
    /// its own, in its list and wherever it is read, so a default
    /// written into an annotation keeps meaning what it names where it
    /// is declared (`class Box<T = Item>` read in `function g<Item>()`
    /// is a `Box<Item>` of the outer `Item`). The renames, source name
    /// to new name.
    fn respell_captured(&mut self, tparams: &mut [String], env: &Env) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for t in tparams.iter_mut() {
            if env.default_names(t) {
                let fresh = self.fresh_tparam(t, env);
                out.push((std::mem::replace(t, fresh.clone()), fresh));
            }
        }
        out
    }

    /// A type parameter's new name: word characters only, as the
    /// specialization of a generic body replaces whole words. It names
    /// nothing `env` sees, so it does not take over an outer type
    /// parameter or declaration the body reads under that spelling.
    fn fresh_tparam(&mut self, name: &str, env: &Env) -> String {
        let mut n = 1usize;
        loop {
            let cand = format!("{name}__tparam{n}");
            let seen = env.names.contains_key(&cand)
                || env.tparams.contains_key(&cand)
                || env.defaults.contains_key(&cand);
            if !seen && self.taken.insert(cand.clone()) {
                return cand;
            }
            n += 1;
        }
    }

    fn params(&mut self, ast: &mut Ast, params: &mut [Param], env: &Env) {
        for p in params.iter_mut() {
            env.sub_opt(&mut p.type_ann);
            if let Some(d) = p.default {
                self.expr(ast, d, env);
            }
        }
    }
}
