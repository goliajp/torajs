//! `Expr::Member` typecheck extracted from
//! [`crate::check::Checker::type_of_inner`]'s `Expr::Member` arm
//! (chunk 167).
//!
//! Pre-extract this arm was 1939 LOC inside `type_of_inner`. Body
//! verbatim moves here as a `check` free fn taking `&mut Checker`;
//! `type_of_inner`'s arm delegates with one line. This is the
//! largest single arm in type_of_inner; chunk 167's sibling itself
//! is over the 500-LOC file-size HARD limit (~1930 LOC) and is
//! registered in `torajs-file-size-debt.md` as known-debt. Per-
//! property-family sub-siblings are deferred to a follow-up
//! rotation — this chunk just gets the LOC out of check.rs so the
//! rest of the god-fn decomposition can continue.
//!
//! Body unchanged — handles every member access shape:
//! - M-OO.5 visibility enforcement (Public/Private/Protected for
//!   `this.x` and `let x: ClassName = ...; x.field`)
//! - Class instance method / field / accessor (getter) lookups
//! - String method dispatch (`s.length` / `s.charCodeAt` / `s.split` / ...)
//! - Array method dispatch (`xs.length` / `xs.push` / `xs.map` / ...)
//! - Number / Boolean / BigInt / Date / RegExp / Promise / Map / Set
//!   / WeakRef / WeakMap / WeakSet / MapIter / ArrIter / Symbol
//!   per-type method tables
//! - Static class members (`Math.floor` / `ClassName.STATIC_FIELD`)
//! - Any / Function fallbacks at the end

use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type, resolve_class_ref};
use crate::check_type_of_member_accessor::enforce_visibility;
use crate::check_type_of_member_nullable_recv as nullable_recv;

mod declared_face;
mod family;
mod value_face;
pub(crate) use family::{member_is_modeled, member_resolves, try_family_dispatch};

/// `lenient_missing` — S2.24 刀 4: true for a desugar-minted
/// pattern field load (`Ast::dstr_default_member_loads`, every slot
/// with or without a default);
/// the terminal "no member" reject answers `Type::Any` instead — the
/// read becomes a RUNTIME GetV (§13.15.5.4) at the lowering, because
/// a static miss is not a runtime miss: a prefix-compatible
/// heterogeneous array types its elements by the anchor
/// (`[{}, {b: 3}]` → Struct([])), and the wider element really
/// carries the field. Every other error path (visibility, family-arm
/// rejects) stays an error.
pub(crate) fn check(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    obj: &ExprId,
    name: &str,
    lenient_missing: bool,
) -> Result<Type, String> {
    // RFC 20260710 C5 — a member-path truthiness narrow
    // (`if (o.cb) { o.cb() }`) overrides the declared Nullable
    // field type inside the guarded branch. Keys are canonical
    // receiver paths (chunk 789: Ident / Member chain), minted from
    // the same shape.
    if let Some(path) = crate::check_assigns_to::member_path(ast, *obj)
        && let Some(narrowed) = checker
            .narrows
            .member
            .get(&(path, name.to_string()))
            .cloned()
    {
        // the receiver's own type is still recorded: the lowering picks
        // the read's lane off it (an interface's witness slot reads a
        // class instance's member wherever the class laid it out)
        checker.type_of(ast, *obj)?;
        return Ok(narrowed);
    }
    let obj_ty = checker.type_of(ast, *obj)?;
    if obj_ty == Type::Any {
        let read = (*obj, name);
        crate::check_stmt_let_decl::held_any::face::check_receiver(
            checker,
            ast,
            read,
            lenient_missing,
        )?;
        declared_face::check(checker, ast, obj, name, lenient_missing)?;
    }
    checker.check_union_member(ast, *obj, name)?;
    if let Some(t) = checker.union_field_type(ast, *obj, name) {
        return Ok(t);
    }
    // RFC 20260806 — a builtin method this module might have patched or
    // deleted is not the kernel's to answer. Typing the read as Any
    // routes the call through `ssa_lower_any_method_call`'s cluster-#4
    // branch (concrete receiver, Any member read), i.e. the runtime
    // dispatcher that consults the patch bitmap and the tombstones —
    // which is the lane an `any`-typed receiver has always taken and the
    // only reason a typed receiver could never see a patch. The bitmap
    // is read when the call runs, so a call sequenced before the patch
    // still answers from the kernel.
    // An array's or a string's `length` is an own property of the
    // instance (§10.4.2.4 ArrayCreate, §10.4.3.4 StringCreate), so no
    // prototype write can shadow it.
    if !checker.proto_shadow.is_empty()
        && let Some(family) = crate::builtin_proto_shadow::family_of(&obj_ty)
        && !(name == "length" && matches!(family, "Array" | "String"))
        && checker.proto_shadow.shadows(family, name)
    {
        return Ok(Type::Any);
    }
    let obj_ty = match nullable_recv::decay(obj_ty) {
        nullable_recv::Decay::AnyLane => return Ok(Type::Any),
        nullable_recv::Decay::To(t) => t,
    };
    // `index` / `input` on a binding the exec-record lane holds as
    // spans — the two names the record answers typed; see the sibling.
    if let Some(t) = crate::check_exec_record::member_type(checker, ast, *obj, &obj_ty, name) {
        return Ok(t);
    }
    enforce_visibility(checker, ast, obj, name)?;
    // Struct field access is the most general path — look up
    // the named field; type is whatever it was declared as.
    // V3-05 — resolve any ClassRef placeholder embedded in
    // obj_ty (self-reference fields hit this).
    let resolved_obj_ty = resolve_class_ref(
        &obj_ty,
        &checker.class_structs,
        &checker.aliases,
        &checker.generic_alias_decls,
    );
    if let Type::Struct(fields) = &resolved_obj_ty
        && let Some((_, ty)) = fields.iter().find(|(fname, _)| fname == name)
    {
        // RFC 20260715-nominal-class-identity — hand back the field's
        // type AS DECLARED. Unwrapping a `ClassRef` here would strip the
        // class name off every field holding an instance, and the next
        // member access off it would have no class to look a method up
        // in (`yield*` lifts its delegate iterator into exactly such a
        // field, then calls `.next()` on it). Structural consumers
        // resolve on their own.
        if mistyped_read(checker, (ast, &obj_ty), fields, name, ty) {
            checker.shadowed_reads.note_retyped(eid, ty);
            return Ok(Type::Any);
        }
        return Ok(ty.clone());
    }
    if let Some(t) = exotic_field_type(checker, ast, &obj_ty, name) {
        return Ok(t);
    }
    // Accessor reads (objlit `__getter_` slot + class
    // `accessor_getters` probe) — see the sibling's doc.
    if let Some(r) = crate::check_type_of_member_accessor::try_accessor_read(
        checker,
        ast,
        eid,
        &obj_ty,
        &resolved_obj_ty,
        name,
    ) {
        return r;
    }
    /* Built-in `Promise<T>.value` returns T. The parser
     * desugars `await p` to `p.value`, so this Member-access
     * rule is the entire `await` typing for built-in promises.
     * ssa_lower's matching arm suspends the async frame on the
     * cell and reads the value word only once it has settled.
     * The user-class Promise pattern keeps working since
     * Type::Object structs go through the field-lookup branch
     * above. */
    if let Type::Promise(inner) = &obj_ty
        && name == "value"
    {
        return Ok((**inner).clone());
    }
    /* P10.4 — `await e` on non-Promise e per ES spec:
     * conceptually `Promise.resolve(e)` is constructed and
     * its resolved value is yielded — which for any
     * non-thenable e collapses to e itchecker. The parser
     * desugars `await e` to `e.value`; this arm treats
     * `.value` as identity for the types that can never
     * carry a real `value` field of their own (primitives
     * + the built-in heap container types). The Promise
     * arm above takes precedence for actual Promise<T>;
     * the user-struct field-lookup arm below takes
     * precedence for declared `{ value: T }` Struct
     * shapes. Type::Object("Symbol" / etc.), Type::Class
     * and Type::Struct intentionally fall through —
     * those CAN have a real `.value` member. */
    if name == "value"
        && matches!(
            obj_ty,
            Type::Number | Type::String | Type::Boolean | Type::Array(_) | Type::BigInt
        )
    {
        return Ok(obj_ty);
    }
    if let Some(t) = value_face::class_method(checker, ast, eid, &obj_ty, name) {
        return Ok(t);
    }
    // Structural families (Array / Map / Date / ...) read the resolved
    // shape — a class instance reaches its struct's members too.
    if let Some(r) = try_family_dispatch(&resolved_obj_ty, name) {
        return r;
    }
    // Iterator-helper fallback face — a §27.1.4 helper name on an
    // iterator-by-construction receiver (generator class / extends-
    // Iterator heir / MapIter / ArrIter) answers Any and rides the
    // any-lane method dispatcher. Keys on the UNRESOLVED obj_ty:
    // resolution flattens ClassRef to its Struct and loses the name.
    if let Some(r) = crate::check_type_of_member_iterator::try_match(&obj_ty, name, ast) {
        return r;
    }
    // Every other `(obj_ty, name)` shape has already been
    // matched by one of the per-type-family `try_match`
    // siblings inside [`try_family_dispatch`] (chunks
    // 191-206). Anything reaching this point is genuinely
    // unknown for the obj_ty — emit a typecheck error.
    crate::check_type_of_member_terminal_miss::answer(
        ast,
        obj,
        name,
        &obj_ty,
        &crate::check_type_of_member_terminal_miss::MissFacts {
            lenient_missing,
            spec_body: checker.checking_spec_body,
            declared_private: checker.declared_privates.contains(name),
        },
    )
}

/// Whether a read of the declared member `name` (type `ty`) of a struct
/// with `fields` may meet a value of another type: an any-lane write of
/// the program parks a value its slot cannot spell in the sidecar, and
/// the read answers it (§10.1.8.1), so the read is `any` and its
/// consumers take the any lane — an annotated binding casts it
/// (checked), an inferred one holds it as it is. An `any` member needs
/// nothing; an optional `number` member keeps its own lane, the f64
/// slot's sentinel read boxed (`shadow_read`). A `bigint` member is a
/// primitive too and is retyped the same way, and so is an object,
/// array or function member of an object literal's type that a store of
/// the program names (`ShadowedNames::heap_member_mistypes`): its slot
/// keeps the cell it was built with while the store's value waits in the
/// sidecar. Any other member of a heap type keeps the read's checked
/// conversion. A receiver of a class type meets only the stores keyed by
/// a class whose instances it may hold (`shadow_names::classed`).
fn mistyped_read(
    checker: &mut Checker,
    (ast, recv): (&Ast, &Type),
    fields: &crate::check::StructFields,
    name: &str,
    ty: &Type,
) -> bool {
    let scalar = |t: &Type| {
        matches!(
            t,
            Type::Number | Type::String | Type::Boolean | Type::BigInt | Type::Literal(_)
        )
    };
    use crate::ast::named_prop_census::shadow_names::SlotKind;
    if SlotKind::objlit_heap_member(recv, name) {
        return checker.shadowed_reads.retypes_heap(recv, name);
    }
    let scalar = scalar(ty) || matches!(ty, Type::Nullable(t, _) if scalar(t));
    if !scalar {
        return false;
    }
    let slot = SlotKind::of_member(ty);
    let optional_number = matches!(ty, Type::Nullable(n, _) if **n == Type::Number)
        && fields.optional().iter().any(|k| *k == *name);
    if optional_number {
        return false;
    }
    match crate::ast::named_prop_census::shadow_names::classed::key(ast, Some(recv)) {
        Some(c) => (checker.shadowed_reads).retypes_in((name, slot), c, &ast.class_parents),
        None => checker.shadowed_reads.retypes(name, slot),
    }
}

/// A declared field of a class on an exotic chain is an own property of
/// the builtin cell, not a layout slot (`Ast::exotic_fields`): a read
/// through a receiver of the class takes its annotated primitive type,
/// which the lowering casts the property's value into; any other type
/// leaves the read `any`.
fn exotic_field_type(checker: &Checker, ast: &Ast, obj_ty: &Type, name: &str) -> Option<Type> {
    let Type::ClassRef(c) = obj_ty else {
        return None;
    };
    let ann = crate::ast::desugar_classes_exotic_fields::field_ann(ast, c, name)?;
    let t = crate::check_type_ann::resolve_type_ann_field(
        ann,
        &checker.aliases,
        &[],
        &checker.generic_alias_decls,
    )?;
    matches!(t, Type::Number | Type::String | Type::Boolean).then_some(t)
}
