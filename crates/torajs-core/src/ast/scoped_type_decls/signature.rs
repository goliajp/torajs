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
        tparams: &[String],
        params: &mut [Param],
        ret: &mut Option<String>,
        body: &mut Vec<Stmt>,
        env: &Env,
    ) {
        let mut outer = env.under_tparams(tparams);
        let named = self.name_decls(&[&mut *body], &outer);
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
    /// parameter, a top-level type) read as the outside's.
    fn signature_env(&self, outer: &Env, inner: &Env) -> Env {
        let mut names = inner.names.clone();
        names.retain(|n, _| !outer.tparams.contains(n) && !self.top.contains(n));
        names.extend(outer.names.iter().map(|(k, v)| (k.clone(), v.clone())));
        Env {
            names,
            values: outer.values.clone(),
            ..inner.clone()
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
