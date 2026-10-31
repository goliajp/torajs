//! The TypeScript rules for a call of a JavaScript module's function
//! that its declaration file types (`Ast::declared_fn_faces`).
//!
//! The declared signature types no value: the call is typed as the
//! module's own function makes it, and lowered so. tsc still reads the
//! call at the declared signature, so an argument the declaration does
//! not take (`greet(1)` with `greet(name: string)`) is refused as tsc
//! refuses it, and a call the checker could only type `any` reads as
//! the declared return type wherever such a value is compared with a
//! slot ([`super::face::face`]).

use super::face_class::{fits, generic, shown};
use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};
use crate::check_type_ann::resolve_type_ann_decl;

/// Resolve the declared signatures; a face that names nothing this
/// checker can resolve, or that is not a function, holds nothing.
pub(crate) fn resolve(c: &mut Checker, ast: &Ast) {
    for (name, ann) in &ast.declared_fn_faces {
        if let Some(t @ Type::Function(..)) =
            resolve_type_ann_decl(ann, &c.aliases, &[], &c.generic_alias_decls)
        {
            c.declared_faces.insert(name.clone(), t);
        }
    }
}

/// The declared signature `name` reads at here: none when a binding
/// nearer than the module's top-level declaration shadows it.
fn declared<'a>(c: &'a Checker, name: &str) -> Option<&'a Type> {
    let t = c.declared_faces.get(name)?;
    // a function body checks under a fresh scope stack, which holds no
    // top-level binding
    let top_level = match c.lookup_with_depth(name) {
        None => true,
        Some((_, depth)) => depth == 0 && c.toplevel_captures.is_empty(),
    };
    top_level.then_some(t)
}

/// A call of `name` with `args`: each argument against the declared
/// parameter, and a missing one where the parameter does not take
/// `undefined`, as a typed callee's call is checked. A rest parameter
/// or one that names a type parameter ends the check.
pub(crate) fn check_args(
    c: &Checker,
    ast: &Ast,
    name: &str,
    args: &[ExprId],
) -> Result<(), String> {
    if c.declared_faces.is_empty() {
        return Ok(());
    }
    let Some(Type::Function(params, _)) = declared(c, name) else {
        return Ok(());
    };
    for (i, p) in params.iter().enumerate() {
        if matches!(p, Type::Rest(_)) || generic(p) {
            return Ok(());
        }
        let Some(&arg) = args.get(i) else {
            if fits(c, p, &Type::Undefined) {
                continue;
            }
            return Err(format!(
                "expected {} argument(s) to `{name}`, got {}",
                params.len(),
                args.len()
            ));
        };
        if let Some(t) = shown(c, ast, arg)
            && !fits(c, p, &t)
        {
            return Err(format!(
                "argument {i} to `{name}`: expected {p:?}, got {t:?}"
            ));
        }
    }
    Ok(())
}

/// The declared return type of the call `eid` of a declared function;
/// `None` for any other expression, and where the declaration says no
/// more than `any`.
pub(crate) fn call_face(c: &Checker, ast: &Ast, eid: ExprId) -> Option<Type> {
    let Expr::Call { callee, .. } = ast.get_expr(eid) else {
        return None;
    };
    let Expr::Ident(f) = ast.get_expr(*callee) else {
        return None;
    };
    match declared(c, f)? {
        Type::Function(_, ret) if **ret != Type::Any => Some((**ret).clone()),
        _ => None,
    }
}
