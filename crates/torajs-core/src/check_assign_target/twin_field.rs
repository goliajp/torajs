//! A slot holding a call the any-widen lane retargeted to a
//! generator's all-`any` twin: a generator's local (`const it =
//! g(anyv)`, the delegate of `yield* g(anyv)`) or the return of a
//! function whose return type was sniffed (`function mk() { return
//! g(anyv) }`).
//!
//! The desugar typed the slot by the callee's declared iterator class,
//! `__Gen_<g>`, before any call was checked; the call answers the
//! twin's own class, which that slot does not hold. The slot is asked
//! to take the twin's class instead (`ast::twin_field_request`,
//! `ast::twin_ret_request`), and the driver compiles the program again
//! with the request seeded, so the slot stays typed. The two classes
//! are siblings: a slot that meets both, the twin's instance and an
//! instance of the original's class no direct call made (a binding, a
//! conditional choosing between the two), is asked to be `any`.

use crate::ast::desugar_generators_any_twin::{
    either_field_request, either_ret_request, twin_classes, twin_field_request, twin_iter_class,
    twin_param_request, twin_ret_request,
};
use crate::ast::{Ast, BinOp, Expr, ExprId, Stmt};
use crate::check::{Checker, Type};
use std::collections::HashMap;

/// A slot the request typed as the twin's iterator class takes the
/// twin's instance from a direct call stored into it in every run, also
/// one that has not yet found the argument that asked for the twin (an
/// element `num_width::hidden_any` reads as `any` only from a later
/// round). The twin binds any argument as passed, so the call keeps its
/// meaning, and the slot keeps one class.
pub(crate) fn bind_twin_call(checker: &mut Checker, ast: &Ast, slot_ty: &Type, value: ExprId) {
    let Type::ClassRef(declared) = slot_ty else {
        return;
    };
    let Expr::Call { callee, .. } = ast.get_expr(value) else {
        return;
    };
    let Expr::Ident(g) = ast.get_expr(*callee) else {
        return;
    };
    let ours = (ast.generator_factory_classes.get(g))
        .and_then(|class| twin_iter_class(class))
        .is_some_and(|twin| twin == *declared);
    if ours && crate::ast::minted_generator_any_twin(ast, g).is_some() {
        (checker.any_widen_mono_sites)
            .entry(value)
            .or_insert_with(|| (g.clone(), Vec::new()));
    }
}

/// Whether `value` chooses between a generator's iterator and its
/// twin's: a conditional, a logical `||` / `&&` / `??` or a comma
/// expression, however nested, whose result operands carry both
/// classes. It joins to `any`, which the slot of either class cannot
/// hold. `types` is the checker's expression table.
pub(crate) fn twin_join(types: &HashMap<ExprId, Type>, ast: &Ast, value: ExprId) -> bool {
    let mut operands = Vec::new();
    result_operands(ast, value, &mut operands);
    let classes: Vec<&str> = (operands.iter())
        .filter_map(|e| match types.get(e)? {
            Type::ClassRef(c) => Some(c.as_str()),
            Type::Nullable(t, _) => match &**t {
                Type::ClassRef(c) => Some(c.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    (classes.iter().enumerate()).any(|(i, a)| (classes[i + 1..].iter()).any(|b| twin_classes(a, b)))
}

/// The operands `e` can answer with: the branches of a conditional, the
/// operands of a logical `||` / `&&` / `??` and the last of a comma
/// expression, however nested.
pub(crate) fn result_operands(ast: &Ast, e: ExprId, out: &mut Vec<ExprId>) {
    match ast.get_expr(e) {
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => {
            result_operands(ast, *then_branch, out);
            result_operands(ast, *else_branch, out);
        }
        Expr::BinOp {
            op: BinOp::LOr | BinOp::LAnd,
            left,
            right,
        }
        | Expr::Nullish {
            lhs: left,
            rhs: right,
        } => {
            result_operands(ast, *left, out);
            result_operands(ast, *right, out);
        }
        Expr::Sequence { right, .. } => result_operands(ast, *right, out),
        _ => out.push(e),
    }
}

/// Which request a slot declared `declared` asks for, handed `value`
/// typed `value_ty`: `Some(false)` for the twin's class, `Some(true)`
/// for `any`.
fn asked(
    checker: &Checker,
    ast: &Ast,
    declared: &Type,
    value: ExprId,
    value_ty: &Type,
) -> Option<bool> {
    let Type::ClassRef(declared) = declared else {
        return None;
    };
    // only a slot typed by an iterator class can be retyped; a class
    // the program wrote keeps its type and takes the join as `any`
    if !ast
        .generator_factory_classes
        .values()
        .any(|c| c == declared)
    {
        return None;
    }
    if twin_join(&checker.expr_types, ast, value) {
        return Some(true);
    }
    let Type::ClassRef(value) = value_ty else {
        return None;
    };
    if twin_iter_class(declared).as_deref() == Some(value.as_str()) {
        Some(false)
    } else {
        (twin_iter_class(value).as_deref() == Some(declared.as_str())).then_some(true)
    }
}

/// Whether storing `value` (typed `value_ty`) into `field` (declared
/// `field_ty`) of iterator class `obj` asked for the twin's class or
/// for an `any` field: true leaves the store to the next compile. A
/// request already seeded that still meets the other class here is a
/// real mismatch.
pub(super) fn asks_twin_field(
    checker: &mut Checker,
    ast: &Ast,
    obj: &Type,
    (field, field_ty): (&str, &Type),
    (value, value_ty): (ExprId, &Type),
) -> bool {
    let Type::ClassRef(class) = obj else {
        return false;
    };
    if !ast.generator_factory_classes.values().any(|c| c == class) {
        return false;
    }
    let key = match asked(checker, ast, field_ty, value, value_ty) {
        Some(false) => twin_field_request(class, field),
        Some(true) => either_field_request(class, field),
        None => return false,
    };
    request(checker, ast, key)
}

/// The same for `return value` from the function being checked,
/// declared `ret_ty`: only a sniffed return takes the request
/// (`ast_desugar_implicit_generics`), so one written out stays a real
/// mismatch after the next compile.
pub(crate) fn asks_twin_ret(
    checker: &mut Checker,
    ast: &Ast,
    ret_ty: &Type,
    value: ExprId,
    value_ty: &Type,
) -> bool {
    let Some(owner) = checker.ret_owner.clone() else {
        return false;
    };
    let key = match asked(checker, ast, ret_ty, value, value_ty) {
        Some(false) => twin_ret_request(&owner),
        Some(true) => either_ret_request(&owner),
        None => return false,
    };
    request(checker, ast, key)
}

/// The same for `recv[i] = value` into an element typed `elem` of an
/// array a function received through parameter `recv`, left
/// unannotated (its type parameter took the caller's array of
/// iterators): the parameter is asked to be `any`
/// (`ast::twin_param_request`), so the store keeps the value as it is.
/// A store into a parameter-free array is left to the other
/// containers' widening.
pub(super) fn asks_twin_param(
    checker: &mut Checker,
    ast: &Ast,
    recv: ExprId,
    elem: &Type,
    (value, value_ty): (ExprId, &Type),
) -> bool {
    let Type::ClassRef(declared) = elem else {
        return false;
    };
    if !ast
        .generator_factory_classes
        .values()
        .any(|c| c == declared)
    {
        return false;
    }
    let meets = match value_ty {
        Type::ClassRef(v) => twin_classes(v, declared),
        _ => twin_join(&checker.expr_types, ast, value),
    };
    let Expr::Ident(recv) = ast.get_expr(recv) else {
        return false;
    };
    let Some(owner) = checker.ret_owner.clone() else {
        return false;
    };
    // a specialization `f$$_<args>` is checked under its own name
    let base = owner.split("$$").next().unwrap_or(&owner);
    let index = ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name,
            type_params,
            params,
            ..
        } if name == base => params.iter().position(|p| {
            &p.name == recv
                && (p.type_ann.as_ref())
                    .is_some_and(|t| t.starts_with("__T") && type_params.contains(t))
        }),
        _ => None,
    });
    match index {
        Some(i) if meets => request(checker, ast, twin_param_request(base, i)),
        _ => false,
    }
}

fn request(checker: &mut Checker, ast: &Ast, key: String) -> bool {
    if ast.generator_twin_requests.contains(&key) {
        return false;
    }
    checker.twin_field_requests.insert(key);
    true
}
