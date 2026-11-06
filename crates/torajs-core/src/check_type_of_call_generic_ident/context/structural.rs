//! A class instance's type parameters read off an expected object type
//! by its members.
//!
//! An expected type that is no instance of the class or of a base may
//! still name the parameters through a member the instance shares:
//! `const s: { items: string[] } = new Stack()` of `class Stack<T> {
//! items: T[] }` gives `T` the candidate `string`, as TypeScript infers
//! from the members of an object type (spec §4.15.2). A member the
//! instance lacks, or whose type does not fit, gives none.

use std::collections::HashMap;

use crate::ast::Ast;
use crate::check::{Checker, Type};
use crate::check_type_ann::expand_instantiation_full;

/// The candidates `expected`'s members give the parameters of the
/// class instance `ret`, on top of `subst`; `None` when none of
/// `type_params` gets one.
pub(super) fn fit(
    checker: &Checker,
    ast: &Ast,
    (type_params, ret): (&[String], &Type),
    expected: &Type,
    subst: &HashMap<String, Type>,
) -> Option<HashMap<String, Type>> {
    let Type::ClassRef(key) = ret else {
        return None;
    };
    let expand = |key: &str, tps: &[String]| {
        expand_instantiation_full(key, &checker.aliases, tps, &checker.generic_alias_decls)
    };
    let Some(Type::Struct(own)) = expand(key, type_params) else {
        return None;
    };
    let wanted = match expected {
        Type::Struct(fields) => fields.clone(),
        Type::ClassRef(other) => match expand(other, &[]) {
            Some(Type::Struct(fields)) => fields,
            _ => return None,
        },
        _ => return None,
    };
    let mut out = subst.clone();
    for (name, want) in wanted.iter() {
        let Some((_, have)) = own.iter().find(|(n, _)| n == name) else {
            continue;
        };
        // an optional member reads as its type
        let want = match (have, want) {
            (Type::Nullable(_, _), _) => want,
            (_, Type::Nullable(inner, _)) => &**inner,
            _ => want,
        };
        let mut tried = out.clone();
        if super::super::unify_opened(checker, type_params, have, want, &mut tried, ast).is_ok() {
            out = tried;
        }
    }
    let gained = (type_params.iter()).any(|tp| !subst.contains_key(tp) && out.contains_key(tp));
    gained.then_some(out)
}
