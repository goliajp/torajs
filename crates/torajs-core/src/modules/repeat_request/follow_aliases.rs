//! References to a repeat's alias binding follow the export's own
//! binding.

use crate::ast::{Ast, Expr, ExprId, Stmt};
use std::collections::{HashMap, HashSet};

#[cfg(test)]
mod tests;

/// §16.2.1 — an import binding is an indirect binding to the export's
/// own binding, not a copy of its value. The `const later = first`
/// that [`super::bind_repeat_decls`] leaves reads the export once: a `let`
/// the module later reassigns stays stale through it, and a requester
/// that runs before its provider (an import cycle) cannot call a
/// function through it — the `const` is not hoisted, the function
/// declaration is. Every reference to `later` that resolves to the
/// top level therefore follows `first` itself — site by site: a
/// reference under a frame that binds `later` is that frame's own
/// name, and one under a frame that binds `first` would be captured
/// by it, so both keep reading the `const`. A class keeps it
/// everywhere: its binding is not hoisted either, and a class
/// spelling also lives in type annotations this rewrite does not
/// reach.
pub(in crate::modules) fn follow_aliases(ast: &mut Ast, aliases: &[(String, String)]) {
    let classes: HashSet<&str> = ast
        .stmts
        .iter()
        .map(|s| match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner.as_ref(),
            other => other,
        })
        .filter_map(|s| match s {
            Stmt::ClassDecl { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    // A class's computed keys live only in the side tables (the
    // hidden-dependency census reaches them the same way).
    let side_stmts: Vec<Stmt> = ast
        .class_computed_keys
        .values()
        .map(|v| Stmt::Expr(*v))
        .chain(
            ast.class_computed_static_fields
                .iter()
                .map(|r| Stmt::Expr(r.2)),
        )
        .collect();
    let mut rewrites: Vec<(crate::ast::ExprId, &str)> = Vec::new();
    for (later, first) in aliases {
        if classes.contains(first.as_str()) {
            continue;
        }
        let also_free = std::slice::from_ref(first);
        for s in ast.stmts.iter().chain(side_stmts.iter()) {
            for eid in crate::ast::top_ref_sites(ast, s, later, also_free) {
                // the write that initializes `later` where an
                // asynchronous module's evaluation reaches it binds
                // `later` itself: following it would write `first` twice
                if !ast.init_write_targets.contains(&eid) {
                    rewrites.push((eid, first.as_str()));
                }
            }
        }
    }
    for (eid, first) in rewrites {
        match &mut ast.exprs[eid.0 as usize] {
            crate::ast::Expr::Ident(n) => *n = first.to_string(),
            crate::ast::Expr::New { class_name, .. } => *class_name = first.to_string(),
            _ => {}
        }
    }
    // a namespace object's field over `later` sits at the top level and
    // now names `first`; the export list follows it, since
    // `module_ns_members` retargets a static `ns.<export>` read at the
    // local the list names, and `later` is the copy
    for fields in ast.namespace_bindings.values_mut() {
        for (_, local) in fields.iter_mut() {
            if let Some((_, first)) = (aliases.iter())
                .find(|(later, first)| later == local && !classes.contains(first.as_str()))
            {
                *local = first.clone();
            }
        }
    }
}

/// Does anything but `name`'s own top-level function or lexical
/// declaration bind it — a nested scope, a class, an arrow's
/// parameter?
pub(in crate::modules) fn rebound(ast: &Ast, name: &str) -> bool {
    let in_stmts = ast.stmts.iter().any(|s| {
        let s = match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner,
            other => other,
        };
        match s {
            Stmt::FnDecl {
                name: n,
                params,
                body,
                ..
            } if n == name => {
                params.iter().any(|p| p.name == name)
                    || body.iter().any(|b| crate::ast::rebinds_in_stmt(b, name))
            }
            Stmt::LetDecl {
                name: n,
                is_var: false,
                ..
            } if n == name => false,
            other => crate::ast::rebinds_in_stmt(other, name),
        }
    });
    in_stmts
        || ast.exprs.iter().any(|e| {
            matches!(e, crate::ast::Expr::ArrowFn { params, body, .. }
                if params.iter().any(|p| p.name == name)
                    || body.iter().any(|s| crate::ast::rebinds_in_stmt(s, name)))
        })
}

/// The `const later = first` [`follow_aliases`] leaves over a binding
/// initialized at its import (`Ast::deferred_inits`) would copy it at
/// program start, in its dead zone. It is initialized where `first`
/// is instead, right after it, and waits the way `first` does: its
/// write joins `first`'s in the evaluation function, or, `first`'s
/// never running (`Ast::unrun_inits`), it never runs either.
pub(in crate::modules) fn defer_alias_copies(ast: &mut Ast, aliases: &[(String, String)]) {
    if ast.deferred_inits.is_empty() {
        return;
    }
    let mut after: HashMap<ExprId, Stmt> = HashMap::new();
    for (later, first) in aliases {
        if !ast.deferred_inits.contains_key(first) || ast.deferred_inits.contains_key(later) {
            continue;
        }
        let Some(init) = alias_init(ast, later, first) else {
            continue;
        };
        ast.deferred_inits.insert(later.clone(), init);
        ast.type_only_inits.insert(init);
        if ast.deferred_vars.contains(first) {
            ast.deferred_vars.insert(later.clone());
        }
        if ast.unrun_inits.contains(first) {
            ast.unrun_inits.insert(later.clone());
            continue;
        }
        let first_write = crate::ast::ns_tdz_flag::init_write(ast, first)
            .expect("defer_alias_copies: a deferred binding has its write or none runs");
        let target = ast.add_expr(Expr::Ident(later.clone()));
        let write = ast.add_expr(Expr::Assign {
            target,
            value: init,
        });
        ast.init_writes.insert(write);
        ast.init_write_targets.insert(target);
        let set = Stmt::Expr(write);
        match after.remove(&first_write) {
            Some(Stmt::Multi(mut v)) => {
                v.push(set);
                after.insert(first_write, Stmt::Multi(v));
            }
            Some(prev) => drop(after.insert(first_write, Stmt::Multi(vec![prev, set]))),
            None => drop(after.insert(first_write, set)),
        }
    }
    for s in ast.stmts.iter_mut() {
        if after.is_empty() {
            break;
        }
        crate::ast::ns_tdz_flag::set_after(s, &mut after);
    }
    assert!(
        after.is_empty(),
        "defer_alias_copies: an initializing write has no place"
    );
}

/// The initializer of the top-level `const later = first`.
fn alias_init(ast: &Ast, later: &str, first: &str) -> Option<ExprId> {
    crate::ast::stmts_flat(&ast.stmts)
        .into_iter()
        .find_map(|s| match s {
            Stmt::LetDecl { name, init, .. }
                if name == later && matches!(ast.get_expr(*init), Expr::Ident(n) if n == first) =>
            {
                Some(*init)
            }
            _ => None,
        })
}
