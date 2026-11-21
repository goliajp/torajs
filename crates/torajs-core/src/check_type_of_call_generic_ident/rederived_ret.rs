//! The return type of one instantiation of an auto-generic function
//! whose declaration-time sniff could not name it.
//!
//! `function scale(x, k) { return x * k }` has no return type before a
//! call says what `x` and `k` are: `*` answers a BigInt for two BigInts
//! and a Number for two Numbers (§6.1.6), so the declaration takes
//! `any`. An instantiation binds the type variables, and the same sniff
//! over the body with the bound parameter types names the return the
//! way it names it for a function whose parameters are written out.
//!
//! Every reader of an instantiation's return — the call site's type and
//! the specialization's own declaration — takes it from here, so the
//! value a caller reads and the slot the callee writes cannot disagree.
//! A type argument the sniff has no spelling for keeps its type
//! variable, which the sniff declines exactly as it did at declaration.

use std::collections::HashMap;

use crate::ast::type_ann::{array, kw};
use crate::ast::{Ast, Param, Stmt, infer_return_ann};
use crate::check::{Checker, Type};

/// The parameters, the declared return and the body of one function
/// declaration.
pub(crate) type FnParts<'a> = (&'a [Param], Option<&'a str>, &'a [Stmt]);

/// The return of `name`, declared `decl`, instantiated at `type_args`,
/// as the annotation the specialization declares and the type its
/// callers read, or `None` when the instantiation keeps the
/// declaration's `any`.
pub(crate) fn rederived_ret(
    checker: &Checker,
    ast: &Ast,
    (name, decl): (&str, FnParts<'_>),
    type_params: &[String],
    type_args: &[Type],
) -> Option<(String, Type)> {
    let (params, return_type, body) = decl;
    if !ast.rederived_ret_fns.contains(name) || !return_type.is_some_and(kw::is_any) {
        return None;
    }
    let ann = rederive(ast, params, body, type_params, type_args)?;
    let ty = crate::check_type_ann::resolve_type_ann_full(
        &ann,
        &checker.aliases,
        &[],
        &checker.generic_alias_decls,
    )?;
    Some((ann, ty))
}

/// [`rederived_ret`] for a call site, which names the function only:
/// its declaration is the last one of that name, as for the
/// monomorphizer's generics table (a later declaration replaces an
/// earlier one, §16.1.7).
pub(crate) fn rederived_ret_of(
    checker: &Checker,
    ast: &Ast,
    name: &str,
    type_params: &[String],
    type_args: &[Type],
) -> Option<(String, Type)> {
    if !ast.rederived_ret_fns.contains(name) {
        return None;
    }
    let decl = ast.stmts.iter().rev().find_map(|s| match s {
        Stmt::FnDecl {
            name: n,
            params,
            return_type,
            body,
            ..
        } if n == name => Some((&params[..], return_type.as_deref(), &body[..])),
        _ => None,
    })?;
    rederived_ret(checker, ast, (name, decl), type_params, type_args)
}

/// The sniff over `body` with each type variable spelled by its argument.
fn rederive(
    ast: &Ast,
    params: &[Param],
    body: &[Stmt],
    type_params: &[String],
    type_args: &[Type],
) -> Option<String> {
    let bound: Vec<Param> = params
        .iter()
        .map(|p| {
            let ann = p.type_ann.as_ref().map(|a| {
                (type_params.iter().position(|tp| tp == a))
                    .and_then(|i| type_args.get(i))
                    .and_then(sniff_spelling)
                    .unwrap_or_else(|| a.clone())
            });
            Param {
                type_ann: ann,
                ..p.clone()
            }
        })
        .collect();
    let ann = infer_return_ann(&ast.exprs, body, &bound, &HashMap::new())?;
    let named = !kw::is_any(&ann) && !crate::ast::implicit_generics_infer::mentions_typevar(&ann);
    named.then_some(ann)
}

/// The spellings the return sniff reads a parameter by. Anything else
/// (an object, a function, a union, `any`) stays unspelled.
fn sniff_spelling(ty: &Type) -> Option<String> {
    match ty {
        Type::Number => Some(kw::number()),
        Type::BigInt => Some(kw::BIGINT.into()),
        Type::String => Some(kw::string()),
        Type::Boolean => Some(kw::boolean()),
        Type::Array(inner) => sniff_spelling(inner).map(array::suffix_array),
        _ => None,
    }
}
