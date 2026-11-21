//! Internal marker-annotation decoders (`__inlobj(...)` /
//! `__fn(...)->(R)` / `__cls(...)->(R)`), split out of
//! `resolve_type_ann_inner` (2026-07-03, fn-debt decomp). Bodies
//! verbatim; the four inline copies of the depth-0 `|` splitter and the
//! two copies of the close-paren scanner collapse into
//! `ast::type_ann::scan`'s `split_top_pipe` / `find_close_paren`.

use crate::ast::PropKey;
use crate::ast::type_ann::scan::{find_close_paren, split_top_pipe};
use std::collections::{HashMap, HashSet};

use crate::check::{GenericAliasMap, Type};

/// V3-18 P2.4.c.2 — inline obj type `__inlobj(name1:T1|name2:T2|...)`.
/// Each field's type recurses through the resolver so nested inline
/// obj / generic types work. `rest` is the annotation past the
/// `__inlobj(` prefix. A name spelled `name?` is an optional member.
pub(super) fn resolve_inlobj(
    rest: &str,
    aliases: &HashMap<String, Type>,
    type_params: &[String],
    generic_aliases: &GenericAliasMap,
    in_flight: &mut HashSet<String>,
) -> Option<Type> {
    let close = find_close_paren(rest)?;
    let fields_str = &rest[..close];
    let fields_split = split_top_pipe(fields_str);
    let mut fields_out: Vec<(PropKey, Type)> = Vec::with_capacity(fields_split.len());
    let mut optional = Vec::new();
    for f in fields_split {
        let colon = f.find(':')?;
        let fname = crate::ast::type_ann::literal::read_member(f[..colon].trim_end_matches('?'))?;
        if f[..colon].ends_with('?') {
            optional.push(fname.clone());
        }
        let fty_str = &f[colon + 1..];
        let fty = super::resolve_type_ann_inner(
            fty_str,
            aliases,
            type_params,
            generic_aliases,
            in_flight,
        )?;
        fields_out.push((fname, fty));
    }
    let fields = crate::check::StructFields::from(fields_out).with_optional(optional);
    Some(Type::Struct(fields))
}

/// `__fn(P1|P2|...)->(R)` (user-source fn type) and its
/// `tag_struct_field_closure_types`-tagged sibling `__cls(P1|...)->(R)`
/// (struct-field closure slot) share the same parse shape and both
/// resolve to `Type::Function(params, ret)` at the typecheck layer.
/// SSA `parse_type` is what actually distinguishes them: `__fn` →
/// `Type::FnSig` (direct dispatch), `__cls` → `Type::Closure`
/// (env-first dispatch). `rest` is the annotation past the prefix.
pub(super) fn resolve_fn_cls(
    rest: &str,
    aliases: &HashMap<String, Type>,
    type_params: &[String],
    generic_aliases: &GenericAliasMap,
    in_flight: &mut HashSet<String>,
) -> Option<Type> {
    let close = find_close_paren(rest)?;
    let params_str = &rest[..close];
    let after = &rest[close + 1..];
    let ret_str = crate::ast::type_ann::fnsig::ret_of_tail(after)?;
    let params = split_top_pipe(params_str);
    let mut param_tys = Vec::with_capacity(params.len());
    for p in params {
        param_tys.push(super::resolve_type_ann_inner(
            p,
            aliases,
            type_params,
            generic_aliases,
            in_flight,
        )?);
    }
    let ret_ty =
        super::resolve_type_ann_inner(ret_str, aliases, type_params, generic_aliases, in_flight)?;
    Some(Type::Function(param_tys, Box::new(ret_ty)))
}

/// The markers the compiler mints for itself, which no source
/// annotation can spell: the closure env, the raw argv pointer, the
/// inline object type, and the three fn-shaped slots. They are kept
/// together because they answer one question — "is this string a
/// marker, and if so what type is it" — while everything around them
/// answers "what does this source-visible annotation denote".
///
/// The outer `Option` is the marker test, the inner one is the
/// resolution: `None` means fall through to the source-visible
/// ladder, `Some(None)` means this WAS a marker that did not resolve.
pub(super) fn resolve_internal_marker(
    name: &str,
    aliases: &HashMap<String, Type>,
    type_params: &[String],
    generic_aliases: &GenericAliasMap,
    in_flight: &mut std::collections::HashSet<String>,
) -> Option<Option<Type>> {
    // M2 — closure env marker `__env(cap0|cap1|...)` injected by
    // `lift_arrow_fns` on the hidden first param of capturing arrows. At
    // the typechecker layer the env is just a printable opaque value
    // (capture types are tracked separately in `Checker.closure_captures`),
    // so we resolve it to `Any`. The SSA lowerer recognizes the same
    // marker string and emits the actual env load preamble.
    if name.starts_with("__env(") && name.ends_with(')') {
        return Some(Some(Type::Any));
    }
    // RFC 20260708-closure-argv-face — raw argv pointer marker on
    // the synthetic `__torajs_argv` param. Opaque at the checker
    // layer (only the synthetic materialize call consumes it); the
    // SSA parse_type maps it to Ptr.
    if name == "__argvptr()" {
        return Some(Some(Type::Any));
    }
    // V3-18 P2.4.c.2 — inline obj type `__inlobj(name1:T1|name2:T2|...)`
    // decoded in resolve_inlobj. `__struct(` is the same shape spelled
    // back from a checker type (a type argument substituted into a
    // generic class's field seed).
    if let Some(rest) = name
        .strip_prefix("__inlobj(")
        .or_else(|| name.strip_prefix("__struct("))
    {
        return Some(resolve_inlobj(
            rest,
            aliases,
            type_params,
            generic_aliases,
            in_flight,
        ));
    }
    // `__fn(P1|P2|...)->(R)` / `__cls(P1|...)->(R)` fn-type markers decoded
    // in resolve_fn_cls.
    if let Some(rest) = name
        .strip_prefix("__fn(")
        .or_else(|| name.strip_prefix("__cls("))
    {
        return Some(resolve_fn_cls(
            rest,
            aliases,
            type_params,
            generic_aliases,
            in_flight,
        ));
    }
    // `__union(A|B|...)` — the parser's canonical union spelling.
    if let Some(rest) = name.strip_prefix("__union(")
        && let Some(inner) = rest.strip_suffix(')')
    {
        let mut members = Vec::new();
        for m in split_top_pipe(inner) {
            match super::resolve_type_ann_inner(m, aliases, type_params, generic_aliases, in_flight)
            {
                Some(t) => members.push(t),
                None => return Some(None),
            }
        }
        return Some(Some(Type::union_of(members)));
    }
    if let Some(rest) = name.strip_prefix("__dict(")
        && let Some(inner) = rest.strip_suffix(')')
    {
        let dict =
            super::dict::resolve_dict(inner, aliases, type_params, generic_aliases, in_flight);
        return Some(dict);
    }
    // RFC 20260714-objlit-accessor blade 1 — `__mth(P1|...)->(R)`, an
    // object-literal METHOD slot. Types exactly like `__cls(`: the
    // receiver is not in the signature (it is the lifted fn's hidden
    // `__this`, reassembled at the field-call arm), so `o.m(x)` types at
    // the arity the source has. The prefix exists only to tell that call
    // arm to push the receiver — the `__cls(`-marker idiom.
    if let Some(rest) = name.strip_prefix("__mth(") {
        return Some(resolve_fn_cls(
            rest,
            aliases,
            type_params,
            generic_aliases,
            in_flight,
        ));
    }
    None
}
