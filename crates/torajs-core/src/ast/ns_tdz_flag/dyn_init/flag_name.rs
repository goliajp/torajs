//! The names the dead-zone guards of bindings initialized at their
//! import read — each evaluation function's counter and the raise —
//! ones nothing in the program spells yet. A binding of that name
//! anywhere would shadow it at a guard, or redeclare it at the top
//! level.

use std::collections::HashSet;

use crate::ast::desugar_with::walk::stmt_children_ref;
use crate::ast::{Ast, Expr, Param, StaticInit, Stmt};

const PREFIX: &str = "__dyninit_";
/// The one function every guard of a binding initialized at its
/// import raises through, numbered past a name the program spells;
/// `$` keeps it apart from any counter's spelling.
const DYN_INIT_RAISE_FN: &str = "__dyninit$raise";

/// Whether `name` spells the function the dead-zone guards raise
/// through, numbered or not; the inliner keeps a call to it a call.
/// A name that merely starts the same way is someone else's.
pub fn is_dyn_init_raise_fn(name: &str) -> bool {
    numbered(name, DYN_INIT_RAISE_FN)
}

pub(super) struct FlagNames(HashSet<String>);

impl FlagNames {
    /// Every name the program reads or binds: the identifiers of the
    /// arena (arrow bodies included) and the declarations of `stmts`.
    pub(super) fn of(ast: &Ast, stmts: &[Stmt]) -> Self {
        let mut taken = HashSet::new();
        for e in &ast.exprs {
            match e {
                Expr::Ident(n) => {
                    taken.insert(n.clone());
                }
                Expr::ArrowFn { params, body, .. } => function(params, body, &mut taken),
                _ => {}
            }
        }
        for s in stmts {
            declared(s, &mut taken);
        }
        FlagNames(taken)
    }

    pub(super) fn fresh(&mut self, name: &str) -> String {
        self.fresh_from(format!("{PREFIX}{name}"))
    }

    /// The flag a namespace field's cell finds by its spelling
    /// (`NS_VAR_FLAG_PREFIX`), so it is never renamed apart.
    pub(super) fn ns_var(&mut self, name: &str) -> String {
        let flag = format!("{}{name}", crate::ast::ns_tdz_flag::NS_VAR_FLAG_PREFIX);
        self.0.insert(flag.clone());
        flag
    }

    pub(super) fn fresh_raise(&mut self) -> String {
        self.fresh_from(DYN_INIT_RAISE_FN.to_string())
    }

    fn fresh_from(&mut self, base: String) -> String {
        let mut cand = base.clone();
        let mut n = 0usize;
        while !self.0.insert(cand.clone()) {
            n += 1;
            cand = format!("{base}${n}");
        }
        cand
    }
}

impl Ast {
    /// Whether `n` is a name the dead-zone guard of a binding
    /// initialized at its import reads: a counter (spelled
    /// [`FlagNames::fresh`]'s way after a binding it counts), the
    /// function the guard raises through, or the `ReferenceError`
    /// factory that function calls.
    pub(crate) fn is_dyn_init_guard_name(&self, n: &str) -> bool {
        if self.deferred_inits.is_empty() {
            return false;
        }
        if n == "__new_ReferenceError" || numbered(n, DYN_INIT_RAISE_FN) {
            return true;
        }
        let Some(rest) = n.strip_prefix(PREFIX) else {
            return false;
        };
        let binding = match rest.rsplit_once('$') {
            Some((b, k)) if !k.is_empty() && k.bytes().all(|c| c.is_ascii_digit()) => b,
            _ => rest,
        };
        self.deferred_inits.contains_key(binding)
    }
}

/// `base`, or `base$<n>`
fn numbered(n: &str, base: &str) -> bool {
    n.strip_prefix(base).is_some_and(|rest| {
        rest.is_empty()
            || rest
                .strip_prefix('$')
                .is_some_and(|k| !k.is_empty() && k.bytes().all(|c| c.is_ascii_digit()))
    })
}

fn function(params: &[Param], body: &[Stmt], out: &mut HashSet<String>) {
    out.extend(params.iter().map(|p| p.name.clone()));
    for s in body {
        declared(s, out);
    }
}

fn declared(s: &Stmt, out: &mut HashSet<String>) {
    match s {
        Stmt::LetDecl { name, .. }
        | Stmt::UsingDecl { name, .. }
        | Stmt::ForOf { var_name: name, .. }
        | Stmt::ForOfSplitIter { var_name: name, .. }
        | Stmt::Try {
            catch_param: Some(name),
            ..
        } => {
            out.insert(name.clone());
        }
        Stmt::FnDecl {
            name, params, body, ..
        } => {
            out.insert(name.clone());
            function(params, body, out);
        }
        Stmt::ClassDecl {
            name,
            ctor,
            methods,
            static_methods,
            static_init,
            ..
        } => {
            out.insert(name.clone());
            if let Some(c) = ctor {
                function(&c.params, &c.body, out);
            }
            for m in methods.iter().chain(static_methods) {
                function(&m.params, &m.body, out);
            }
            for i in static_init {
                if let StaticInit::Block(b) = i {
                    function(&[], b, out);
                }
            }
        }
        _ => {}
    }
    for c in stmt_children_ref(s) {
        declared(c, out);
    }
}

#[cfg(test)]
mod tests {
    use super::is_dyn_init_raise_fn;

    #[test]
    fn raise_fn_is_the_whole_name() {
        assert!(is_dyn_init_raise_fn("__dyninit$raise"));
        assert!(is_dyn_init_raise_fn("__dyninit$raise$12"));
        assert!(!is_dyn_init_raise_fn("__dyninit$raiseAdd"));
        assert!(!is_dyn_init_raise_fn("__dyninit$raise$"));
        assert!(!is_dyn_init_raise_fn("__dyninit$raise$1x"));
        assert!(!is_dyn_init_raise_fn("__dyninit$rais"));
    }
}
