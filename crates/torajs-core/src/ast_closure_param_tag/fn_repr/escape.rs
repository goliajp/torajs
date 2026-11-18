//! Functions called from where the analysis cannot see: a function
//! value stored into the heap or an `any`, handed to a method, a
//! builtin or a constructor, thrown or yielded, is called later by code
//! that may pass it anything, closure cells included; so is a
//! declaration nothing in the program names (a method reached through
//! dispatch). Their parameters take cells.

use super::flow::Decl;
use super::graph::{Graph, Slot};
use super::scopes::{Resolved, Target};
use std::collections::{BTreeSet, HashMap, HashSet};

/// The sinks whose values are later called by unseen code.
pub(super) const ESCAPES: [&str; 6] = ["heap", "any", "member-arg", "extern-arg", "throw", "yield"];

pub(super) fn settle(
    g: &mut Graph,
    decls: &HashMap<&str, Decl>,
    res: &Resolved,
    direct: BTreeSet<String>,
) {
    let mut out: BTreeSet<(String, &'static str)> = BTreeSet::new();
    out.extend(direct.into_iter().map(|f| (f, "escaped")));
    for id in 0..g.len() {
        let facts = g.facts(id);
        if facts.sinks.iter().any(|s| ESCAPES.contains(s)) {
            let fns = facts.fns.iter().cloned();
            out.extend(fns.map(|f| (f, "escaped")));
        }
    }
    let named: HashSet<&str> = (res.targets.values())
        .filter_map(|t| match t {
            Target::Fn(f) => Some(f.as_str()),
            _ => None,
        })
        .collect();
    for f in decls.keys() {
        if !named.contains(f) && !res.lifted.contains_key(*f) {
            out.insert((f.to_string(), "unseen-callers"));
        }
    }
    for (f, why) in out {
        let Some(d) = decls.get(f.as_str()) else {
            continue;
        };
        let env = usize::from(d.params.first().is_some_and(|p| p.name == "__env"));
        for i in env..d.params.len() {
            let id = g.slot(&Slot::Param { f: f.clone(), i });
            g.facts(id).sinks.insert(why);
        }
    }
}
