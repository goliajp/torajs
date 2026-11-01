//! A candidate's `let` / `const` initialized at its `import()`
//! (§16.2.1.5.3): the declaration lands at the top level as before and
//! the candidate's evaluation function runs the initialization where
//! the module wrote it.

use crate::ast::{Ast, Expr, ExprId, Stmt};

use super::super::dyn_body::{Deferred, init_waits};

/// The initializer of a declaration whose initialization waits for the
/// import, when this walk defers them.
pub(super) fn waiting_init(ast: &Ast, deferred: &Option<Deferred<'_>>, s: &Stmt) -> Option<ExprId> {
    let decl = match s {
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => inner.as_ref(),
        other => other,
    };
    match decl {
        Stmt::LetDecl { init, .. } if deferred.as_ref()?.inits && init_waits(ast, decl) => {
            Some(*init)
        }
        _ => None,
    }
}

/// The declaration with initializer `init` the walk just landed in
/// `pushed` — under its own name or a mangle — keeps `init` for its
/// type, and `<name> = <init>` waits in the evaluation function at the
/// declaration's place. A walk that landed none (an earlier request
/// already did) defers nothing.
pub(super) fn defer(ast: &mut Ast, pushed: &[Stmt], init: ExprId, deferred: &mut Deferred<'_>) {
    let Some(name) = pushed.iter().find_map(|s| match s {
        Stmt::LetDecl {
            name,
            init: i,
            is_var: false,
            ..
        } if *i == init => Some(name.clone()),
        _ => None,
    }) else {
        return;
    };
    let target = ast.add_expr(Expr::Ident(name.clone()));
    let write = ast.add_expr(Expr::Assign {
        target,
        value: init,
    });
    ast.init_writes.insert(write);
    ast.init_write_targets.insert(target);
    ast.deferred_inits.insert(name, init);
    deferred.stmts.push(Stmt::Expr(write));
}
