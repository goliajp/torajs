//! The method bodies a call of `m` through a receiver of class type `N`
//! may run: one per class whose instances such a receiver may hold
//! ([`held`]), the body that class resolves `m` to.

use std::collections::{BTreeMap, BTreeSet};

use super::{chain, held};
use crate::ast::Ast;

/// Each `__cm_<C>__<m>` body a receiver of class `cname` may run for
/// `m`, with the classes that run it. An abstract declaration's body is
/// left out: no instance runs it. `None` when some class the receiver
/// may hold is no class of the program (an object behind an interface),
/// resolves `m` to no body, or is generic (its rows are its
/// specializations').
pub(crate) fn slot_bodies(
    ast: &Ast,
    crossings: &BTreeMap<String, BTreeSet<String>>,
    cname: &str,
    method: &str,
) -> Option<BTreeMap<String, Vec<String>>> {
    let owners = ast.method_owners.get(method)?;
    let parents = &ast.class_parents;
    let generic = |c: &str| (ast.class_type_params.get(c)).is_some_and(|t| !t.is_empty());
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for c in held(parents, crossings, cname) {
        if !parents.contains_key(&c) || chain(parents, &c).any(generic) {
            return None;
        }
        let owner = chain(parents, &c).find(|y| owners.iter().any(|o| o == y))?;
        let body = format!("__cm_{owner}__{method}");
        if !ast.abstract_methods.contains(&body) {
            out.entry(body).or_default().push(c);
        }
    }
    Some(out)
}
