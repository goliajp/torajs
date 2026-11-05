//! `resolve_type_ann` / `build_fn_type` cluster pulled out of
//! [`crate::check`] as chunk-319 of the check.rs god-file decomp.
//!
//! Five thin / medium wrappers around the heavy lifters
//! `resolve_type_ann_full` (in `check_type_ann.rs`) and the
//! local `build_fn_type_full`:
//!
//! - `resolve_type_ann` — bare-name lookup (no type vars, no generic-alias map).
//! - `resolve_type_ann_with_vars` — adds in-scope type-parameter names; dead
//!   (kept for symmetry with the `with_vars` shape; flagged `#[allow(dead_code)]`).
//! - `build_fn_type` — fn-signature → `Type::Function` (no generics).
//! - `build_fn_type_with_vars` — adds in-scope type-parameter names; dead.
//! - `build_fn_type_full` — full resolver (also accepts a generic-alias-decls
//!   map). All shorter variants funnel into this one.
//!
//! Re-exported back into `crate::check` so existing callers
//! (`check_type_of_fn`, `check_pipeline`) keep their import path.

use crate::ast::Param;
use crate::check::{GenericAliasMap, Nullish, Type};
use crate::check_type_ann::{resolve_type_ann_decl, resolve_type_ann_full};
use std::collections::HashMap;

#[allow(dead_code)]
pub(crate) fn resolve_type_ann(name: &str, aliases: &HashMap<String, Type>) -> Option<Type> {
    resolve_type_ann_full(name, aliases, &[], &HashMap::new())
}

/// Like `resolve_type_ann`, but accepts a slice of in-scope type-parameter
/// names. A bare identifier matching one of those resolves to
/// `Type::TypeVar(name)` regardless of any conflicting alias / primitive.
/// Used by `build_fn_type` for generic fn bodies. M3.
#[allow(dead_code)]
pub(crate) fn resolve_type_ann_with_vars(
    name: &str,
    aliases: &HashMap<String, Type>,
    type_params: &[String],
) -> Option<Type> {
    resolve_type_ann_full(name, aliases, type_params, &HashMap::new())
}

/// Full resolver: also accepts a generic-alias-decls map so `Pair<X|Y>`
/// instantiates against the original `type Pair<A, B> = { ... }` decl.
/// M3.4.
pub(crate) fn build_fn_type(
    fn_name: &str,
    params: &[Param],
    return_type: &Option<String>,
    aliases: &HashMap<String, Type>,
) -> Result<Type, String> {
    build_fn_type_with_vars(fn_name, params, return_type, aliases, &[])
}

pub(crate) fn build_fn_type_with_vars(
    fn_name: &str,
    params: &[Param],
    return_type: &Option<String>,
    aliases: &HashMap<String, Type>,
    type_params: &[String],
) -> Result<Type, String> {
    build_fn_type_full(
        fn_name,
        params,
        return_type,
        aliases,
        type_params,
        &HashMap::new(),
    )
}

pub(crate) fn build_fn_type_full(
    fn_name: &str,
    params: &[Param],
    return_type: &Option<String>,
    aliases: &HashMap<String, Type>,
    type_params: &[String],
    generic_aliases: &GenericAliasMap,
) -> Result<Type, String> {
    let mut param_tys = Vec::new();
    for p in params {
        let Some(ann) = &p.type_ann else {
            return Err(format!(
                "parameter `{}` of function `{fn_name}` requires a type annotation",
                p.name
            ));
        };
        let Some(ty) = resolve_type_ann_decl(ann, aliases, type_params, generic_aliases) else {
            return Err(format!(
                "{} for parameter `{}` of function `{fn_name}`",
                crate::check_type_ann::unknown_type(ann),
                p.name
            ));
        };
        // RFC 20260815-fn-value-rest-spread 刀 1 — a rest param
        // registers as the `Type::Rest(elem)` sentinel, the same
        // per-argument shape a `(...args: E[]) => R` ANNOTATION
        // resolves to, so a fn VALUE made of this decl rides the
        // variadic call machinery. Direct calls saw their trailing
        // args packed into one array literal by `apply_rest_args`
        // (name-keyed, before the checker) — the bare-global-callee
        // fold in the call arms hands those exactly the packed
        // `Array(elem)` param this used to register.
        if p.is_rest {
            let elem = match ty {
                Type::Array(e) => *e,
                other => other,
            };
            param_tys.push(Type::Rest(Box::new(elem)));
        } else {
            param_tys.push(caller_face(p, ty));
        }
    }
    let ret_ty = match return_type {
        None => Type::Void,
        Some(t) => match resolve_type_ann_decl(t, aliases, type_params, generic_aliases) {
            Some(ty) => ty,
            None => {
                return Err(format!(
                    "unknown return type `{}` for function `{fn_name}`",
                    crate::check_type_ann::ann_text(t)
                ));
            }
        },
    };
    Ok(Type::Function(param_tys, Box::new(ret_ty)))
}

/// A parameter's type as a caller sees it: a defaulted one also takes
/// `undefined`, which binds its default (§10.2.11). A nullable slot
/// spells that by admitting `undefined`; any other keeps its type, and
/// the call fills the default in for an omitted argument.
fn caller_face(p: &Param, ty: Type) -> Type {
    match ty {
        Type::Nullable(inner, admits) if p.default.is_some() => {
            Type::Nullable(inner, admits.join(Nullish::Undefined))
        }
        ty => ty,
    }
}

/// The type a body binds parameter `p` at, from the signature's `ty`.
/// The signature spells a rest parameter as the `Rest(elem)` sentinel
/// for call sites; the body's binding is the packed array (§10.2.1.3).
/// A defaulted nullable parameter takes back the `undefined` its caller
/// face added, unless its annotation admits it.
pub(crate) fn body_param_ty(p: &Param, ty: &Type, aliases: &HashMap<String, Type>) -> Type {
    match ty {
        Type::Rest(elem) => Type::Array(elem.clone()),
        Type::Nullable(inner, admits) if p.default.is_some() && !admits_undefined(p, aliases) => {
            match admits.without(Nullish::Undefined) {
                Some(left) => Type::Nullable(inner.clone(), left),
                None => ty.clone(),
            }
        }
        other => other.clone(),
    }
}

/// Does `p`'s annotation admit `undefined`? An annotation the answer is
/// not read off (a type variable, a generic alias) says it does, which
/// keeps the signature's type.
fn admits_undefined(p: &Param, aliases: &HashMap<String, Type>) -> bool {
    let Some(ann) = p.type_ann.as_deref() else {
        return true;
    };
    match crate::check_type_ann::nullish_marker(ann) {
        Some((n, _)) => n.has_undefined(),
        None => !matches!(aliases.get(ann), Some(Type::Nullable(_, n)) if !n.has_undefined()),
    }
}
