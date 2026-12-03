//! `x++` / `--x`: the update expression's target and answer. Moved
//! out of [`crate::check_type_of_misc`].

use std::collections::HashMap;

use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::{Checker, DiagPush, FnSlot, Type};

pub(crate) fn check_post_incr(
    checker: &mut Checker,
    ast: &Ast,
    target: ExprId,
) -> Result<Type, String> {
    // G2.5 — `globalThis.x++` is a member store in update-expression
    // clothing; same builtin-name gate as the assign / delete arms.
    match ast.get_expr(target) {
        crate::ast::Expr::Member { obj, name } => {
            crate::check_type_of_assign::reject_globalthis_mutation(
                checker,
                ast,
                *obj,
                Some(name.as_str()),
            )?;
            // RFC 20260915 #8 — a lifted `const` / `using` field.
            crate::check_assign_target::reject_const_lifted_update(checker, ast, target)?;
        }
        crate::ast::Expr::Index { obj, index } => {
            crate::check_type_of_assign::reject_globalthis_mutation(
                checker,
                ast,
                *obj,
                crate::check_type_of_assign::literal_index_key(ast, *index),
            )?;
        }
        _ => {}
    }
    let ty = checker.type_of(ast, target)?;
    // a bigint `const` stepped where it is declared has no lane yet
    // (§9.1.1.1.5 throws once the step is stored back); a write from a
    // nested function is rewritten to that throw before the checker runs
    if ty == Type::BigInt
        && let crate::ast::Expr::Ident(n) = ast.get_expr(target)
        && checker.lookup(n).is_some_and(|i| !i.mutable)
    {
        return Err("post-increment requires a number target, got BigInt".to_string());
    }
    // RFC 20260730-undeclared-ident, write position — §13.4.4.1 step 1
    // is GetValue on the target, so an update expression over an
    // unresolvable name raises the READ-side ReferenceError before any
    // write happens. The type_of above marked the target; keep the mark
    // (the post-incr lowering lane consults it by target eid and emits
    // the throw) and answer Any — the value lane past the throw is
    // unreachable.
    if checker.undeclared_reads.contains_key(&target) {
        return Ok(Type::Any);
    }
    if let Some(view) = ast.asserted_targets.get(&target)
        && let Some(t) = through_view(checker, ast, target, view, &ty)
    {
        return Ok(t);
    }
    // ES §13.4.4.1 step 1 is ToNumeric, so an update expression is
    // legal over any value — `"5"++` is 6, `true++` is 2. The typed
    // lane still demands a Number because it adds one at the slot's
    // own width with no coercion in between; an `any` slot carries
    // the coercion into the runtime step and answers `any` (the
    // result is a Number or, for a BigInt operand, a BigInt).
    // A `bigint` name or property steps as a BigInt (ToNumeric hands it
    // back as it is); a property the program can redefine as an
    // accessor or shadow with a value of another type answers `any`. A
    // bigint element has no lane yet.
    match (ty, ast.get_expr(target)) {
        (Type::Number, _) => Ok(Type::Number),
        (Type::Any, _) => Ok(Type::Any),
        (Type::BigInt, Expr::Member { obj, name }) if redefinable(checker, ast, *obj, name) => {
            Ok(Type::Any)
        }
        (Type::BigInt, Expr::Ident(_) | Expr::UndefSlot(_) | Expr::Member { .. }) => {
            Ok(Type::BigInt)
        }
        (other, _) => Err(format!(
            "post-increment requires a number target, got {other:?}"
        )),
    }
}

/// Whether a `bigint` property `name` can answer a value of another
/// type: a definer of the program can make it an accessor, or an
/// any-lane write can shadow its slot. A receiver of a class type
/// meets only the stores keyed by a class whose instances it may hold,
/// as a read of the field does.
fn redefinable(checker: &mut Checker, ast: &Ast, obj: ExprId, name: &str) -> bool {
    use crate::ast::named_prop_census::shadow_names::{SlotKind, classed};
    if ast.accessor_field_names.may(name) {
        return true;
    }
    let recv = checker.expr_types.get(&obj).cloned();
    match classed::key(ast, recv.as_ref()) {
        Some(c) => {
            (checker.shadowed_reads).retypes_in((name, SlotKind::Other), c, &ast.class_parents)
        }
        None => checker.shadowed_reads.retypes(name, SlotKind::Other),
    }
}

/// An update through an assertion (`(k as any)++`, `(k as unknown as
/// number)++`). tsc checks the operand at the outermost asserted type,
/// which must be `any`, `number` or `bigint`; the step is the
/// operand's own (§13.4.4.1 converts nothing before ToNumeric). A
/// mutable name of another type then holds the stepped number: the
/// update answers `any`, which widens the binding to hold an `any`
/// value from its declaration (`let_widen`), as `(k as any) = 1`
/// does; [`refuse_unwidened`] refuses the update when the widen did
/// not reach it. `None` leaves the operand's own type to decide.
fn through_view(
    checker: &mut Checker,
    ast: &Ast,
    target: ExprId,
    view: &str,
    ty: &Type,
) -> Option<Type> {
    // tsc refuses any other asserted type (2356; 2571 for `unknown`,
    // which the resolver reads as `any`): the operand's own type
    // decides then
    let (aliases, generic) = (&checker.aliases, &checker.generic_alias_decls);
    let asserted = crate::check_type_ann::resolve_type_ann_full(view, aliases, &[], generic);
    if view == kw::UNKNOWN || !matches!(asserted, Some(Type::Any | Type::Number | Type::BigInt)) {
        return None;
    }
    if matches!(ty, Type::Number | Type::Any | Type::BigInt) {
        return None;
    }
    let Expr::Ident(name) = ast.get_expr(target) else {
        return step_field(checker, ast, target, ty);
    };
    // a function body reaches a top-level binding as a global
    let init = match checker.lookup(name) {
        Some(i) if i.mutable => match i.decl {
            Some(FnSlot::Let(init)) => init,
            _ => return step_param(checker, ast, name, ty),
        },
        Some(_) => return None,
        None => ast.stmts.iter().find_map(|s| match s {
            Stmt::LetDecl {
                name: n,
                mutable: true,
                init,
                ..
            } if n == name => Some(*init),
            _ => None,
        })?,
    };
    (checker.held_any.stepped_views).insert(target, (init, ty.clone()));
    Some(Type::Any)
}

/// [`through_view`] on a `string` or `boolean` property (`(o.s as
/// any)++`): a typed slot of that kind has no lane that holds the
/// stepped number, so its [[Set]] parks the number beside the slot and
/// the object keeps its layout and its identity wherever it flows. On
/// an instance of a class ([`stepped_class`]) the census keys the store
/// by the class, so only the reads through a class type that may hold
/// such an instance type `any`, the update's own target among them,
/// which then steps through the any lane. Any other receiver is read
/// as an `any` one by the next check (`(o as any).s++`,
/// `check_entry::view_writes`), and the census has every typed read of
/// a field of that name test for the number.
fn step_field(checker: &mut Checker, ast: &Ast, target: ExprId, ty: &Type) -> Option<Type> {
    if !matches!(ty, Type::String | Type::Boolean) {
        return None;
    }
    let Expr::Member { obj, name } = ast.get_expr(target) else {
        return None;
    };
    if accessor_may_serve(ast, name) {
        return None;
    }
    if stepped_class(ast, &checker.expr_types, *obj, name).is_none() {
        checker.held_any.stepped_fields.insert(target);
    }
    Some(Type::Any)
}

/// The class an update through an assertion keys its store by: the
/// receiver `obj` is an instance of a class the census keys stores by
/// (`shadow_names::classed::key`), and the stepped field `name` is
/// declared `string` or `boolean`, which no accessor of the program
/// may serve. The census reads the update the same way
/// (`write_hit::typed_store`).
pub(crate) fn stepped_class<'t>(
    ast: &Ast,
    expr_types: &'t HashMap<ExprId, Type>,
    obj: ExprId,
    name: &str,
) -> Option<&'t str> {
    use crate::ast::named_prop_census::shadow_names::classed;
    let class = classed::key(ast, expr_types.get(&obj))?;
    let ann = crate::ast_throw_info::class_field_ann(ast, expr_types, obj, name)?;
    let stepped = matches!(ann.as_str(), kw::STRING | kw::BOOLEAN);
    (stepped && !accessor_may_serve(ast, name)).then_some(class)
}

/// Whether an accessor of the program may serve the property `name`:
/// the stepped number would reach a setter whose parameter is checked
/// at its annotation, and the field that setter stores to would keep
/// its typed reads, so such an update keeps its refusal.
fn accessor_may_serve(ast: &Ast, name: &str) -> bool {
    crate::ast::accessor_lookup::accessor_named(ast, name) || ast.accessor_field_names.may(name)
}

/// [`through_view`] on a parameter `name` of the function being checked
/// whose type is `string` or `boolean`: the next round declares it
/// holding an `any` value from the function's entry, as a `let` of that
/// type holds one, and the signature keeps its type. A parameter of
/// another type, or one a closure reaches as a capture, is left to the
/// operand's own type.
fn step_param(checker: &mut Checker, ast: &Ast, name: &str, ty: &Type) -> Option<Type> {
    if !matches!(ty, Type::String | Type::Boolean) {
        return None;
    }
    let owner = checker.ret_owner.clone()?;
    match checker.lookup_with_depth(name) {
        Some((info, 0)) if !info.captured => {}
        _ => return None,
    }
    let declares = ast.stmts.iter().any(|s| {
        matches!(s, Stmt::FnDecl { name: f, params, .. }
            if *f == owner && params.iter().any(|p| p.name == name))
    });
    if !declares {
        return None;
    }
    (checker.held_any.stepped_params).insert((owner, name.to_string()));
    Some(Type::Any)
}

/// Refuse, after the last run, each update [`through_view`] took whose
/// binding the widen did not turn into one holding an `any` value: one
/// whose annotation the mark leaves as it is (an array, a `Map`, a
/// `string | null`), or one the walk does not reach. A widened binding
/// types `any` in the last run and is not seen here, except one of an
/// object, a class or a function type (or `T | null` of one), which
/// keeps its type and holds the box (`check_stmt_let_decl::held_any`).
pub(crate) fn refuse_unwidened(checker: &mut Checker) {
    let mut refused: Vec<_> = (checker.held_any.stepped_views.iter())
        .filter(|(_, (init, ty))| {
            let inner = match ty {
                Type::Nullable(t, _) => &**t,
                t => t,
            };
            let held = matches!(
                inner,
                Type::Struct(_) | Type::ClassRef(_) | Type::Function(..)
            );
            !(held && checker.cross_type_widened.contains(init))
        })
        .map(|(target, (_, ty))| (*target, ty.clone()))
        .collect();
    refused.sort_by_key(|(target, _)| target.0);
    for (_, ty) in refused {
        let msg = format!("post-increment requires a number target, got {ty:?}");
        checker.errors.push_err(msg);
    }
}

/// Hand the parameters the last round declared holding an `any` value to
/// the lowering, and refuse each update [`step_param`] took only after
/// that round (a specialization's body is checked once): its parameter
/// keeps its own type.
pub(crate) fn hand_over_params(checker: &mut Checker, owned_ast: &mut Ast) {
    let held = &checker.held_any;
    let mut late: Vec<_> = (held.stepped_params.difference(&held.settled_params))
        .cloned()
        .collect();
    late.sort();
    (owned_ast.held_any_params).extend(held.settled_params.iter().cloned());
    let held = &mut checker.held_any;
    held.stepped_params.clone_from(&held.settled_params);
    for (f, p) in late {
        let msg = format!("post-increment requires a number target: parameter `{p}` of `{f}`");
        checker.errors.push_err(msg);
    }
}
