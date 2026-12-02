//! The type a read of a held `any` value has for the TypeScript rules.
//!
//! A binding that holds an `any` value (`super`, and the scalar form in
//! `super::super::any_scalar_slot`) types its reads `any` where the
//! lowering has to take the any lanes, but its declaration still says
//! what the program may do with it: tsc refuses `const s: string = n`
//! for `n: number` whatever `n` holds at run time. Such a refusal has no
//! runtime semantics, so it stays a compile-time error. [`face`] answers
//! the declared type of a read, and what an operator, a member read or
//! a call makes of one; the checks that compare a value with a slot ask
//! it whenever the value is typed `any`. A call of a function a
//! declaration file types has the declared return type the same way
//! (`super::declared_face`).

use super::face_class::member_face;
use crate::ast::{Ast, BinOp, Expr, ExprId, UnaryOp};
use crate::check::{Checker, DiagPush, Type};

/// The type `eid` has for the TypeScript rules when the checker typed it
/// `any` only because it reads a held value; `None` when it has no other.
pub(crate) fn face(c: &Checker, ast: &Ast, eid: ExprId) -> Option<Type> {
    let reads = &c.held_any.reads;
    let declared = !c.held_any.declared.is_empty();
    // a read typed before its scope was complete (the hoist pre-pass)
    // may have resolved to another binding and left a stale entry: only
    // a value the checker still types `any` reads a held one
    if (reads.is_empty() && !declared) || c.expr_types.get(&eid) != Some(&Type::Any) {
        return None;
    }
    if declared && let Some(t) = super::declared_face::call_face(c, ast, eid) {
        return Some(t);
    }
    if let Some(t) = reads.get(&eid) {
        return Some(t.clone());
    }
    match ast.get_expr(eid) {
        Expr::BinOp { op, left, right } => binary(c, ast, *op, (*left, *right)),
        Expr::Unary {
            op: op @ (UnaryOp::Neg | UnaryOp::Plus | UnaryOp::BitNot),
            expr,
        } => face(c, ast, *expr).map(|t| match (op, t) {
            (UnaryOp::Neg | UnaryOp::BitNot, Type::BigInt) => Type::BigInt,
            _ => Type::Number,
        }),
        Expr::Member { obj, .. } if ast.await_value_reads.contains(&eid) => {
            super::family::settled(face(c, ast, *obj)?)
        }
        Expr::Member { obj, name } => member_face(c, ast, &face(c, ast, *obj)?, name),
        Expr::Index { obj, index } => match face(c, ast, *obj)? {
            Type::Array(el) if c.expr_types.get(index) == Some(&Type::Number) => Some(*el),
            _ => None,
        },
        Expr::Call { callee, args } => {
            match super::face_class::callee_face(c, ast, *callee, args)?.0 {
                Type::Function(_, ret) => Some(*ret),
                _ => None,
            }
        }
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => {
            let (a, b) = sides(c, ast, (*then_branch, *else_branch))?;
            (a == b).then_some(a)
        }
        _ => None,
    }
}

/// A nullable heap type's member is read off the value it holds when it
/// holds one: the receiver's narrowing is the checker's, not the face's.
pub(super) fn heap_value(t: &Type) -> &Type {
    match t {
        Type::Nullable(t, _) if super::family::heap_family(t) => t,
        t => t,
    }
}

/// Both operands' types, when at least one of them has a [`face`].
fn sides(c: &Checker, ast: &Ast, (l, r): (ExprId, ExprId)) -> Option<(Type, Type)> {
    let (fl, fr) = (face(c, ast, l), face(c, ast, r));
    if fl.is_none() && fr.is_none() {
        return None;
    }
    let l = fl.or_else(|| c.expr_types.get(&l).cloned())?;
    let r = fr.or_else(|| c.expr_types.get(&r).cloned())?;
    Some((l, r))
}

/// What `l op r` types as for the TypeScript rules (§13.15.3: `+` with
/// a string operand concatenates, the other arithmetic operators answer
/// a number).
fn binary(c: &Checker, ast: &Ast, op: BinOp, operands: (ExprId, ExprId)) -> Option<Type> {
    let (l, r) = sides(c, ast, operands)?;
    let numbers = l == Type::Number && r == Type::Number;
    // a bigint pair stays in the BigInt domain, except `>>>` (§6.1.6.2.11)
    let bigints = (l == Type::BigInt && r == Type::BigInt).then_some(Type::BigInt);
    match op {
        BinOp::Add if l == Type::String || r == Type::String => Some(Type::String),
        BinOp::UShr => numbers.then_some(Type::Number),
        BinOp::Add
        | BinOp::Sub
        | BinOp::Mul
        | BinOp::Div
        | BinOp::Mod
        | BinOp::Pow
        | BinOp::BitAnd
        | BinOp::BitOr
        | BinOp::BitXor
        | BinOp::Shl
        | BinOp::Shr => numbers.then_some(Type::Number).or(bigints),
        _ => None,
    }
}

/// The [`face`] of `eid` when it does not fit `slot`.
pub(crate) fn refused(c: &Checker, ast: &Ast, eid: ExprId, slot: &Type) -> Option<Type> {
    let f = face(c, ast, eid)?;
    let fits = crate::check_assignable::is_assignable_to_resolved(
        slot,
        &f,
        &c.class_structs,
        &c.aliases,
        &c.generic_alias_decls,
    );
    (!fits).then_some(f)
}

/// The argument `i` of a call, `arg`: refused when its [`face`] does not
/// fit the parameter type `param`.
pub(crate) fn check_arg(
    c: &Checker,
    ast: &Ast,
    (i, arg): (usize, ExprId),
    param: &Type,
) -> Result<(), String> {
    match refused(c, ast, arg, param) {
        Some(f) => Err(format!("argument {i}: expected {param:?}, got {f:?}")),
        None => Ok(()),
    }
}

/// A member `name` read through `obj`, a read of a held value: the
/// member must exist on the declared type, as on a typed receiver
/// (`n.toUpperCase()` with `n: number` is refused).
pub(crate) fn check_receiver(
    c: &Checker,
    ast: &Ast,
    (obj, name): (ExprId, &str),
    lenient_missing: bool,
) -> Result<(), String> {
    let f = match face(c, ast, obj) {
        Some(f @ (Type::Number | Type::String | Type::Boolean)) => f,
        Some(f) if super::family::heap_family(&f) => f,
        Some(f) => {
            let read = (obj, name);
            return super::face_class::check_receiver(c, ast, read, &f, lenient_missing);
        }
        None => return Ok(()),
    };
    let shadowed = !c.proto_shadow.is_empty()
        && crate::builtin_proto_shadow::family_of(&f)
            .is_some_and(|family| c.proto_shadow.shadows(family, name));
    if (name == "value" && !super::family::heap_family(&f)) || shadowed {
        return Ok(());
    }
    match crate::check_type_of_member::try_family_dispatch(&f, name) {
        Some(r) => r.map(|_| ()),
        None => crate::check_type_of_member_terminal_miss::answer(
            ast,
            &obj,
            name,
            &f,
            &crate::check_type_of_member_terminal_miss::MissFacts {
                lenient_missing,
                spec_body: c.checking_spec_body,
                declared_private: c.declared_privates.contains(name),
            },
        )
        .map(|_| ()),
    }
}

/// [`check_receiver`] for a method call `callee` on a binding, or on
/// what a method call through a heap-typed one answers
/// (`d.getTime().toUpperCase()`), whose routes may answer from the
/// callee's syntax without reading the member: the receiver is typed
/// here first, which records its face.
pub(crate) fn check_method_receiver(
    c: &mut Checker,
    ast: &Ast,
    callee: ExprId,
) -> Result<(), String> {
    let Expr::Member { obj, name } = ast.get_expr(callee) else {
        return Ok(());
    };
    let held = match ast.get_expr(*obj) {
        Expr::Ident(n) if c.held_any.scalars && names_held(c, n) => true,
        Expr::Call { callee: m, .. } => {
            matches!(ast.get_expr(*m), Expr::Member { obj: o, .. } if heap_base(c, ast, *o))
        }
        _ => heap_base(c, ast, *obj),
    };
    // as the `patched_method` route does, a receiver this cannot type
    // is left to the route that reads the member
    if !held || !matches!(c.type_of(ast, *obj), Ok(Type::Any)) {
        return Ok(());
    }
    check_receiver(c, ast, (*obj, name), false)
}

/// Whether `name` resolves to a binding whose reads have a [`face`]:
/// any other receiver (a builtin global such as `Error` or `fetch`, a
/// synthesized name) is not typed here.
fn names_held(c: &Checker, name: &str) -> bool {
    match c.scopes.iter().rev().find_map(|s| s.get(name)) {
        Some(info) => info.held_decl.is_some(),
        None => c.held_any.scalar_globals.contains_key(name),
    }
}

/// Whether `e` reads a held value of a heap type (`super::family`): a
/// binding that holds one, an element of an array binding whose literal
/// kept its `any` elements (`super::family::held_elem_of`), or an
/// assertion to such a type, which holds the box when it asserts an
/// `any` value.
fn heap_base(c: &Checker, ast: &Ast, e: ExprId) -> bool {
    match ast.get_expr(e) {
        Expr::Ident(n) => holds_heap(c, n),
        Expr::Index { obj, .. } => super::family::held_elem_of(c, ast, *obj).is_some(),
        Expr::As { ty_ann, .. } => {
            let (al, gd) = (&c.aliases, &c.generic_alias_decls);
            crate::check_type_ann::resolve_type_ann_full(ty_ann, al, &[], gd)
                .is_some_and(|t| super::family::heap_family(heap_value(&t)))
        }
        _ => false,
    }
}

/// Whether `name` resolves to a binding of a heap type that holds an
/// `any` value (`super::family`).
fn holds_heap(c: &Checker, name: &str) -> bool {
    if !c.held_any.objects {
        return false;
    }
    let heap = |t: &Type| super::family::heap_family(heap_value(t));
    match c.scopes.iter().rev().find_map(|s| s.get(name)) {
        Some(info) => info.held_any && heap(&info.ty),
        None => c.held_any.globals.contains(name) && c.globals.get(name).is_some_and(heap),
    }
}

/// A `let` / `const` initializer `init` of a binding `name` declared
/// `ann`: refused when its [`face`] does not fit the annotation.
pub(crate) fn refuses_init(
    c: &mut Checker,
    ast: &Ast,
    name: &str,
    init: ExprId,
    ann: &Type,
) -> bool {
    let Some(f) = refused(c, ast, init, ann) else {
        return false;
    };
    c.errors.push_err(format!(
        "type mismatch on `{name}`: declared {ann:?}, init has {f:?}"
    ));
    true
}

/// A store of `value` (typed `value_ty`) into the binding `name`, whose
/// type is `slot`, or `held` when it holds a box: checked here when
/// either side has a type the checker's own does not show.
pub(crate) fn check_store(
    c: &Checker,
    ast: &Ast,
    name: &str,
    (slot, held): (&Type, Option<Type>),
    (value, value_ty): (ExprId, &Type),
) -> Result<(), String> {
    let f = face(c, ast, value);
    if held.is_none() && f.is_none() {
        return Ok(());
    }
    let slot = held.as_ref().unwrap_or(slot);
    let shown = f.as_ref().unwrap_or(value_ty);
    if crate::check_assignable::is_assignable_to_resolved(
        slot,
        shown,
        &c.class_structs,
        &c.aliases,
        &c.generic_alias_decls,
    ) {
        Ok(())
    } else {
        Err(format!(
            "type mismatch assigning to `{name}`: declared {slot:?}, value is {shown:?}"
        ))
    }
}
