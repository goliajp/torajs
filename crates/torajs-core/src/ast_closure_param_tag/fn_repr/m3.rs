//! Member calls that reach class methods, as one definition both the
//! shadow edges and the closure collector read. `x.m(…)` where `m` is
//! declared by classes outside one override chain stays a member call
//! until lowering picks the receiver's class, so each argument reaches
//! the matching parameter of every class that declares `m`.

use crate::ast::{Ast, Param};

/// The methods a member call named `name` may reach: `__cm_<C>__<name>`
/// for every declaring class whose method `declared` knows. Empty when
/// the name is not a method, is an accessor, or all its owners sit on
/// one override chain (the class desugar calls those by name).
pub(crate) fn holders(ast: &Ast, name: &str, declared: &dyn Fn(&str) -> bool) -> Vec<String> {
    let Some(owners) = ast.method_owners.get(name) else {
        return Vec::new();
    };
    let parents = &ast.class_parents;
    let chain = (owners[1..].iter())
        .all(|sub| crate::ast::method_owner_is_in_chain(parents, &owners[0], sub));
    if chain || ast.accessor_slots.contains(name) {
        return Vec::new();
    }
    (owners.iter())
        .map(|o| format!("__cm_{o}__{name}"))
        .filter(|c| declared(c))
        .collect()
}

/// The index of the `i`-th parameter a caller writes, past the receiver
/// and the hidden argument slots; none for a rest parameter or past the
/// end.
pub(crate) fn user_param(params: &[Param], i: usize) -> Option<usize> {
    let hidden = (params.iter())
        .take_while(|p| p.name == "__env" || p.name == "__this" || p.name.starts_with("__torajs_"))
        .count();
    let j = i + hidden;
    params.get(j).filter(|p| !p.is_rest).map(|_| j)
}
