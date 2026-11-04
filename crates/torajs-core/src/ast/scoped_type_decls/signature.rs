//! A function's signature and the scopes it reads (TS name resolution
//! for function-like declarations). A parameter annotation sits in the
//! parameter scope: it sees the parameters and what is outside, never a
//! binding of the body. The return annotation also sees the body's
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
        outer.values = outer.values.params(params);
        let inner = self.declare(ast, &mut [&mut *body], &outer);
        let mut sig = self.signature_env(&outer, &inner);
        self.params(ast, params, &sig);
        sig.values = outer
            .values
            .declare_lexical(&ast.exprs, &ast.async_fns, &body[..]);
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
