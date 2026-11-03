//! Writes to an import binding, rewritten into their runtime TypeError.

use crate::ast::{Ast, Expr, Stmt};
use std::collections::HashSet;

/// §16.2.1.5 CreateImportBinding — assignment to an import binding is
/// a RUNTIME TypeError, not a static reject: the checker's type
/// mismatch rejected whole programs whose assignment sits inside a
/// `try` (test262 probes binding immutability exactly that way, e.g.
/// the instn-iee-bndng family's `B = null`). Rewrite every
/// entry-arena `Assign` / `PostIncr` node targeting an import
/// binding into a TypeError-throw IIFE (the statement-in-value-
/// position carrier — the arrow is constructed here at module scope,
/// so the closure lift sees a live construction site).
///
/// `exprs` is the arena range one module wrote — the entry's
/// `0..entry_expr_len`, or a library's parse range (`load_lib`, which
/// rewrites the library's writes to its own imports before any census
/// rename touches the spellings). A module assigning its OWN exported
/// binding is the legal live-binding write path and is not in
/// `bindings`.
pub(in crate::modules) fn reject_import_binding_writes(
    ast: &mut Ast,
    bindings: &HashSet<String>,
    exprs: std::ops::Range<usize>,
) {
    if bindings.is_empty() {
        return;
    }
    for i in exprs {
        let target = match &ast.exprs[i] {
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => *target,
            _ => continue,
        };
        let Expr::Ident(name) = ast.get_expr(target) else {
            continue;
        };
        if !bindings.contains(name) {
            continue;
        }
        let name = name.clone();
        let msg = ast.add_expr(Expr::String(
            format!("Assignment to import binding '{name}'.").into(),
        ));
        let exc = ast.add_expr(Expr::New {
            class_name: "TypeError".to_string(),
            args: vec![msg],
            type_args: Vec::new(),
        });
        let arrow = ast.add_expr(Expr::ArrowFn {
            params: Vec::new(),
            return_type: None,
            body: vec![Stmt::Throw(exc)],
        });
        ast.exprs[i] = Expr::Call {
            callee: arrow,
            args: Vec::new(),
        };
    }
}

/// The names a module's import clauses bind, whose writes
/// [`reject_import_binding_writes`] rewrites.
pub(in crate::modules) fn import_binding_names(stmts: &[Stmt]) -> HashSet<String> {
    let mut import_bindings: HashSet<String> = HashSet::new();
    for s in stmts {
        if let Stmt::ImportDecl {
            named,
            default,
            namespace,
            ..
        } = s
        {
            for (orig, alias) in named {
                import_bindings.insert(alias.as_deref().unwrap_or(orig).to_string());
            }
            import_bindings.extend(default.iter().cloned());
            import_bindings.extend(namespace.iter().cloned());
        }
    }
    import_bindings
}
