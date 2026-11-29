//! `Expr::Assign { target: Expr::Member | Expr::Index, value }`
//! typecheck sub-arms pulled out of
//! [`crate::check::Checker::type_of_inner`]'s `Expr::Assign` arm
//! as chunk-94 of the type_of_inner decomp.
//!
//! Two sub-paths bundled (matches the dispatch shape of the inner
//! match on the target's `Expr` variant):
//!
//! - **`obj.field = value` (Member-target)** — M1.4 / M-OO.5 / P3.2
//!   / T-27 / T-29 / P9.4 / P8.2 / V3-05 / V3-06 dispatch cascade:
//!   1. **M-OO.5 readonly enforcement** — `ast.field_modifiers.readonly`
//!      lookup; reject writes from outside the same class (TS
//!      restricts to constructor only; we approximate with same-
//!      class). Visibility (Private/Protected) was enforced
//!      already by the receiver `type_of(obj)` read-path traversal.
//!   2. **Type::Any** (P3.2) — dynobj_set; accept any value.
//!   3. **Type::Function** (T-27) — closure props_dynobj; accept
//!      any value.
//!   4. **Type::Array** (T-29) — arrprops side-table; accept any
//!      value.
//!   5. **Type::RegExp + "lastIndex"** (P9.4) — accept Number RHS.
//!   6. **Type::Struct** receiver:
//!      - **Accessor setter** (P8.2) — `accessor_setters[(cls, field)]`
//!        lookup; validate RHS against the setter's value-param
//!        type (`__this` first, then user-declared param).
//!      - **V3-06 empty array literal** — `this.kids = []` in ctor:
//!        bare empty literal gets element type from declared field
//!        array type.
//!      - **Direct struct field** (V3-05) — `is_assignable_to_resolved`
//!        on field_ty vs value_ty.
//!        Return the assigned-to type (no rhs consume since chunk
//!        566 — member stores share, mirroring chunk 564's
//!        assign-ident contract).
//! - **`arr[i] = value` (Index-target)** — M1.4: obj must be
//!   `Array<T>`; index must be Number; value type must match elem.
//!   `Array<Any>[i] = <concrete>` allowed per TS spec (box at
//!   ssa-lower via `__torajs_arr_set_any`).
//! - **fallback** — `Err("invalid assignment target")`.
//!
//! Caller dispatch: `check_assign_target` matches on the inner
//! Expr variant and routes to the right helper.

use crate::ast::{Ast, Expr, ExprId, PropKey};
use crate::check::{Checker, Type, resolve_class_ref};
use crate::check_assignable::is_assignable_to_resolved;

mod const_lifted;
mod field_store;
mod guessed_field;
mod index_target;
mod non_struct;
mod setter;
pub(crate) mod twin_field;
pub(crate) use const_lifted::{is_const_lifted_field, reject_const_lifted_update};
pub(crate) use guessed_field::{class_any_request, guessed_field_request, refuses};
pub(crate) use index_target::check_index;
use non_struct::try_non_struct_receiver;
pub(crate) use setter::setter_param;
use setter::{try_accessor_setter, try_objlit_setter};

pub(crate) fn check_member(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    obj: ExprId,
    field: String,
    value: ExprId,
    bracket_spelled: bool,
) -> Result<Type, String> {
    // RFC 20260715-nominal-class-identity — a class instance's type is
    // its NAME (`ClassRef(C)`); every structural step below needs the
    // shape behind it.
    let obj_ty_nominal =
        crate::check_type_of_member_nullable_recv::decay_for_write(checker.type_of(ast, obj)?);
    // Cow flavor — a class instance borrows its shape out of the
    // tables instead of deep-cloning the whole field list per
    // assignment (quadratic on wide classes). The tables are never
    // written once installed, so local handles keep the borrow clear
    // of the `&mut checker` calls below.
    let (structs, aliases) = (
        std::rc::Rc::clone(&checker.class_structs),
        std::rc::Rc::clone(&checker.aliases),
    );
    let obj_ty = crate::check_resolve_class_ref::resolve_class_ref_cow(
        &obj_ty_nominal,
        &structs,
        &aliases,
        &checker.generic_alias_decls,
    );
    enforce_readonly(checker, ast, obj, &field)?;
    if is_const_lifted_field(ast, &obj_ty_nominal, &field)
        && !ast.lifted_init_assigns.contains(&eid)
    {
        return Err(format!("cannot assign to const `{field}`"));
    }
    if let Some(t) = try_non_struct_receiver(
        checker,
        ast,
        (obj, &*obj_ty),
        &field,
        value,
        bracket_spelled,
    )? {
        return Ok(t);
    }
    let Type::Struct(fields) = &*obj_ty else {
        return Err(format!(
            "field assignment target must be a struct, got {obj_ty:?}"
        ));
    };
    if let Some(t) = try_accessor_setter(checker, ast, eid, &obj_ty_nominal, &field, value)? {
        return Ok(t);
    }
    if let Some(t) = try_objlit_setter(checker, ast, fields, &field, value)? {
        return Ok(t);
    }
    let Some((_, field_ty)) = fields.iter().find(|(n, _)| n == &field) else {
        if let Some(t) = try_class_dynamic_write(checker, ast, &obj_ty_nominal, &field, value)? {
            return Ok(t);
        }
        return Err(format!("no field `{field}` on type {obj_ty:?}"));
    };
    let field_ty = field_ty.clone();
    // `this.kids = []` in a class constructor: a bare empty array
    // literal gets its element type from the field's declared array type.
    if matches!(ast.get_expr(value), Expr::Array(els) if els.is_empty())
        && matches!(
            resolve_class_ref(
                &field_ty,
                &checker.class_structs,
                &checker.aliases,
                &checker.generic_alias_decls
            ),
            Type::Array(_)
        )
    {
        return Ok(field_ty);
    }
    field_store::store_field(
        checker,
        ast,
        (eid, &obj_ty_nominal),
        (&field, field_ty),
        value,
    )
}

/// Rotation 373 — the write mirror of the read side's class-instance
/// terminal-miss admission (RFC 20260804 blade 4): §10.1.9.2
/// OrdinarySet on a name the layout never carries is an expando
/// definition, not a type error — `this._v = v` inside an untyped
/// class body is ordinary JS and bun runs it. The lowering boxes the
/// receiver and rides the any-member set lane, whose runtime tail
/// (RFC 20260714-struct-dynamic-props blade 2) owns the +24 expando
/// dict, the non-extensible gate, and the accessor dispatch (a
/// getter-only property throws the §10.1.9 readonly TypeError there).
///
/// A `__priv_` mangled name is narrower (§13.15.2 PutValue →
/// PrivateSet): a declared private METHOD or getter-only accessor
/// admits — the write must throw a CATCHABLE TypeError at runtime
/// (compound assignment reads first, computes, then dies at PutValue),
/// supplied by the lowering's static-throw arm (method) / the runtime
/// accessor kernel (getter-only). An UNDECLARED private name keeps the
/// loud reject: §13.1 requires lexical resolution, never a runtime
/// answer.
///
/// A name the class chain declares as a METHOD keeps the loud reject:
/// method call sites dispatch statically (`__cm_<C>__<name>` direct
/// call), so an expando shadow the runtime would honor is invisible to
/// them — admitting the write would be a silent-wrong, not a feature.
/// Anonymous Struct receivers keep the loud reject too: an object
/// literal's fields are statically known, so a miss there is
/// overwhelmingly a typo (the read side's recorded diagnostic-posture
/// boundary).
fn try_class_dynamic_write(
    checker: &mut Checker,
    ast: &Ast,
    obj_ty_nominal: &Type,
    field: &str,
    value: ExprId,
) -> Result<Option<Type>, String> {
    let Some(cname) = crate::check_type_of_member_accessor::class_name_of(obj_ty_nominal, ast)
    else {
        return Ok(None);
    };
    if field.starts_with("__priv_") {
        let is_method = matches!(
            checker.globals.get(&format!("__cm_{cname}__{field}")),
            Some(Type::Function(..))
        );
        let is_getter = ast
            .accessor_getters
            .contains_key(&(cname.clone(), PropKey::from(field)));
        // §15.7 puts every PrivateName a class body declares into the
        // scope of that whole body, nested classes included. So a
        // reference that RESOLVES is legal code, and whether `this`
        // carries the brand is §7.3.32's question at run time —
        // PrivateFieldSet step 4 throws a catchable TypeError. Only an
        // unresolvable name is §13.1's early error.
        //
        // The read path has consulted `declared_private_names` for a
        // while (`check_type_of_member_terminal_miss`, `check/type_of`);
        // the write path never did, so `this.#x = 1` inside a class
        // nested in the one that declares `#x` was refused outright.
        // Not a difference of posture — one path just never took the
        // hop the other takes.
        let declared = checker.declared_privates.contains(field);
        if !(is_method || is_getter || declared) {
            let raw = field
                .strip_prefix("__priv_")
                .and_then(|r| r.split_once("__").map(|(_, f)| f))
                .unwrap_or(field);
            return Err(format!(
                "private field `#{raw}` is not declared in this class"
            ));
        }
    } else if class_chain_declares_method(checker, ast, &cname, field) {
        return Ok(None);
    }
    let _ = checker.type_of(ast, value)?;
    Ok(Some(Type::Any))
}

/// Walk `cname`'s parent chain probing `__cm_<C>__<name>` — the shape
/// the read side's class-method arm resolves. Inherited methods count:
/// their call sites are just as statically dispatched.
fn class_chain_declares_method(checker: &Checker, ast: &Ast, cname: &str, field: &str) -> bool {
    let mut cur = Some(cname.to_string());
    while let Some(c) = cur {
        if matches!(
            checker.globals.get(&format!("__cm_{c}__{field}")),
            Some(Type::Function(..))
        ) {
            return true;
        }
        cur = ast.class_parents.get(&c).cloned().flatten();
    }
    false
}

fn enforce_readonly(checker: &Checker, ast: &Ast, obj: ExprId, field: &str) -> Result<(), String> {
    let obj_class: Option<String> = match ast.get_expr(obj) {
        Expr::This => checker.current_class.clone(),
        Expr::Ident(n) => checker.lookup(n).and_then(|info| info.declared_class),
        _ => None,
    };
    let Some(cls) = obj_class.as_deref() else {
        return Ok(());
    };
    let readonly = &ast.field_modifiers.readonly;
    if !readonly.contains(&(cls.to_string(), PropKey::from(field))) {
        return Ok(());
    }
    if checker.current_class.as_deref() != Some(cls) {
        return Err(format!(
            "M-OO.5: cannot write readonly member `{cls}.{field}` from {}",
            checker
                .current_class
                .as_deref()
                .map(|c| format!("class `{c}`"))
                .unwrap_or_else(|| "outside any class".to_string())
        ));
    }
    Ok(())
}
