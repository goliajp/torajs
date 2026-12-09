//! The store into a struct field the receiver's layout carries: the
//! value typed against the field, the admission, and the generator
//! twin requests a refused store may stand for.

use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type};
use crate::check_assignable::is_assignable_to_resolved;
use crate::check_stmt_let_decl_destr_lane::pick_ary_destr_lane;
use crate::check_type_of_call_generic_ident::context::type_of_in;

use super::{guessed_field, twin_field};

pub(super) fn store_field(
    checker: &mut Checker,
    ast: &Ast,
    (eid, obj_ty_nominal): (ExprId, &Type),
    (field, field_ty): (&str, Type),
    value: ExprId,
) -> Result<Type, String> {
    twin_field::bind_twin_call(checker, ast, &field_ty, value);
    let value_ty = type_of_in(checker, ast, value, &field_ty)?;
    let value_ty =
        crate::check_assignable::in_declared_order(checker, ast, &field_ty, value, value_ty);
    // Field-store face of the destructuring lane choice: a generator
    // lift turns a destructure group temp's
    // `LetDecl` into `this.<temp> = init` before check runs, so the
    // iterator-lane verdict has to be asked here too: a non-indexable
    // source (a custom iterable behind `any`, a Set, a generator)
    // must be STEPPED per §13.15.5.3, not indexed. Recording is the
    // whole job — the lifted field is already `any`, and the lowerer's
    // field-store walk boxes the stepped Array<Any> into it.
    let _ = pick_ary_destr_lane(checker, ast, None, value, &value_ty);
    // a read of a held value keeps its declared type for the TypeScript
    // rules (`held_any::face`): the field refuses it as it refuses a value
    // typed so (TS2322)
    if value_ty == Type::Any
        && let Some(f) = crate::check_stmt_let_decl::held_any::face::face(checker, ast, value)
        && !field_admits(checker, &field_ty, &f)
    {
        return Err(guessed_field::refusal(false, field, &field_ty, &f));
    }
    let admitted = crate::check_assignable::class_crossing::literal_scope(
        ast,
        crate::check_assignable::lit_pin::LitSite::AssignField,
        (value, &value_ty),
        || field_admits(checker, &field_ty, &value_ty),
    );
    if (!admitted || value_ty == Type::Any)
        && twin_field::asks_twin_field(
            checker,
            ast,
            obj_ty_nominal,
            (field, &field_ty),
            (value, &value_ty),
        )
    {
        return Ok(field_ty);
    }
    let asked = guessed_field::asks_field_type(
        checker,
        ast,
        (eid, obj_ty_nominal),
        (field, &field_ty),
        (value, &value_ty),
    );
    if !admitted {
        return Err(guessed_field::refusal(asked, field, &field_ty, &value_ty));
    }
    if asked {
        return Ok(field_ty);
    }
    crate::check_assignable::hidden_any::field_store(checker, ast, &field_ty, (value, &value_ty))?;
    crate::check::face_slots::record_field_assign(
        checker,
        ast,
        obj_ty_nominal,
        (field, &field_ty),
        (value, &value_ty),
    );
    Ok(field_ty)
}

/// Whether a field typed `field_ty` takes a value typed `value_ty`. A
/// fn-typed field takes what a fn-typed binding takes: a `=> void`
/// field holds a value-returning function, whose result its calls drop,
/// and a function declaring more `any` or optional parameters than the
/// field's type. A function field is a closure slot, so every value in
/// it is entered with the call's argument count, and the parameters past
/// it bind `undefined`; a value of another face joins the field census
/// (`record_field_assign` below), as a binding's joins its own.
fn field_admits(checker: &Checker, field_ty: &Type, value_ty: &Type) -> bool {
    let tables = (
        &checker.class_structs,
        &checker.aliases,
        &checker.generic_alias_decls,
    );
    is_assignable_to_resolved(field_ty, value_ty, tables.0, tables.1, tables.2)
        || crate::check_assignable::fn_slot_admits(field_ty, value_ty, tables.0, tables.1, tables.2)
}
