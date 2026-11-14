//! An object argument the struct parameter's face cannot read as laid
//! out, though TS assigns it to the parameter's type. Two shapes:
//!
//! - one field holds `any` where the parameter types it: `f(h)` of
//!   `f(o: { b: { k: number } })` with `h: { b: any }` (a literal given
//!   an expando property retypes its binding `any`, and a literal
//!   holding that binding takes the `any` field). The lattice admits
//!   it (`any` fits every field type), and the parameter's face read
//!   the NaN-boxed field as a struct pointer: `0`, or garbage through a
//!   destructured parameter;
//! - a value with more fields than the parameter, or its fields in
//!   another order: `f(v)` with `v: { a: number; b: { k: number } }`.
//!   Assignability is by property name, and only a fresh object
//!   literal is checked for excess properties, so the call is legal;
//!   the layout differs, and the lattice (which compares fields by
//!   position) refused it.
//!
//! §13.3.2.1 makes `o.b.k` a [[Get]] on the value the parameter holds,
//! so the reading that serves both is the argument's own face: the call
//! is recorded as a face-widen site ([`WidenTarget::Face`]) and the
//! callee is cloned with the parameter spelled as the argument's
//! struct, whose reads land at that layout's offsets and whose `any`
//! fields read on the any lane. The original body stays for every call
//! whose argument fits its face. A clone is taken only for a callee
//! that reads through the parameter ([`reads`]): one that hands the
//! value to a slot of the declared type keeps the old answer. A fresh
//! literal argument is not this lane's either.
//!
//! An argument hiding `any` that no clone serves (a method, `new C(h)`,
//! a function value, a generic, a callee that hands the parameter on)
//! is refused when the `any` is written in the calling body
//! (`hidden_any::shown`): the parameter's face would dereference the
//! NaN-boxed field as a struct pointer. One known from types alone
//! goes on to the other admit rules.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type, WidenTarget};
use crate::check_assignable::hidden_any::{hides_shown_any, hides_typed_any, strip_optional};
use crate::check_type_of_call::any_widen::{clonable_callee, record_widen_site};

mod reads;
#[cfg(test)]
mod tests;

/// What the face lane answers for one struct argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FaceAdmit {
    /// The callee's clone reads the argument at its own face.
    Cloned,
    /// The argument hides `any` under a field the parameter types, and
    /// no clone serves the call.
    Refused,
    /// Not this lane's shape: the other admit rules decide.
    NotMine,
}

/// Records the clone for argument `i` when `arg_ty` is a struct of one
/// of the two shapes and the callee can be cloned.
pub(super) fn struct_into_struct_param(
    checker: &mut Checker,
    ast: &Ast,
    (eid, callee): (ExprId, &ExprId),
    (i, arg_id): (usize, ExprId),
    (param_ty, arg_ty): (&Type, &Type),
) -> FaceAdmit {
    let param_ty = strip_optional(param_ty);
    // a fresh literal stores its members into the parameter's fields
    // (`face_slots::record_objlit_stores`), and its extra property is
    // the TS error it is
    if !matches!((param_ty, arg_ty), (Type::Struct(_), Type::Struct(_)))
        || matches!(ast.get_expr(arg_id), Expr::ObjectLit { .. })
    {
        return FaceAdmit::NotMine;
    }
    let hidden = hides_typed_any(checker, param_ty, arg_ty);
    if !hidden
        && (fits_layout(checker, param_ty, arg_ty) || !fits_by_name(checker, param_ty, arg_ty))
    {
        return FaceAdmit::NotMine;
    }
    if let Some(name) = clone_target(checker, ast, callee, i, arg_ty) {
        let ann = crate::check::type_to_ann(arg_ty);
        let target = WidenTarget::Face {
            ann,
            ty: arg_ty.clone(),
        };
        record_widen_site(checker, eid, &name, i, target);
        return FaceAdmit::Cloned;
    }
    if hidden && hides_shown_any(checker, ast, param_ty, (arg_id, arg_ty)) {
        FaceAdmit::Refused
    } else {
        FaceAdmit::NotMine
    }
}

/// The callee to clone for argument `i`: a declared function that only
/// reads through that parameter.
fn clone_target(
    checker: &Checker,
    ast: &Ast,
    callee: &ExprId,
    i: usize,
    face: &Type,
) -> Option<String> {
    let Expr::Ident(n) = ast.get_expr(*callee) else {
        return None;
    };
    let name = clonable_callee(checker, ast, n, i)?;
    (!name.starts_with("__cm_") && reads_only(ast, &name, i, face)).then_some(name)
}

fn fits_layout(checker: &Checker, param: &Type, arg: &Type) -> bool {
    crate::check_assignable::is_assignable_to_resolved(
        param,
        arg,
        &checker.class_structs,
        &checker.aliases,
        &checker.generic_alias_decls,
    )
}

/// Is `arg` assignable to `param` matching struct fields by name, at
/// any depth? Every field the parameter declares is present.
fn fits_by_name(checker: &Checker, param: &Type, arg: &Type) -> bool {
    let (Type::Struct(pf), Type::Struct(af)) = (param, arg) else {
        return fits_layout(checker, param, arg);
    };
    pf.iter().all(|(n, pt)| {
        af.iter()
            .find(|(m, _)| m == n)
            .is_some_and(|(_, at)| fits_by_name(checker, pt, at))
    })
}

/// The declaration `name` only reads through its parameter `i`
/// ([`reads::reads_only`]).
fn reads_only(ast: &Ast, name: &str, i: usize, face: &Type) -> bool {
    let Some((param, _)) = crate::check_type_of_call::fn_face::user_param(ast, name, i) else {
        return false;
    };
    ast.stmts.iter().any(|s| {
        matches!(s, crate::ast::Stmt::FnDecl { name: n, body, .. }
            if n == name && reads::reads_only(ast, body, &param, face))
    })
}
