//! Generic class references nested inside a parameter and its argument.
//!
//! A generic method's receiver opens one layer (`Holder<T>` becomes its
//! field shape), but a field whose type is another generic class stays
//! nominal: the pattern holds `ClassRef("Box<T>")` where the argument
//! holds `ClassRef("Box<number>")`, and the unifier compares the two
//! keys as names. The pair is opened here, in lockstep, wherever both
//! sides name the same generic class with different type arguments, so
//! the unifier reads `T` off the instantiated field shape.

use std::collections::HashSet;

use crate::check::{Checker, StructFields, Type};
use crate::check_type_ann::expand_instantiation_full;

/// `(pattern, actual)` with every same-class generic reference pair
/// opened to its field shapes, or `None` when there is none to open.
pub(super) fn open_pair(
    checker: &Checker,
    type_params: &[String],
    pattern: &Type,
    actual: &Type,
) -> Option<(Type, Type)> {
    if !has_generic_ref(pattern) {
        return None;
    }
    let mut seen = HashSet::new();
    let opened = open(checker, type_params, pattern, actual, &mut seen);
    (opened.0 != *pattern || opened.1 != *actual).then_some(opened)
}

fn has_generic_ref(ty: &Type) -> bool {
    match ty {
        Type::ClassRef(n) => n.contains('<'),
        Type::Array(t) | Type::Nullable(t) => has_generic_ref(t),
        Type::Struct(fields) => fields.iter().any(|(_, t)| has_generic_ref(t)),
        Type::Function(args, ret) => args.iter().any(has_generic_ref) || has_generic_ref(ret),
        _ => false,
    }
}

fn head(key: &str) -> Option<&str> {
    key.find('<').map(|i| &key[..i])
}

fn open(
    checker: &Checker,
    type_params: &[String],
    pattern: &Type,
    actual: &Type,
    seen: &mut HashSet<(String, String)>,
) -> (Type, Type) {
    match (pattern, actual) {
        (Type::ClassRef(p), Type::ClassRef(a))
            if p != a && head(p).is_some_and(|h| head(a) == Some(h)) =>
        {
            // a recursive instantiation reaches the same pair again; its
            // type arguments were read the first time round
            if !seen.insert((p.clone(), a.clone())) {
                return (actual.clone(), actual.clone());
            }
            let expand = |key: &str, tps: &[String]| {
                expand_instantiation_full(key, &checker.aliases, tps, &checker.generic_alias_decls)
            };
            match (expand(p, type_params), expand(a, &[])) {
                (Some(po), Some(ao)) => open(checker, type_params, &po, &ao, seen),
                _ => (pattern.clone(), actual.clone()),
            }
        }
        (Type::Array(p), Type::Array(a)) => {
            let (p, a) = open(checker, type_params, p, a, seen);
            (Type::Array(Box::new(p)), Type::Array(Box::new(a)))
        }
        (Type::Nullable(p), Type::Nullable(a)) => {
            let (p, a) = open(checker, type_params, p, a, seen);
            (Type::Nullable(Box::new(p)), Type::Nullable(Box::new(a)))
        }
        (Type::Struct(pf), Type::Struct(af)) if pf.len() == af.len() => {
            let mut ps = Vec::with_capacity(pf.len());
            let mut as_ = Vec::with_capacity(af.len());
            for ((pn, pt), (an, at)) in pf.iter().zip(af.iter()) {
                let (p, a) = open(checker, type_params, pt, at, seen);
                ps.push((pn.clone(), p));
                as_.push((an.clone(), a));
            }
            let rebuild = |fields, of: &StructFields| {
                Type::Struct(
                    StructFields::from(fields).with_optional(of.optional().iter().cloned()),
                )
            };
            (rebuild(ps, pf), rebuild(as_, af))
        }
        _ => (pattern.clone(), actual.clone()),
    }
}
