//! Which evaluation functions an `import()` candidate's own runs
//! before its body.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::modules::defer_phase::Plan;
use crate::modules::dyn_import_eval::DepCall;
use crate::modules::graph::ModuleGraph;

/// Per candidate alias, the evaluations it runs first.
pub(super) type CandidateDeps = HashMap<String, Vec<DepCall>>;

/// Per candidate alias, the evaluation functions its `__dyn_eval_c<k>`
/// calls before its own body: from the candidate's module, in
/// dependency post-order (`ModuleGraph::post_order_from`), each module
/// that waits for an `import()` — one with a function of its own in
/// `module_evals`, or another candidate in `live` (its body not empty)
/// — or for a deferred namespace's first read too, a group's walk
/// having collected its body (`plan`'s units; §16.2.1.5.3.1 evaluates
/// it with whichever importer comes first). A static module ran at
/// program start and is never among them (`dyn_body`).
pub(super) fn candidate_deps(
    graph: &ModuleGraph,
    dyn_roots: &[(PathBuf, String)],
    live: &HashSet<String>,
    module_evals: &HashMap<PathBuf, String>,
    plan: Option<&Plan>,
) -> CandidateDeps {
    // a module several candidates name answers to the first
    let mut candidate_eval: HashMap<&PathBuf, String> = HashMap::new();
    for (path, alias) in dyn_roots {
        if live.contains(alias) && !candidate_eval.contains_key(path) {
            let suffix = alias.trim_start_matches("__dyn_ns_");
            candidate_eval.insert(path, format!("__dyn_eval_{suffix}"));
        }
    }
    let mut out: CandidateDeps = HashMap::new();
    for (root, alias) in dyn_roots {
        let deps: Vec<DepCall> = graph
            .post_order_from(root)
            .iter()
            .filter(|p| *p != root)
            .filter_map(|p| {
                let waiting = plan.and_then(|pl| pl.waiting_unit(p));
                let named = module_evals.get(p).or_else(|| candidate_eval.get(p));
                waiting
                    .map(DepCall::Waiting)
                    .or_else(|| named.cloned().map(DepCall::Fn))
            })
            .collect();
        if !deps.is_empty() {
            out.insert(alias.clone(), deps);
        }
    }
    out
}
