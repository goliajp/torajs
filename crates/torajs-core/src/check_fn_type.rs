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
use crate::check::{Checker, GenericAliasMap, Nullish, Type};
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
/// A defaulted nullable parameter is bound at the members its
/// annotation admits, dropping the `undefined` its caller face added.
pub(crate) fn body_param_ty(p: &Param, ty: &Type, checker: &Checker) -> Type {
    match ty {
        Type::Rest(elem) => Type::Array(elem.clone()),
        Type::Nullable(inner, _) if p.default.is_some() => match declared_members(p, checker) {
            Some(n) => Type::Nullable(inner.clone(), n),
            None => ty.clone(),
        },
        other => other.clone(),
    }
}

/// The nullish members `p`'s annotation admits, resolved as the
/// signature resolves it; None when it does not resolve to a nullable
/// type outside the signature (a type variable in a generic alias),
/// which keeps the signature's type.
fn declared_members(p: &Param, checker: &Checker) -> Option<Nullish> {
    let ann = p.type_ann.as_deref()?;
    let resolved = resolve_type_ann_decl(ann, &checker.aliases, &[], &checker.generic_alias_decls);
    match resolved {
        Some(Type::Nullable(_, n)) => Some(n),
        Some(_) => None,
        None => crate::ast::type_ann::nullish::nullish_marker(ann).map(|(n, _)| n),
    }
}

#[cfg(test)]
mod tests {
    fn check_src(src: &str) -> Result<(), String> {
        let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
        let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
        // the pass that binds a default in the body runs ahead of the
        // checker in every pipeline
        crate::ast::materialize_expr_defaults(&mut ast);
        crate::ast::lift_arrow_fns(&mut ast);
        crate::check::check(&ast).map(|_| ())
    }

    const ND: &str = "type Nd = { n: number };\n\
         function g(n: Nd): number { return n.n }\n\
         function mu(): Nd | undefined { return undefined }\n";

    fn accepted(body: &str) {
        let src = format!("{ND}{body}");
        let r = check_src(&src);
        assert!(r.is_ok(), "{r:?}\n{src}");
    }

    #[test]
    fn a_defaulted_parameter_binds_what_its_alias_admits() {
        accepted(
            "type N<T> = T | null;\n\
             function f(x: N<number> = 1): number { if (x !== null) return x + 1; return 0 }\n",
        );
        accepted(
            "type M = Nd | null;\n\
             function f(x: M = { n: 1 }): number { if (x !== null) return g(x); return 0 }\n",
        );
    }

    #[test]
    fn a_default_takes_undefined_out_of_the_body() {
        // `e(v)`, `f(v)` and `[v].map(e)` bind the default for a runtime
        // `undefined` as an omitted argument does
        let shapes = [
            ("x: Nd | undefined = { n: 2 }", "g(x)", "mu()"),
            ("x: Nd | undefined = mk()", "g(x)", "mu()"),
            ("x: number | undefined = 1", "sq(x)", "ms()"),
            ("x: number | undefined = k()", "sq(x)", "ms()"),
        ];
        for (param, read, arg) in shapes {
            accepted(&format!(
                "function mk(): Nd {{ return {{ n: 3 }} }}\n\
                 function k(): number {{ return 4 }}\n\
                 function sq(n: number): number {{ return n * n }}\n\
                 function ms(): number | undefined {{ return undefined }}\n\
                 function e({param}): number {{ return {read} }}\n\
                 const v = {arg};\n\
                 console.log(e(v)); const f = e; console.log(f(v)); console.log([v].map(e));\n"
            ));
        }
        accepted(
            "function f(x: Nd | null | undefined = { n: 1 }): number {\n\
             if (x !== null) return g(x); return 0 }\n",
        );
        accepted(
            "function f(x: Nd | null | undefined = { n: 1 }): number {\n\
             x = undefined; return x === undefined ? 1 : 0 }\n",
        );
        accepted(
            "function f(x: Nd | undefined = { n: 1 }): () => number {\n\
             return (): number => g(x) }\n",
        );
        // a default reading a binding around the function moves too
        accepted(
            "let base: Nd = { n: 3 };\n\
             function h(x: Nd | undefined = base): number { return g(x) }\n\
             function k(x: (() => Nd) | undefined = (): Nd => base): number {\n\
             const y: () => Nd = x; return g(y()) }\n",
        );
    }

    #[test]
    fn a_default_left_with_the_call_site_leaves_undefined_in_the_body() {
        // a default that may be `undefined` itself, and one reading a
        // name the body declares again (it stays with the call site,
        // which a runtime `undefined` passes by)
        let shapes = [
            "function f(x: Nd | undefined = mu()): number { return g(x) }\n",
            "let base: Nd = { n: 3 };\n\
             function h(x: Nd | undefined = base): number { let base = 4; return g(x) + base }\n",
            "let base: Nd = { n: 3 };\n\
             function k(x: (() => Nd) | undefined = (): Nd => base): number {\n\
             let base = 4; const y: () => Nd = x; return g(y()) + base }\n",
        ];
        for body in shapes {
            let src = format!("{ND}{body}");
            assert!(check_src(&src).is_err(), "{src}");
        }
    }
}
