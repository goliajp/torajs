//! An `any` argument for a fn-typed parameter of a generic function
//! (`const v = objs.f; first(v, 10)` against `first<T>(cb: (t: T) =>
//! T, x: T)`), the generic twin of the any-widen lane's plain-callee
//! case (`check_type_of_call::any_widen::any_into_heap_param`).
//!
//! So is an `any` argument for an object or array parameter
//! (`call<T>(o: J, t: T)` handed `o` of `any`, `J` an interface or an
//! object type): the box may hold a class instance, an object of
//! another layout, an array of another element kind or no object at
//! all, and a slot laid out as the parameter's type reads its fields at
//! that type's offsets. The instantiation takes the parameter as `any`
//! and reads the value as it is (§13.3.2.1).
//!
//! So is an `any` argument for a `number` / `string` / `boolean`
//! parameter (`gen<T>(x: number, t: T)` handed `"4"`): §10.2.1.3 binds
//! the parameter to the value passed, which a typed slot would convert.
//!
//! An `any` box carries a callable as its cell, whose typed entry was
//! compiled for the signature the function was written with, not the
//! one the parameter declares; only the cell's boxed entry takes any
//! signature. So neither parameter lane can take it: a `__fn(` slot
//! jumps into the cell header, and a `__cls(` slot calls the typed
//! entry with the declared argument widths. The instantiation such a
//! call names takes that parameter as `any` instead, and its body
//! calls through the boxed entry. Typed callers keep their own
//! instantiation.
//!
//! The marks ride the specialization key past the type arguments
//! (`__anyarg<i>`, and `__anyret` when the call types `any`, see
//! `check_type_of_call_generic_ident::any_fn_ret`), so they name their
//! own instance and never enter the type-variable substitution.

use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId, Param, Stmt};
use crate::check::{Checker, Type};
use crate::ssa_lower_generics_monomorph::Generics;

const MARK: &str = "__anyarg";
const RET_MARK: &str = "__anyret";

/// Append to the specialization key `key` of the generic call `eid` to
/// `name` its marks: `__anyarg<i>` per parameter [`takes_any`] admits
/// whose argument the checker typed `any`, then `__anyret` when the call
/// itself types `any`. A class factory is left out, since its chain
/// methods specialize under the same key.
pub(super) fn mark(
    key: &mut Vec<String>,
    ast: &Ast,
    eid: ExprId,
    name: &str,
    generics: &Generics,
    checker: &Checker,
) {
    let Expr::Call { callee, args } = ast.get_expr(eid) else {
        return;
    };
    let (Expr::Ident(n), Some(Type::Function(ptys, _))) =
        (ast.get_expr(*callee), checker.globals.get(name))
    else {
        return;
    };
    if n != name || name.starts_with("__new_") || !generics.contains_key(name) {
        return;
    }
    let len = key.len();
    key.extend(
        ptys.iter()
            .zip(args)
            .enumerate()
            .filter(|(_, (p, a))| checker.expr_types.get(a).is_some_and(|a| takes_any(p, a)))
            .map(|(i, _)| format!("{MARK}{i}")),
    );
    if key.len() > len && checker.widen_ret_any.contains(&eid) {
        key.push(RET_MARK.to_string());
    }
}

/// Whether a parameter typed `p` takes an argument typed `a` as `any`:
/// an `any` value for a function slot, an object one or an array one,
/// and an array of `any` values for an array slot of a declared element
/// type (a type variable binds `any` instead). A class slot is none: an
/// `any` value written into it is checked and copied into an instance
/// of the class, which this lane does not do.
///
/// So is an `any` value for a `number` / `string` / `boolean` slot: a
/// typed slot would convert it (ToNumber of `"4"`), where §10.2.1.3
/// binds the parameter to the value passed, so the instantiation takes
/// it as `any`, as the plain-callee lane's clone does
/// (`check_type_of_call::any_widen::any_into_heap_param`).
pub(crate) fn takes_any(p: &Type, a: &Type) -> bool {
    match (p, a) {
        (
            Type::Function(..)
            | Type::Struct(_)
            | Type::Array(_)
            | Type::Number
            | Type::String
            | Type::Boolean,
            Type::Any,
        ) => true,
        (Type::Array(pe), Type::Array(ae)) => {
            **ae == Type::Any && !matches!(**pe, Type::Any | Type::TypeVar(_))
        }
        _ => false,
    }
}

/// Widen the parameters (and the return) the marks in `key` name to
/// `any`, in the specialization's annotations and in its registered
/// signature. A type argument's annotation never takes a mark's
/// spelling, so the whole key is scanned. A mark counts the
/// caller-visible parameters ([`visible_params`]). A widened
/// parameter's default that is not a literal moves into the body as
/// the guard an `any` parameter's default is, and so does every
/// default after it ([`moved_defaults`]); their slots take `any` too.
pub(super) fn widen(c: &mut Checker, ast: &mut Ast, spec: &mut Stmt, key: &[String]) {
    let Stmt::FnDecl {
        name,
        params,
        return_type,
        body,
        ..
    } = spec
    else {
        return;
    };
    let mut sig = c.globals.get_mut(name.as_str());
    if key.iter().any(|m| m == RET_MARK) {
        *return_type = Some("any".to_string());
        if let Some(Type::Function(_, rty)) = sig.as_deref_mut() {
            **rty = Type::Any;
        }
    }
    let visible = visible_params(ast, name, params);
    let marked = marked_params(key, &visible);
    for &j in &marked {
        params[j].type_ann = Some("any".to_string());
    }
    let moved = moved_defaults(ast, name, params, &marked);
    crate::ast::apply_args_materialize::guard_widened_defaults(ast, params, body, &marked, &moved);
    if let Some(Type::Function(ptys, _)) = sig.as_deref_mut() {
        for j in marked.iter().chain(moved.iter().map(|(j, _)| j)) {
            if let Some(i) = visible.iter().position(|v| v == j)
                && let Some(t) = ptys.get_mut(i)
            {
                *t = Type::Any;
            }
        }
    }
}

/// The parameter indices the marks in `key` name.
fn marked_params(key: &[String], visible: &[usize]) -> Vec<usize> {
    key.iter()
        .filter_map(|m| m.strip_prefix(MARK)?.parse::<usize>().ok())
        .filter_map(|i| visible.get(i).copied())
        .collect()
}

/// The indices into `params` of the parameters a caller passes, in
/// order: past a lifted closure's `__env` head, and without the hidden
/// `__torajs_argv` slot the caller-visible signature leaves out
/// (`check_stmt_fn_decl::argv_slot_hidden_in`). Signature index `i`
/// is parameter `visible[i]`.
pub(crate) fn visible_params(ast: &Ast, fn_name: &str, params: &[Param]) -> Vec<usize> {
    let head = usize::from(params.first().is_some_and(|p| p.name == "__env"));
    let hidden = crate::check_stmt_fn_decl::argv_slot_hidden_in(ast, fn_name, &params[head..]);
    (head..params.len())
        .filter(|&j| !(hidden && params[j].name == "__torajs_argv"))
        .collect()
}

/// The defaults that move into the body of an instantiation taking
/// the `marked` parameters as `any`, with their parameter indices: from
/// the first marked parameter whose default is not a literal
/// ([`first_moved`]), that default and every later one, since a
/// default the caller evaluates runs before the guards do (§10.2.11
/// evaluates them in parameter order). A marked parameter's literal
/// default stays with the caller, which binds it for a run-time
/// `undefined` too (`apply_runtime_dflt_lits`) and has nothing to
/// order. A default the body cannot run ([`movable`]) stays with the
/// caller, whose scope it was written for. Every caller of the
/// instantiation gets the same answer, so [`unpad_moved_defaults`]
/// finds the slots the guards read.
pub(crate) fn moved_defaults(
    ast: &Ast,
    fn_name: &str,
    params: &[Param],
    marked: &[usize],
) -> Vec<(usize, ExprId)> {
    let Some(from) = first_moved(ast, params, marked) else {
        return Vec::new();
    };
    let nested = fn_name.starts_with("__nested_") || fn_name.starts_with("__closure_");
    (params.iter().enumerate().skip(from))
        .filter(|(_, p)| runs_default(ast, p))
        .filter_map(|(pi, p)| {
            let prior: Vec<&str> = params[..pi].iter().map(|q| q.name.as_str()).collect();
            let d = p.default?;
            movable(ast, d, nested, &prior).then_some((pi, d))
        })
        .collect()
}

/// The first marked parameter whose default only the body can run.
fn first_moved(ast: &Ast, params: &[Param], marked: &[usize]) -> Option<usize> {
    use crate::ssa_lower_boxed_entry::DfltLit;
    (0..params.len()).find(|&j| {
        marked.contains(&j)
            && runs_default(ast, &params[j])
            && params[j]
                .default
                .is_some_and(|d| DfltLit::of_default(ast, d).is_none())
    })
}

/// Whether `p` carries a default that runs: not an absent one (the
/// `undefined` pad or an optional slot's sentinel), not the generator
/// resume slot's.
fn runs_default(ast: &Ast, p: &Param) -> bool {
    use crate::ast::apply_args_materialize::is_absent_default;
    p.default
        .is_some_and(|d| p.name != "__yield_arg" && !is_absent_default(ast, d))
}

/// Whether the default `d` can run in the body's guard and read there
/// what it reads in the parameter list: a literal, an operator, a call,
/// a read or a write over such parts, and a lifted function literal
/// (an IIFE, the default-TDZ throw) whose captures qualify as names.
/// A name qualifies when it is a prior parameter or the function's own
/// `arguments`, or, in a function `nested` in another one's body (a
/// hoisted declaration, a lifted arrow), whose parameter list saw that
/// body's locals, when it is none of those; elsewhere every name does,
/// the parameter list and the body seeing the same globals. A later
/// parameter's name reads, in the guard, the binding a later guard
/// declares, which throws as §10.2.11 has it.
fn movable(ast: &Ast, d: ExprId, nested: bool, prior: &[&str]) -> bool {
    use crate::ast::apply_args_materialize::composite;
    use crate::ast::desugar_with::walk::expr_children;
    let name = |n: &str| !nested || prior.contains(&n) || n == "arguments";
    match ast.get_expr(d) {
        Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Null => true,
        Expr::Ident(n) => name(n),
        Expr::Closure { captures, .. } => captures.iter().all(|n| name(n)),
        e if composite(e) || matches!(e, Expr::Assign { .. } | Expr::PostIncr { .. }) => {
            (expr_children(ast, d).into_iter()).all(|c| movable(ast, c, nested, prior))
        }
        _ => false,
    }
}

/// A call to an instantiation whose body runs a default the caller
/// would otherwise supply hands that slot `undefined` instead, so the
/// guard evaluates the default once, in the callee. An argument the
/// default pad supplied sits past the written count, or stands for a
/// written `undefined` (`Ast::default_undefined_slots`: in a cloned
/// body the slot holds a copy of the default, not its node).
pub(super) fn unpad_moved_defaults(
    c: &mut Checker,
    ast: &mut Ast,
    generics: &Generics,
    cache: &HashMap<(String, Vec<String>), String>,
    call_retargets: &HashMap<ExprId, String>,
) {
    let by_mono: HashMap<&str, (&str, &[String])> = (cache.iter())
        .map(|((n, k), m)| (m.as_str(), (n.as_str(), k.as_slice())))
        .collect();
    let mut calls: Vec<(ExprId, &str)> = (call_retargets.iter())
        .map(|(e, m)| (*e, m.as_str()))
        .collect();
    calls.sort_by_key(|(e, _)| e.0);
    for (eid, mono) in calls {
        let Some(&(name, key)) = by_mono.get(mono) else {
            continue;
        };
        let Some((_, params, _, _)) = generics.get(name) else {
            continue;
        };
        let visible = visible_params(ast, name, params);
        let marked = marked_params(key, &visible);
        if marked.is_empty() {
            continue;
        }
        let written = ast.default_padded_argc.get(&eid).copied();
        let subst = ast.default_undefined_slots.get(&eid).cloned();
        for (j, _) in moved_defaults(ast, name, params, &marked) {
            let Some(i) = visible.iter().position(|&v| v == j) else {
                continue;
            };
            let Expr::Call { args, .. } = ast.get_expr(eid) else {
                break;
            };
            let Some(&a) = args.get(i) else {
                continue;
            };
            let undef_already = matches!(ast.get_expr(a), Expr::Ident(n) if n == "undefined");
            let padded =
                written.is_some_and(|w| i >= w) || subst.as_ref().is_some_and(|s| s.contains(&i));
            if undef_already || !padded {
                continue;
            }
            let undef = ast.add_expr(Expr::Ident("undefined".into()));
            c.expr_types.insert(undef, Type::Undefined);
            if let Expr::Call { args, .. } = &mut ast.exprs[eid.0 as usize] {
                args[i] = undef;
            }
        }
    }
}
