//! The `let` / `const` / `var` of a module only an `import()` reaches,
//! initialized at that import (§16.2.1.5.3): the declaration lands at
//! the top level as before and the module's evaluation function runs
//! the initialization where the module wrote it.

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
        // the `let` an `export default <expr>` lands as, if any
        Stmt::ExportDecl {
            inner: None,
            default_expr: Some(e),
            ..
        } if deferred.as_ref()?.inits => Some(*e),
        _ => None,
    }
}

/// The declaration with initializer `init` the walk just landed in
/// `pushed` — under its own name or a mangle — keeps `init` for its
/// type, and `<name> = <init>` waits in the evaluation function at the
/// declaration's place. A walk that landed none (an earlier request
/// already did) defers nothing, but an `export default <expr>` no
/// request landed still evaluates there (§16.2.1.6.4 binds
/// `*default*` whether or not it is imported).
///
/// A `var` is initialized to undefined when the module is instantiated
/// (InitializeEnvironment, §16.2.1.6.4), so one the hoist gives an
/// `any` slot lands bare and its write is a plain assignment. One that
/// keeps a typed slot (`keeps_type_early`) is a top-level `let` by the
/// time the hoist is done with it, and initializes the way a `let`
/// does, but has no dead zone: a read before the import reads the slot
/// as a hoisted typed `var` of the main program reads it there
/// (`Ast::deferred_vars`).
pub(in crate::modules) fn defer(
    ast: &mut Ast,
    pushed: &mut [Stmt],
    init: ExprId,
    default_expr: bool,
    deferred: &mut Deferred<'_>,
) {
    let Some(decl) = pushed.iter_mut().find(|s| match s {
        Stmt::LetDecl { init: i, .. } => *i == init,
        _ => false,
    }) else {
        if default_expr {
            deferred.stmts.push(Stmt::Expr(init));
        }
        return;
    };
    let Stmt::LetDecl {
        name,
        type_ann,
        init: slot_init,
        is_var,
        mutable,
    } = decl
    else {
        unreachable!("defer_init: the landed declaration is a LetDecl")
    };
    let name = name.clone();
    let typed = crate::ast::keeps_type_early(ast, type_ann.as_deref(), init);
    if *is_var && !typed {
        *slot_init = ast.add_expr(Expr::Uninit);
        let target = ast.add_expr(Expr::Ident(name));
        let write = ast.add_expr(Expr::Assign {
            target,
            value: init,
        });
        deferred.stmts.push(Stmt::Expr(write));
        return;
    }
    if *is_var {
        *is_var = false;
        *mutable = true;
        ast.deferred_vars.insert(name.clone());
    }
    let target = ast.add_expr(Expr::Ident(name.clone()));
    let write = ast.add_expr(Expr::Assign {
        target,
        value: init,
    });
    ast.init_writes.insert(write);
    ast.init_write_targets.insert(target);
    ast.deferred_inits.insert(name, init);
    ast.type_only_inits.insert(init);
    deferred.stmts.push(Stmt::Expr(write));
}
