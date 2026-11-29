//! Which top-level function declaration an identifier read reaches.
//!
//! §9.4.2 ResolveBinding walks outward from the running context: a
//! parameter, a `let` / `const`, a loop head, a catch parameter or a
//! closure capture of the name binds before the declaration at top
//! level. The checker keeps those bindings on `scopes` and the
//! top-level declarations only in `globals`, so a name a scope frame
//! holds is a local here, whatever top-level function shares it.

use super::*;

impl Checker {
    /// The top-level `function` declaration the read of `n` at the
    /// current position reaches, or None when a local binding of `n`
    /// is in scope or no such declaration exists.
    pub(crate) fn top_fn_read<'a>(&self, ast: &'a Ast, n: &str) -> Option<&'a str> {
        if self.scopes.iter().any(|s| s.contains_key(n)) {
            return None;
        }
        ast.stmts.iter().find_map(|s| match s {
            crate::ast::Stmt::FnDecl { name, .. } if name == n => Some(name.as_str()),
            _ => None,
        })
    }
}
