//! Which class declarations a module can define ahead of the place its
//! statements reach them.

use crate::ast::desugar_classes_builtin_heritage::is_subclassable_builtin;
use crate::ast::{Ast, Expr, Stmt, class_computed_owner, names_error_class};
use crate::ssa_lower_member_symbol_wellknown::WELL_KNOWN_SYMBOL_NAMES;

/// Whether the class declaration `s`, one of the module's top-level
/// `stmts`, runs no code when defined (ClassDefinitionEvaluation,
/// §15.7.14) and reads no binding that may not hold its value yet: no
/// static field or block; no computed member name, or with
/// `symbol_keys` none but a well-known symbol (`[Symbol.iterator]`,
/// the module not rebinding `Symbol`), which the class lowering reads
/// by name; and a heritage that is absent, an earlier class of this
/// module, or a builtin constructor this module does not rebind (the
/// class lowering resolves those by name). An imported heritage is
/// refused: its module may initialize it after this one's definition
/// would read it.
pub(in crate::modules) fn class_defines_inert(
    ast: &Ast,
    stmts: &[Stmt],
    s: &Stmt,
    symbol_keys: bool,
) -> bool {
    let Stmt::ClassDecl {
        decl_id,
        parent,
        static_init,
        ..
    } = s
    else {
        return false;
    };
    let keys_inert = match symbol_keys {
        true => computed_keys_are_well_known(ast, stmts, *decl_id),
        false => !class_computed_owner::has_any(ast, *decl_id),
    };
    if !keys_inert || !static_init.is_empty() {
        return false;
    }
    let Some(p) = parent else {
        return true;
    };
    let Expr::Ident(base) = ast.get_expr(*p) else {
        return false;
    };
    let here = stmts.iter().position(|t| std::ptr::eq(decl_of(t), s));
    let bound: Vec<(usize, bool)> = (stmts.iter().enumerate())
        .filter(|(_, t)| binds(t, base))
        .map(|(k, t)| (k, matches!(decl_of(t), Stmt::ClassDecl { .. })))
        .collect();
    match bound[..] {
        [] => is_subclassable_builtin(base) || names_error_class(base),
        [(k, true)] => here.is_some_and(|h| k < h),
        _ => false,
    }
}

/// Every computed member name of the class is a well-known symbol,
/// read off a `Symbol` the module does not bind.
fn computed_keys_are_well_known(ast: &Ast, stmts: &[Stmt], decl_id: u32) -> bool {
    let mut keys = (ast.class_computed_keys.iter())
        .filter(|((_, sent), _)| class_computed_owner::owns(ast, sent, decl_id))
        .peekable();
    if keys.peek().is_some() && stmts.iter().any(|t| binds(t, "Symbol")) {
        return false;
    }
    keys.all(|(_, key)| match ast.get_expr(*key) {
        Expr::Member { obj, name } => {
            matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "Symbol")
                && WELL_KNOWN_SYMBOL_NAMES.contains(&name.as_str())
        }
        _ => false,
    })
}

/// The declaration a top-level statement holds, exported or not.
pub(in crate::modules) fn decl_of(s: &Stmt) -> &Stmt {
    match s {
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => inner.as_ref(),
        other => other,
    }
}

/// Whether the top-level statement binds `name` in the module scope.
fn binds(s: &Stmt, name: &str) -> bool {
    let is = |n: &String| n == name;
    match decl_of(s) {
        Stmt::LetDecl { name: n, .. }
        | Stmt::FnDecl { name: n, .. }
        | Stmt::ClassDecl { name: n, .. } => is(n),
        Stmt::ImportDecl {
            default,
            namespace,
            named,
            ..
        } => {
            default.as_ref().is_some_and(is)
                || namespace.as_ref().is_some_and(is)
                || (named.iter()).any(|(a, b)| is(a) || b.as_ref().is_some_and(is))
        }
        _ => false,
    }
}
