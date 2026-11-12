//! What has to be settled before the module sections are spliced: which
//! waiting modules an asynchronous dependency pulls back to program
//! start, the evaluation order that places them, the evaluation units
//! that get a status record, and the stretches of the program during
//! which a unit cannot evaluate synchronously.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::ast::{Ast, BinOp, Expr, Stmt};

use super::super::graph::{EvalOrder, ModuleGraph};
use super::DeferState;
use super::land::{ident, set_memo};

/// One status record and evaluation function: a waiting module, or a
/// group root that evaluates at program start (its deferred namespace
/// still needs a record to read).
pub(in crate::modules) struct Unit {
    pub(super) path: PathBuf,
    /// The waiting module it runs, `None` for a root evaluated at start.
    pub(super) waiting: Option<usize>,
    /// The units whose status decides whether this one is ready: the
    /// waiting modules it reaches through any request, itself included.
    pub(super) reach: Vec<usize>,
    /// The `import()` candidates (their namespace aliases) whose walk
    /// collected the body of a module it reaches
    /// (`DeferState::dyn_owned`): one evaluating there (state 1 in
    /// either kind of memo) is not ready either.
    pub(super) dyn_reach: Vec<String>,
    /// How many of the module evaluations it reaches are running when
    /// the program starts (the entry's).
    pub(super) blocked: u32,
}

pub(in crate::modules) struct Plan {
    pub(in crate::modules) eval: EvalOrder,
    pub(super) units: Vec<Unit>,
    pub(super) unit_of: HashMap<PathBuf, usize>,
}

impl Plan {
    pub(in crate::modules) fn waiting_unit(&self, path: &PathBuf) -> Option<usize> {
        self.unit_of
            .get(path)
            .copied()
            .filter(|&u| self.units[u].waiting.is_some())
    }
}

/// §16.2.1.5.3.2 GatherAsynchronousTransitiveDependencies: the importer
/// of a deferred module evaluates the nearest modules under it that hold
/// a top-level `await` (and what they import); the deferred module and
/// its other synchronous dependencies keep waiting. Those modules'
/// statements go back to their own sections, which the evaluation order
/// places where the deferred request stands. Then every unit gets the
/// statements that count the module evaluations it reaches while they
/// run (§16.2.1.4.1.2 ReadyForSyncExecution).
pub(in crate::modules) fn plan(
    ast: &mut Ast,
    d: &DeferState,
    graph: &ModuleGraph,
    by_path: &mut HashMap<PathBuf, Vec<Stmt>>,
    entry_path: &Option<PathBuf>,
) -> Plan {
    let tla: Vec<bool> = d
        .waiting
        .iter()
        .map(|w| w.body.iter().any(|s| crate::ast::stmt_has_await(ast, s)))
        .collect();
    let mut gathered: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    for g in &d.groups {
        let mut found: Vec<PathBuf> = Vec::new();
        gather(d, graph, &tla, &g.root, &mut HashSet::new(), &mut found);
        gathered.insert(g.root.clone(), found);
    }
    let mut early: HashSet<usize> = HashSet::new();
    for a in gathered.values().flatten() {
        mark_early(d, graph, a, &mut early);
    }
    for &k in &early {
        let w = &d.waiting[k];
        by_path
            .entry(w.path.clone())
            .or_default()
            .extend(w.body.iter().cloned());
    }
    let eval = graph.order_with(&gathered);
    let mut plan = Plan {
        eval,
        units: Vec::new(),
        unit_of: HashMap::new(),
    };
    for (k, w) in d.waiting.iter().enumerate() {
        if !early.contains(&k) {
            plan.unit_of.insert(w.path.clone(), plan.units.len());
            plan.units.push(unit(w.path.clone(), Some(k)));
        }
    }
    for g in &d.groups {
        if !plan.unit_of.contains_key(&g.root) {
            plan.unit_of.insert(g.root.clone(), plan.units.len());
            plan.units.push(unit(g.root.clone(), None));
        }
    }
    for u in 0..plan.units.len() {
        count_windows(ast, &mut plan, u, graph, &d.dyn_owned, by_path, entry_path);
    }
    plan
}

fn unit(path: PathBuf, waiting: Option<usize>) -> Unit {
    Unit {
        path,
        waiting,
        reach: Vec::new(),
        dyn_reach: Vec::new(),
        blocked: 0,
    }
}

/// The asynchronous modules the evaluation of `m` reaches first, through
/// any request; a module already evaluated or evaluating at program
/// start (one that does not wait) ends the branch.
fn gather(
    d: &DeferState,
    graph: &ModuleGraph,
    tla: &[bool],
    m: &PathBuf,
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<PathBuf>,
) {
    if !seen.insert(m.clone()) {
        return;
    }
    let Some(&k) = d.waiting_of.get(m) else {
        return;
    };
    if tla[k] {
        out.push(m.clone());
        return;
    }
    for r in graph.requests(m) {
        gather(d, graph, tla, r, seen, out);
    }
}

/// `m` and the waiting modules its evaluation runs.
fn mark_early(d: &DeferState, graph: &ModuleGraph, m: &PathBuf, early: &mut HashSet<usize>) {
    let Some(&k) = d.waiting_of.get(m) else {
        return;
    };
    if !early.insert(k) {
        return;
    }
    for r in graph.eval_requests(m) {
        mark_early(d, graph, r, early);
    }
}

/// Fills the unit's `reach`, and for each module evaluated with the
/// program that it reaches through any request, counts that module's
/// evaluation span: one up in front of the first section inside it, one
/// down after the last (the entry's span is the whole program).
fn count_windows(
    ast: &mut Ast,
    plan: &mut Plan,
    u: usize,
    graph: &ModuleGraph,
    dyn_owned: &HashMap<PathBuf, String>,
    by_path: &mut HashMap<PathBuf, Vec<Stmt>>,
    entry_path: &Option<PathBuf>,
) {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut todo: Vec<PathBuf> = vec![plan.units[u].path.clone()];
    let mut reach: Vec<usize> = Vec::new();
    let mut running: Vec<PathBuf> = Vec::new();
    while let Some(p) = todo.pop() {
        if !seen.insert(p.clone()) {
            continue;
        }
        match plan.waiting_unit(&p) {
            Some(v) => reach.push(v),
            None => running.push(p.clone()),
        }
        if let Some(alias) = dyn_owned.get(&p) {
            plan.units[u].dyn_reach.push(alias.clone());
        }
        todo.extend(graph.requests(&p).iter().cloned());
    }
    reach.sort_unstable();
    plan.units[u].reach = reach;
    let memo = super::land::memo_name(u);
    for p in running {
        if entry_path.as_ref() == Some(&p) {
            plan.units[u].blocked += 1;
            let done = step(ast, &memo, BinOp::Sub);
            ast.stmts.push(done);
            continue;
        }
        let (start, end) = plan.eval.span[&p];
        let inside = &plan.eval.order[start..=end];
        let first = inside.iter().find(|q| by_path.contains_key(*q));
        let last = inside.iter().rev().find(|q| by_path.contains_key(*q));
        let (Some(first), Some(last)) = (first, last) else {
            continue;
        };
        let up = step(ast, &memo, BinOp::Add);
        let down = step(ast, &memo, BinOp::Sub);
        by_path
            .get_mut(first)
            .expect("a section found above")
            .insert(0, up);
        let last = by_path.get_mut(last).expect("a section found above");
        last.push(down);
        // a root the program evaluates in place (not one an `import()`
        // candidate holds the body of) records its evaluation
        // once its section ran (§16.2.1.4.1.2: an evaluated module is
        // ready, whatever it reaches)
        let root = p == plan.units[u].path && plan.units[u].waiting.is_none();
        if root && !dyn_owned.contains_key(&p) {
            last.push(set_memo(ast, &memo, "state", Expr::Number(2.0)));
        }
    }
}

/// `<memo>.blocked = <memo>.blocked ± 1;`
fn step(ast: &mut Ast, memo: &str, op: BinOp) -> Stmt {
    let obj = ident(ast, memo);
    let left = ast.add_expr(Expr::Member {
        obj,
        name: "blocked".to_string(),
    });
    let right = ast.add_expr(Expr::Number(1.0));
    let value = Expr::BinOp { op, left, right };
    set_memo(ast, memo, "blocked", value)
}
