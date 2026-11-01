//! The module graph the resolver builds as it walks.
//!
//! `modules.rs` answers "what does each module contribute"; this file
//! answers the one question that has to be settled before those
//! contributions can be spliced back together — in what order do the
//! modules evaluate (ES §16.2.1.5).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;

use super::WorkItem;

/// Which module requested which, in source order — enough to replay
/// §16.2.1.5's rule that a module body runs only after every module it
/// requests has run.
///
/// The resolver drains its worklist breadth-first, so the order it
/// walks modules in is the opposite of the order they must evaluate
/// in. Rather than reshape the walk, each module's injected statements
/// are held aside and reassembled here in post-order.
#[derive(Default)]
pub(super) struct ModuleGraph {
    /// Entry-file requests, in the order their clauses appear (the
    /// deferred ones left out).
    pub(super) roots: Vec<PathBuf>,
    /// Requester → requested, in clause order, first walk wins.
    edges: HashMap<PathBuf, Vec<PathBuf>>,
    /// The same without `import defer` requests: a deferred module is
    /// loaded with its importer but evaluates when its namespace is
    /// first read (`defer_phase`), so it is not one of the importer's
    /// evaluation dependencies.
    eval_edges: HashMap<PathBuf, Vec<PathBuf>>,
    /// Insertion order of `edges`, so a module the walk reached but
    /// the entry file cannot (only possible through a request the
    /// filter deduplicated away) still gets emitted.
    walked: Vec<PathBuf>,
}

impl ModuleGraph {
    /// The paths a walk just pushed onto the worklist. Everything past
    /// `mark` was appended by the walk that ran after the mark was
    /// taken, which is exactly that module's request list — so no
    /// caller has to thread its own identity down into the helpers.
    pub(super) fn edges_since(&self, work: &VecDeque<WorkItem>, mark: usize) -> Vec<PathBuf> {
        Self::requested(work, mark, true)
    }

    /// [`Self::edges_since`] without the deferred requests.
    pub(super) fn eval_edges_since(&self, work: &VecDeque<WorkItem>, mark: usize) -> Vec<PathBuf> {
        Self::requested(work, mark, false)
    }

    fn requested(work: &VecDeque<WorkItem>, mark: usize, deferred: bool) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = Vec::new();
        // a type-only request is erased source, not a module request
        let requests = work.iter().skip(mark).filter(|w| !w.types_only);
        for WorkItem { path, .. } in requests.filter(|w| deferred || !w.deferred) {
            if !out.contains(path) {
                out.push(path.clone());
            }
        }
        out
    }

    pub(super) fn record(&mut self, path: PathBuf, deps: Vec<PathBuf>, eval_deps: Vec<PathBuf>) {
        if !self.edges.contains_key(&path) {
            self.walked.push(path.clone());
        }
        // A second walk of the same module asks for names the first did
        // not, and can therefore reach modules the first never named.
        for (map, deps) in [(&mut self.edges, deps), (&mut self.eval_edges, eval_deps)] {
            let slot = map.entry(path.clone()).or_default();
            for d in deps {
                if !slot.contains(&d) {
                    slot.push(d);
                }
            }
        }
    }

    /// Depth-first post-order from the entry's requests: dependencies
    /// first, each module once. A cycle stops at the member already on
    /// the stack — the spec does the same, evaluating whichever member
    /// the cycle was entered through only once.
    pub(super) fn evaluation_order(&self) -> Vec<PathBuf> {
        let mut order: Vec<PathBuf> = Vec::new();
        let mut seen: HashSet<PathBuf> = HashSet::new();
        for root in self.roots.iter().chain(self.walked.iter()) {
            Self::visit(&self.eval_edges, root, &mut seen, &mut order);
        }
        order
    }

    /// Every module reachable from `roots` through recorded requests
    /// (roots included) — the nested ledger's split between "fails
    /// the build" (a static clause reaches the requester) and
    /// "rejects one candidate's promise" (only a §13.3.10 candidate
    /// does).
    pub(super) fn reachable(&self, roots: &[PathBuf]) -> HashSet<PathBuf> {
        let mut seen: HashSet<PathBuf> = HashSet::new();
        let mut order: Vec<PathBuf> = Vec::new();
        for root in roots {
            Self::visit(&self.edges, root, &mut seen, &mut order);
        }
        seen
    }

    /// Does `from` evaluate `to` (itself included) through its
    /// non-deferred requests?
    pub(super) fn eval_reaches(&self, from: &PathBuf, to: &PathBuf) -> bool {
        let mut seen: HashSet<PathBuf> = HashSet::new();
        let mut order: Vec<PathBuf> = Vec::new();
        Self::visit(&self.eval_edges, from, &mut seen, &mut order);
        seen.contains(to)
    }

    fn visit(
        edges: &HashMap<PathBuf, Vec<PathBuf>>,
        node: &PathBuf,
        seen: &mut HashSet<PathBuf>,
        order: &mut Vec<PathBuf>,
    ) {
        if !seen.insert(node.clone()) {
            return;
        }
        if let Some(deps) = edges.get(node) {
            for d in deps {
                Self::visit(edges, d, seen, order);
            }
        }
        order.push(node.clone());
    }
}
