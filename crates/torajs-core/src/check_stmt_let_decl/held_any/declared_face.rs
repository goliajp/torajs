//! The TypeScript rules for a call of a JavaScript module's function
//! that its declaration file types (`Ast::declared_faces`).
//!
//! The declared signature types no value: the call is typed as the
//! module's own function makes it, and lowered so. tsc still reads a
//! call in TypeScript source at the declared signature, so an argument
//! the declaration does not take (`greet(1)` with `greet(name:
//! string)`) is refused as tsc refuses it, and a call the checker could
//! only type `any` reads as the declared return type wherever such a
//! value is compared with a slot ([`super::face::face`]). A call in a
//! JavaScript module is read as tsc reads it, unchecked.

use super::face_class::check_params;
use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};
use crate::check_type_ann::resolve_type_ann_decl;

/// Resolve the declared signatures; a face that names nothing this
/// checker can resolve, or that is not a function, holds nothing.
pub(crate) fn resolve(c: &mut Checker, ast: &Ast) {
    for (name, ann) in &ast.declared_faces.fns {
        if let Some(t @ Type::Function(..)) =
            resolve_type_ann_decl(ann, &c.aliases, &[], &c.generic_alias_decls)
        {
            c.held_any.declared.insert(name.clone(), t);
        }
    }
}

/// The declared signature the callee `callee` reads at: none when it is
/// not a declared function's name, when it sits in a JavaScript module,
/// or when a binding nearer than the module's top-level declaration
/// shadows the name.
fn declared<'a>(c: &'a Checker, ast: &Ast, callee: ExprId) -> Option<(&'a str, &'a Type)> {
    let Expr::Ident(name) = ast.get_expr(callee) else {
        return None;
    };
    let (name, t) = c.held_any.declared.get_key_value(name)?;
    if !ast.declared_faces.in_typescript(callee) {
        return None;
    }
    // a function body checks under a fresh scope stack, which holds no
    // top-level binding
    let top_level = match c.lookup_with_depth(name) {
        None => true,
        Some((_, depth)) => depth == 0 && c.toplevel_captures.is_empty(),
    };
    top_level.then_some((name.as_str(), t))
}

/// The call `eid` through `callee` with `args`, held to the declared
/// signature ([`check_params`]) with the arguments as written.
pub(crate) fn check_args(
    c: &Checker,
    ast: &Ast,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
) -> Result<(), String> {
    let Some((name, Type::Function(params, _))) = declared(c, ast, callee) else {
        return Ok(());
    };
    let name = (ast.declared_faces.spelled(callee)).unwrap_or_else(|| spelled(ast, name));
    let to = format!(" to `{name}`");
    match written(ast, eid, args) {
        (args, None) => check_params(c, ast, params, &args, &to),
        // a spread tail stands for arguments of unknown number
        (args, Some(known)) => check_params(c, ast, &params[..known.min(params.len())], &args, &to),
    }
}

/// The arguments the call `eid` was written with, where the module's
/// own function has a rest parameter whose tail the call now passes
/// packed (`Ast::rest_packed_sites`): the given prefix, then the tail's
/// elements. The prefix stops short of the padding a call short of it
/// took on. With a spread tail, the count of arguments known before it.
fn written(ast: &Ast, eid: ExprId, args: &[ExprId]) -> (Vec<ExprId>, Option<usize>) {
    let (Some(&given), Some(&tail)) = (ast.rest_packed_sites.get(&eid), args.last()) else {
        return (args.to_vec(), None);
    };
    let mut out = args[..given.min(args.len())].to_vec();
    if ast.rest_packed_from.contains(&tail) {
        return (out, Some(given));
    }
    // a tail written empty is a call of the empty array's helper
    if let Expr::Array(elems) = ast.get_expr(tail) {
        out.extend(elems);
    }
    (out, None)
}

/// The name a namespace import reads the declaration `local` under
/// (`Ast::namespace_bindings`), which differs from `local` where the
/// module merge renamed a colliding declaration; `local` otherwise.
fn spelled<'a>(ast: &'a Ast, local: &'a str) -> &'a str {
    (ast.namespace_bindings.values().flatten())
        .filter(|(_, l)| l == local)
        .map(|(export, _)| export.as_str())
        .min()
        .unwrap_or(local)
}

/// The declared return type of the call `eid` of a declared function;
/// `None` for any other expression, and where the declaration says no
/// more than `any`.
pub(crate) fn call_face(c: &Checker, ast: &Ast, eid: ExprId) -> Option<Type> {
    let Expr::Call { callee, .. } = ast.get_expr(eid) else {
        return None;
    };
    match declared(c, ast, *callee)?.1 {
        Type::Function(_, ret) if **ret != Type::Any => Some((**ret).clone()),
        _ => None,
    }
}
