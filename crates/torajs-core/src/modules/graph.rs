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
    /// The same with the deferred ones, each marked, when there are any
    /// ([`Self::defer_steps_since`]).
    pub(super) root_steps: Vec<(PathBuf, bool)>,
    /// Requester → requested, in clause order, first walk wins.
    edges: HashMap<PathBuf, Vec<PathBuf>>,
    /// The same without `import defer` requests: a deferred module is
    /// loaded with its importer but evaluates when its namespace is
    /// first read (`defer_phase`), so it is not one of the importer's
    /// evaluation dependencies.
    eval_edges: HashMap<PathBuf, Vec<PathBuf>>,
    /// Per module that requests something deferred, its requests in
    /// clause order, each marked deferred or not: where a deferred
    /// module's asynchronous dependencies evaluate ([`Self::order_with`]).
    steps: HashMap<PathBuf, Vec<(PathBuf, bool)>>,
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

    /// The requests past `mark`, each marked deferred or not, when at
    /// least one is deferred.
    pub(super) fn defer_steps_since(
        work: &VecDeque<WorkItem>,
        mark: usize,
    ) -> Option<Vec<(PathBuf, bool)>> {
        let requests = work.iter().skip(mark).filter(|w| !w.types_only);
        if !requests.clone().any(|w| w.deferred) {
            return None;
        }
        let mut out: Vec<(PathBuf, bool)> = Vec::new();
        for w in requests {
            let step = (w.path.clone(), w.deferred);
            if !out.contains(&step) {
                out.push(step);
            }
        }
        Some(out)
    }

    pub(super) fn record_steps(&mut self, path: PathBuf, steps: Vec<(PathBuf, bool)>) {
        let slot = self.steps.entry(path).or_default();
        for s in steps {
            if !slot.contains(&s) {
                slot.push(s);
            }
        }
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

    /// [`Self::evaluation_order`] where a deferred request stands for
    /// the asynchronous dependencies `gathered` holds for its module
    /// (§16.2.1.5.3.1 InnerModuleEvaluation step 11), with the span
    /// each module is evaluating over.
    pub(super) fn order_with(&self, gathered: &HashMap<PathBuf, Vec<PathBuf>>) -> EvalOrder {
        let mut walk = OrderWalk {
            graph: self,
            gathered,
            out: EvalOrder::default(),
            index: HashMap::new(),
            low: HashMap::new(),
            stack: Vec::new(),
        };
        for (root, deferred) in &self.root_steps {
            walk.step(root, *deferred);
        }
        for root in self.roots.iter().chain(self.walked.iter()) {
            walk.visit(root);
        }
        walk.out
    }

    /// Whether some request is an `import defer`: [`Self::order_with`]
    /// then needs the deferred modules' asynchronous dependencies.
    pub(super) fn defers(&self) -> bool {
        !self.steps.is_empty() || self.root_steps.iter().any(|(_, d)| *d)
    }

    /// What `path` requests, deferred requests included.
    pub(super) fn requests(&self, path: &PathBuf) -> &[PathBuf] {
        self.edges.get(path).map_or(&[], Vec::as_slice)
    }

    /// What `path` requests for its own evaluation.
    pub(super) fn eval_requests(&self, path: &PathBuf) -> &[PathBuf] {
        self.eval_edges.get(path).map_or(&[], Vec::as_slice)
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

    /// Depth-first post-order from one module: what it requests for its
    /// evaluation, transitively, before itself — the order §16.2.1.5.3
    /// runs the bodies of an `import()` target's graph in.
    pub(super) fn post_order_from(&self, root: &PathBuf) -> Vec<PathBuf> {
        let mut seen: HashSet<PathBuf> = HashSet::new();
        let mut order: Vec<PathBuf> = Vec::new();
        Self::visit(&self.eval_edges, root, &mut seen, &mut order);
        order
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

/// The evaluation order, and per module the positions in it between
/// which the module is evaluating: from its own visit on (its status
/// is evaluating while its requests run, §16.2.1.5.3.1 step 4) until
/// the root of its strongly connected component is done (step 16).
#[derive(Default)]
pub(super) struct EvalOrder {
    pub(super) order: Vec<PathBuf>,
    pub(super) span: HashMap<PathBuf, (usize, usize)>,
}

/// Tarjan's walk over the evaluation requests: the post-order is the
/// one the plain depth-first visit gives, and the low links find the
/// component roots.
struct OrderWalk<'a> {
    graph: &'a ModuleGraph,
    gathered: &'a HashMap<PathBuf, Vec<PathBuf>>,
    out: EvalOrder,
    index: HashMap<PathBuf, usize>,
    low: HashMap<PathBuf, usize>,
    stack: Vec<PathBuf>,
}

impl OrderWalk<'_> {
    /// An eager request visits its module; a deferred one visits the
    /// asynchronous dependencies gathered for it.
    fn step(&mut self, d: &PathBuf, deferred: bool) {
        for n in self.next(d, deferred) {
            self.visit(&n);
        }
    }

    fn next(&self, d: &PathBuf, deferred: bool) -> Vec<PathBuf> {
        if deferred {
            self.gathered[d].clone()
        } else {
            vec![d.clone()]
        }
    }

    fn step_from(&mut self, node: &PathBuf, d: &PathBuf, deferred: bool) {
        for n in self.next(d, deferred) {
            self.visit(&n);
            if self.stack.contains(&n) {
                let low = self.low[node].min(self.low[&n]).min(self.index[&n]);
                self.low.insert(node.clone(), low);
            }
        }
    }

    fn visit(&mut self, node: &PathBuf) {
        if self.index.contains_key(node) {
            return;
        }
        let k = self.index.len();
        self.index.insert(node.clone(), k);
        self.low.insert(node.clone(), k);
        self.stack.push(node.clone());
        let start = self.out.order.len();
        match self.graph.steps.get(node) {
            Some(steps) => {
                for (d, deferred) in steps {
                    self.step_from(node, d, *deferred);
                }
            }
            None => {
                for d in self.graph.eval_requests(node) {
                    self.step_from(node, d, false);
                }
            }
        }
        self.out.order.push(node.clone());
        self.out.span.insert(node.clone(), (start, start));
        if self.low[node] == self.index[node] {
            let end = self.out.order.len() - 1;
            while let Some(m) = self.stack.pop() {
                self.out.span.entry(m.clone()).or_default().1 = end;
                if m == *node {
                    break;
                }
            }
        }
    }
}
