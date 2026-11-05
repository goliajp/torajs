//! The evaluation of a static module graph with top-level await
//! (§16.2.1.5.3). Every module the entry reaches statically is spliced
//! into one program, run in dependency post-order; a module that awaits
//! at its top level would then suspend the whole program, and the
//! modules after it would run only once it settles. The spec runs them
//! in the same synchronous pass: InnerModuleEvaluation executes a module
//! with no asynchronous dependency at once, starts a module with
//! top-level await (ExecuteAsyncModule), and leaves a module that
//! depends on an asynchronous one waiting for it
//! (`[[PendingAsyncDependencies]]`) until AsyncModuleExecutionFulfilled
//! runs it.
//!
//! So, per asynchronous module (one with a top-level `await` or `for
//! await` of its own, or one a module it requests is), its statements
//! move into a run function, an async one for a module that awaits
//! itself; its declarations stay at the top level, their
//! initializations waiting in the run function (`lib_walk::defer_init`).
//! The synchronous pass keeps every other module in place and, at each
//! asynchronous module's post-order place, arms its record
//! (`helper`): from there the records play §16.2.1.5.3.2-.4 out. The
//! entry is one of them, and the program's top level ends awaiting its
//! evaluation, so a rejection is reported and an evaluation that never
//! settles exits as one top-level await does.
//!
//! Only a program that needs it takes this path, and only when it moves
//! nothing observable but the order; any other keeps the single body:
//! no `import()` and no `import defer` (their evaluations hang on the
//! single body), no asynchronous module in an import cycle, and every
//! asynchronous module's statements move whole (`body::movable`).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::ast::{Ast, Stmt, body_awaits};
use crate::modules::graph::ModuleGraph;

mod body;
mod helper;

/// One asynchronous module, at its place among them in post-order (its
/// `[[AsyncEvaluationOrder]]`).
struct Node {
    /// `None` for the entry
    path: Option<PathBuf>,
    tla: bool,
    pending: usize,
    parents: Vec<usize>,
}

/// The statements the program starts with when it evaluates its static
/// graph asynchronously, every asynchronous module's section and the
/// entry rewritten; nothing, and nothing rewritten, otherwise.
pub(super) fn split_evaluation(
    ast: &mut Ast,
    graph: &ModuleGraph,
    order: &[PathBuf],
    sections: &mut HashMap<PathBuf, Vec<Stmt>>,
    entry: Option<&PathBuf>,
) -> Vec<Stmt> {
    let Some(nodes) = plan(ast, graph, order, sections, entry) else {
        return Vec::new();
    };
    let mut head = helper::parse(ast);
    // a record names its parents', which come later in post-order
    for k in (0..nodes.len()).rev() {
        let n = &nodes[k];
        head.push(helper::record(ast, k, n.tla, n.pending, &n.parents));
    }
    for (k, n) in nodes.iter().enumerate() {
        let stmts = match &n.path {
            Some(p) => sections.remove(p).unwrap_or_default(),
            None => std::mem::take(&mut ast.stmts),
        };
        let (mut kept, run) = body::split(ast, stmts, k);
        kept.push(helper::run_fn(ast, k, n.tla, run));
        kept.push(helper::arm(ast, k));
        match &n.path {
            Some(p) => {
                sections.insert(p.clone(), kept);
            }
            None => {
                kept.push(helper::await_root(ast, k));
                ast.stmts = kept;
            }
        }
    }
    head
}

/// The asynchronous modules, the entry last, when the program takes the
/// path (module doc).
fn plan(
    ast: &Ast,
    graph: &ModuleGraph,
    order: &[PathBuf],
    sections: &HashMap<PathBuf, Vec<Stmt>>,
    entry: Option<&PathBuf>,
) -> Option<Vec<Node>> {
    let tla: HashSet<&PathBuf> = order
        .iter()
        .filter(|p| body_awaits(ast, section_of(sections, p)))
        .collect();
    if tla.is_empty() || ast.dyn_import_present {
        return None;
    }
    // a module requesting the entry back reads it as a module of its own
    let entry = entry?;
    if order
        .iter()
        .any(|p| p.canonicalize().ok().as_ref() == Some(entry))
    {
        return None;
    }
    let in_order: HashSet<&PathBuf> = order.iter().collect();
    let deps = |reqs: &[PathBuf]| -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = Vec::new();
        for d in reqs.iter().filter(|d| in_order.contains(d)) {
            if !out.contains(d) {
                out.push(d.clone());
            }
        }
        out
    };
    let mut is_async: HashSet<&PathBuf> = HashSet::new();
    for p in order {
        let waits = deps(graph.eval_requests(p))
            .iter()
            .any(|d| is_async.contains(d));
        if tla.contains(p) || waits {
            is_async.insert(p);
        }
    }
    let asyncs: Vec<&PathBuf> = order.iter().filter(|p| is_async.contains(p)).collect();
    let in_cycle =
        |p: &PathBuf| (graph.eval_requests(p).iter()).any(|d| graph.post_order_from(d).contains(p));
    if asyncs
        .iter()
        .any(|p| in_cycle(p) || !body::movable(ast, section_of(sections, p)))
        || !body::movable(ast, &ast.stmts)
    {
        return None;
    }
    let place: HashMap<&PathBuf, usize> = asyncs.iter().enumerate().map(|(k, p)| (*p, k)).collect();
    let mut nodes: Vec<Node> = Vec::new();
    let requests = asyncs.iter().map(|p| (Some(*p), graph.eval_requests(p)));
    for (k, (path, reqs)) in requests.chain([(None, &graph.roots[..])]).enumerate() {
        let waits: Vec<usize> = (deps(reqs).iter())
            .filter_map(|d| place.get(d).copied())
            .collect();
        for &w in &waits {
            nodes[w].parents.push(k);
        }
        let own = match path {
            Some(p) => tla.contains(p),
            None => body_awaits(ast, &ast.stmts),
        };
        nodes.push(Node {
            path: path.cloned(),
            tla: own,
            pending: waits.len(),
            parents: Vec::new(),
        });
    }
    // an entry that reaches no asynchronous module would never run: the
    // walk met them only through requests it dropped
    (nodes.last()?.pending > 0).then_some(nodes)
}

fn section_of<'a>(sections: &'a HashMap<PathBuf, Vec<Stmt>>, p: &PathBuf) -> &'a [Stmt] {
    sections.get(p).map_or(&[], Vec::as_slice)
}
