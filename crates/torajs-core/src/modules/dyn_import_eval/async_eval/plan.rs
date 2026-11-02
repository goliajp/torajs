//! Which of the modules waiting for an `import()` evaluate
//! asynchronously.

use crate::ast::desugar_async_sm_gate::stmt_suspends;
use crate::ast::{Ast, Stmt};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use super::AsyncEval;
use crate::modules::graph::ModuleGraph;

/// Per asynchronous module below the candidates and per asynchronous
/// candidate alias, how it evaluates.
#[derive(Default)]
pub(in crate::modules) struct AsyncPlan {
    pub(in crate::modules) modules: HashMap<PathBuf, AsyncEval>,
    pub(in crate::modules) candidates: HashMap<String, AsyncEval>,
}

impl AsyncPlan {
    pub(in crate::modules) fn is_empty(&self) -> bool {
        self.modules.is_empty() && self.candidates.is_empty()
    }
}

/// The switch on: per module below the candidates (`below`, whose memo
/// is `__dyn_memo_m<j>` by its position) and per candidate alias. A
/// module is asynchronous when its own body suspends or one it requests
/// for its evaluation, transitively, does (§16.2.1.5.3.1
/// InnerModuleEvaluation: `[[PendingAsyncDependencies]]`); it waits
/// for every asynchronous module below it that has a record.
pub(in crate::modules) fn plan(
    ast: &Ast,
    graph: &ModuleGraph,
    below: &[&(PathBuf, Vec<Stmt>)],
    candidates: &HashMap<String, Vec<Stmt>>,
    dyn_roots: &[(PathBuf, String)],
    live: &HashSet<String>,
) -> AsyncPlan {
    let mut memo: HashMap<&PathBuf, String> = HashMap::new();
    let mut tla: HashSet<&PathBuf> = HashSet::new();
    for (j, (path, body)) in below.iter().copied().enumerate() {
        if !body.is_empty() {
            memo.insert(path, format!("__dyn_memo_m{j}"));
            tla.extend(suspends(ast, body).then_some(path));
        }
    }
    // a module several candidates name answers to the first
    for (path, alias) in dyn_roots {
        if live.contains(alias) && !memo.contains_key(path) {
            let suffix = alias.trim_start_matches("__dyn_ns_");
            memo.insert(path, format!("__dyn_memo_{suffix}"));
            tla.extend(suspends(ast, &candidates[alias]).then_some(path));
        }
    }
    let below_of = |p: &PathBuf| -> Vec<PathBuf> {
        let mut order = graph.post_order_from(p);
        order.retain(|q| q != p && memo.contains_key(q));
        order
    };
    let is_async = |p: &PathBuf| tla.contains(p) || below_of(p).iter().any(|q| tla.contains(q));
    let how = |p: &PathBuf, own: bool| -> Option<AsyncEval> {
        let wait: Vec<String> = below_of(p)
            .iter()
            .filter(|q| is_async(q))
            .map(|q| memo[q].clone())
            .collect();
        (own || !wait.is_empty()).then_some(AsyncEval { tla: own, wait })
    };
    let mut out = AsyncPlan::default();
    for (path, _) in below.iter().copied() {
        if let Some(h) = how(path, tla.contains(path)) {
            out.modules.insert(path.clone(), h);
        }
    }
    for (path, alias) in dyn_roots {
        let Some(body) = candidates.get(alias) else {
            continue;
        };
        if let Some(h) = how(path, suspends(ast, body)) {
            out.candidates.insert(alias.clone(), h);
        }
    }
    out
}

/// The switch off: no module below a candidate has an evaluation of
/// its own, so only a candidate whose body suspends is asynchronous.
pub(in crate::modules) fn plan_off(
    ast: &Ast,
    candidates: &HashMap<String, Vec<Stmt>>,
) -> AsyncPlan {
    let candidates = candidates
        .iter()
        .filter(|(_, body)| suspends(ast, body))
        .map(|(alias, _)| {
            let how = AsyncEval {
                tla: true,
                wait: Vec::new(),
            };
            (alias.clone(), how)
        })
        .collect();
    AsyncPlan {
        modules: HashMap::new(),
        candidates,
    }
}

fn suspends(ast: &Ast, body: &[Stmt]) -> bool {
    body.iter().any(|s| stmt_suspends(ast, s))
}
