//! The annotation of the parameter an argument of an indirect call is
//! passed to, spelled from the callee's checked type.
//!
//! A call through a function value (a closure, a function pointer, a
//! field holding one, a virtual method) names no declaration whose
//! parameter annotations it could read, yet its object literal argument
//! is laid out as the parameter's type, and an `any` member of it
//! crosses into a typed field only through the checked cast that
//! annotation drives ([`super::declared::cast_member`]). The checker
//! typed the callee, so the parameter's type is known: an object type
//! spells as an object type literal (`__inlobj(..)`) with its members'
//! nullish and optional marks, a class as its name.

use crate::check::{Lit, Type};
use crate::check_type_ann::spell_nullish;

/// The `i`-th parameter of `callee`, the checked type of the function
/// value a call goes through (a nullish one's, for an optional call).
/// Each indirect lane passes the callee it resolved and the position
/// it lays the argument out at, so a `.call` / `.apply` replay, an
/// optional call and a setter answer as a plain call does.
pub(crate) fn checked_param(callee: Option<&Type>, i: usize) -> Option<&Type> {
    match callee? {
        Type::Function(params, _) => params.get(i),
        Type::Nullable(inner, _) => checked_param(Some(inner), i),
        _ => None,
    }
}

/// The annotation of `param`, the checked type of the parameter an
/// object or array literal argument of an indirect call is passed to;
/// `None` when that has no spelling a checked cast reads.
pub(crate) fn indirect_param_ann(param: Option<&Type>) -> Option<String> {
    // the literal itself is never nullish
    let param = match param? {
        Type::Nullable(inner, _) => inner,
        p => p,
    };
    matches!(param, Type::Struct(_) | Type::ClassRef(_) | Type::Array(_))
        .then(|| spell(param))
        .flatten()
}

/// `ty` as the annotation the parser spells it with, `None` for a type
/// that names a type variable or a member no annotation can spell.
fn spell(ty: &Type) -> Option<String> {
    match ty {
        Type::Struct(fields) => {
            let mut parts = Vec::with_capacity(fields.len());
            for (k, ft) in fields.iter() {
                let name = spell_key(&k.lossy());
                let opt = if fields.is_optional(k) { "?" } else { "" };
                parts.push(format!("{name}{opt}:{}", spell_field(ft)?));
            }
            Some(format!("__inlobj({})", parts.join("|")))
        }
        Type::ClassRef(name) => Some(name.clone()),
        Type::Array(elem) => Some(format!("{}[]", spell(elem)?)),
        Type::Nullable(inner, n) => Some(spell_nullish(*n, &spell(inner)?)),
        Type::Function(args, ret) => spell_fn("__fn", args, ret),
        other => spelled_leaf(other).then(|| crate::check::type_to_ann(other)),
    }
}

/// A member name as an object type literal spells it: as written,
/// unless a reader of the encoding would cut it (at `:`, `|`, the
/// brackets, a `?` mark, trimmed edges), which spells it as the hex
/// string marker [`crate::check_type_ann::literal_marker`] writes and
/// `inlobj_fields` reads back.
fn spell_key(name: &str) -> String {
    let cut = name.contains([':', '|', '(', ')', '<', '>', '?'])
        || name.trim() != name
        || name.is_empty();
    if !cut {
        return name.to_string();
    }
    crate::check_type_ann::literal_marker(&Lit::Str(name.into()))
}

/// A member's annotation: a function-typed member is a closure slot.
fn spell_field(ty: &Type) -> Option<String> {
    match ty {
        Type::Nullable(inner, n) => Some(spell_nullish(*n, &spell_field(inner)?)),
        Type::Function(args, ret) => spell_fn("__cls", args, ret),
        other => spell(other),
    }
}

fn spell_fn(marker: &str, args: &[Type], ret: &Type) -> Option<String> {
    let parts: Option<Vec<String>> = args.iter().map(spell).collect();
    let (parts, ret) = (parts?.join("|"), spell(ret)?);
    Some(crate::type_ann_fnsig::fn_type_ann(marker, &parts, &ret))
}

/// Whether [`crate::check::type_to_ann`] spells `ty` without meeting
/// a type variable (it has no spelling for one).
fn spelled_leaf(ty: &Type) -> bool {
    match ty {
        Type::TypeVar(_) => false,
        Type::Map(k, v) | Type::Dict(k, v) => spelled_leaf(k) && spelled_leaf(v),
        Type::MapIter(t) | Type::Rest(t) | Type::Promise(t) | Type::Array(t) => spelled_leaf(t),
        Type::Nullable(t, _) => spelled_leaf(t),
        Type::Union(ts) => ts.iter().all(spelled_leaf),
        Type::Function(args, ret) => args.iter().all(spelled_leaf) && spelled_leaf(ret),
        Type::Struct(fields) => fields.iter().all(|(_, t)| spelled_leaf(t)),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast_collect_fn_closure_init::inlobj_fields;

    #[test]
    fn a_member_name_the_encoding_would_cut_reads_back_as_written() {
        let inner = Type::struct_of(vec![("a".into(), Type::Number)]);
        let mut names = ["x:y", "a|b", "f(x)", "m?", " s ", "", "<t>", "plain"];
        let fields = names.iter().map(|n| ((*n).into(), inner.clone()));
        let ann = indirect_param_ann(Some(&Type::struct_of(fields.collect()))).unwrap();
        assert!(ann.contains("plain:__inlobj(a:number)"));
        let read = inlobj_fields(&ann).unwrap();
        let mut got: Vec<&str> = read.iter().map(|(k, _, _)| k.as_str()).collect();
        got.sort_unstable();
        names.sort_unstable();
        assert_eq!(got, names);
        assert!((read.iter()).all(|(_, opt, a)| !opt && a == "__inlobj(a:number)"));
    }
}
