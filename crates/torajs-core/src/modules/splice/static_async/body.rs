//! Which of an asynchronous module's statements stay at the top level
//! and which wait in its run function.

use crate::ast::{Ast, ExprId, Stmt, keeps_type_early};
use crate::modules::dyn_body::{Deferred, init_waits, splits};
use crate::modules::lib_walk::defer_init::defer;

/// Whether the module's statements move into its run function with only
/// the time they run at changing: those a module only an `import()`
/// reaches would move ([`splits`]: functions and single-name
/// declarations, the latter initialized where they stand), but no
/// `export default <expression>` and no `var` with an initializer that
/// would lose its typed slot (`defer_init`: an untyped one would become
/// an `any` slot).
pub(super) fn movable(ast: &Ast, stmts: &[Stmt]) -> bool {
    splits(ast, stmts, true)
        && stmts.iter().all(|s| match s {
            Stmt::ExportDecl {
                inner: None,
                default_expr: Some(_),
                ..
            } => false,
            s => waiting_decl(ast, s).is_none_or(|d| keeps_slot(ast, d)),
        })
}

/// The statements that stay, the declarations' initializers taken out,
/// and the run function's body: every other statement and those
/// initializations, in source order.
pub(super) fn split(ast: &mut Ast, stmts: Vec<Stmt>) -> (Vec<Stmt>, Vec<Stmt>) {
    let mut kept: Vec<Stmt> = Vec::new();
    let mut run: Vec<Stmt> = Vec::new();
    for mut s in stmts {
        if let Some(init) = waiting_init(ast, &s) {
            let decl = match &mut s {
                Stmt::ExportDecl {
                    inner: Some(inner), ..
                } => inner.as_mut(),
                other => other,
            };
            let mut deferred = Deferred {
                stmts: &mut run,
                inits: true,
            };
            defer(ast, std::slice::from_mut(decl), init, false, &mut deferred);
            kept.push(s);
        } else if stays(&s) {
            kept.push(s);
        } else {
            run.push(s);
        }
    }
    (kept, run)
}

/// A declaration with nothing to run where it stands (a bare `var` is
/// bound undefined at instantiation, §16.2.1.6.4).
fn stays(s: &Stmt) -> bool {
    matches!(
        s,
        Stmt::FnDecl { .. }
            | Stmt::LetDecl { .. }
            | Stmt::TypeDecl { .. }
            | Stmt::AmbientDecl { .. }
            | Stmt::ImportDecl { .. }
            | Stmt::ExportDecl { .. }
    )
}

/// The single-name declaration, exported or not, whose initialization
/// waits.
fn waiting_decl<'a>(ast: &Ast, s: &'a Stmt) -> Option<&'a Stmt> {
    let decl = match s {
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => inner.as_ref(),
        other => other,
    };
    init_waits(ast, decl).then_some(decl)
}

fn waiting_init(ast: &Ast, s: &Stmt) -> Option<ExprId> {
    match waiting_decl(ast, s)? {
        Stmt::LetDecl { init, .. } => Some(*init),
        _ => None,
    }
}

fn keeps_slot(ast: &Ast, d: &Stmt) -> bool {
    match d {
        Stmt::LetDecl {
            is_var,
            type_ann,
            init,
            ..
        } => !is_var || keeps_type_early(ast, type_ann.as_deref(), *init),
        _ => true,
    }
}
