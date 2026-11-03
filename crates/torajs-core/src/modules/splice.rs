//! Injection splice — the final "prepend the resolver's output to the
//! entry" step and its span-reset walk.

use crate::ast::{Ast, Stmt};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use super::defer_phase::{DeferState, Plan, link_dyn_candidates};
use super::dyn_body::DynBodies;
use super::dyn_import_eval::async_eval::{self, AsyncPlan};
use super::dyn_import_poison::Poisoned;
use super::graph::ModuleGraph;
use super::namespace_objlit::materialize_pending_namespaces;
use super::ns_tables::NsTables;
use super::{
    dead_lib_exprs, dyn_import, dyn_import_dispatcher, dyn_import_eval, static_resolution,
};

mod deps;
mod static_async;
use deps::{CandidateDeps, candidate_deps};

/// The resolver's whole tail in one call, extracted so
/// `resolve_imports` stays under its function budget: the §16.2.1.5/.6
/// post-BFS judgment (`static_resolution::finalize`), the final
/// assembly + splice, then the dead-copy sweep — which MUST run last,
/// because reachability is only decidable once `ast.stmts` is the
/// program that will actually compile.
#[allow(clippy::too_many_arguments)]
pub(super) fn settle_and_splice(
    ast: &mut Ast,
    graph: &ModuleGraph,
    injections_by_path: HashMap<PathBuf, Vec<Stmt>>,
    dyn_table: &[(String, dyn_import::DynTarget)],
    ns: &NsTables,
    ambiguous_locals: &HashSet<String>,
    entry_seed: &static_resolution::EntrySeed,
    nested: &[static_resolution::NestedRequest],
    dyn_bodies: &DynBodies,
    entry_self_bindings: &HashSet<String>,
    defer: &super::defer_phase::DeferState,
) -> Result<(), String> {
    // an `import defer` namespace binding lands with its group, after
    // the judgment
    let bound: HashSet<String> = entry_self_bindings
        .iter()
        .cloned()
        .chain(defer.aliases())
        .collect();
    let link_failing = static_resolution::finalize(
        ast,
        entry_seed,
        graph,
        nested,
        &injections_by_path,
        &ns.accums,
        ambiguous_locals,
        &bound,
    )?;
    let entry_expr_len = entry_seed.entry_expr_len;
    assemble_and_splice(
        ast,
        graph,
        injections_by_path,
        dyn_table,
        ns,
        ambiguous_locals,
        link_failing,
        dyn_bodies,
        defer,
        entry_seed,
    );
    dead_lib_exprs::sweep(ast, entry_expr_len);
    Ok(())
}

/// The resolver's final assembly: order the per-path injections by dependency post-order
/// (§16.2.1.5), append the dyn-import dispatcher (poison verdicts computed here, after every
/// injection is known, joined by the modules whose link `finalize` failed), materialize the
/// pending namespace objects (an `import()` candidate's among them), and splice the lot into
/// the entry.
#[allow(clippy::too_many_arguments)]
pub(super) fn assemble_and_splice(
    ast: &mut Ast,
    graph: &ModuleGraph,
    mut injections_by_path: HashMap<PathBuf, Vec<Stmt>>,
    dyn_table: &[(String, dyn_import::DynTarget)],
    ns: &NsTables,
    ambiguous_locals: &HashSet<String>,
    link_failing: HashSet<PathBuf>,
    dyn_bodies: &DynBodies,
    defer: &DeferState,
    entry_seed: &static_resolution::EntrySeed,
) {
    let plan = (!defer.is_empty()).then(|| {
        let entry = &entry_seed.entry_path;
        super::defer_phase::plan(ast, defer, graph, &mut injections_by_path, entry)
    });
    let order = match &plan {
        Some(p) => p.eval.order.clone(),
        None => graph.evaluation_order(),
    };
    let mut injections: Vec<Stmt> = match &plan {
        None => {
            let entry = entry_seed.entry_path.as_ref();
            static_async::split_evaluation(ast, graph, &order, &mut injections_by_path, entry)
        }
        Some(_) => Vec::new(),
    };
    // where each module's own statements begin — a module's namespace
    // object goes in front of them (`materialize_pending_namespaces`)
    let mut section_start: HashMap<PathBuf, usize> = HashMap::new();
    for path in order {
        if let Some(stmts) = injections_by_path.remove(&path) {
            section_start.insert(path, injections.len());
            injections.extend(stmts);
        }
    }
    let poisoned = Poisoned::new(
        dyn_table,
        &ns.accums,
        &injections,
        ambiguous_locals,
        link_failing,
        graph,
        &entry_seed.dyn_roots,
    );
    if ast.dyn_import_present {
        let dispatcher = dyn_dispatcher(
            ast,
            &mut injections,
            DispatchInputs {
                dyn_table,
                ns,
                poisoned: &poisoned,
                dyn_bodies,
                graph,
                plan: plan.as_ref(),
                dyn_roots: &entry_seed.dyn_roots,
            },
        );
        injections.extend(dispatcher);
    }
    materialize_pending_namespaces(ast, &mut injections, ns, &section_start, graph, &poisoned);
    if let Some(plan) = &plan {
        super::defer_phase::land_groups(ast, &mut injections, defer, plan, graph, ns, &poisoned);
    }
    splice_injections(ast, injections);
}

/// What the dyn-import dispatcher is built from.
struct DispatchInputs<'a> {
    dyn_table: &'a [(String, dyn_import::DynTarget)],
    ns: &'a NsTables,
    poisoned: &'a Poisoned,
    dyn_bodies: &'a DynBodies,
    graph: &'a ModuleGraph,
    /// The `import defer` plan, when the program defers a module: a
    /// candidate of a waiting module evaluates it through its unit.
    plan: Option<&'a Plan>,
    dyn_roots: &'a [(PathBuf, String)],
}

/// The dyn-import dispatcher; the module evaluation functions the
/// import-time bodies need land in `injections` first.
fn dyn_dispatcher(ast: &mut Ast, injections: &mut Vec<Stmt>, d: DispatchInputs) -> Vec<Stmt> {
    let (mut candidate_bodies, deps, asyncm) = import_time_bodies(
        ast,
        injections,
        d.dyn_bodies,
        d.dyn_table,
        d.poisoned,
        d.graph,
        d.dyn_roots,
        d.plan,
    );
    if let Some(plan) = d.plan {
        candidate_bodies = link_dyn_candidates(ast, plan, d.dyn_roots, &candidate_bodies);
    }
    let mut out = match asyncm.is_empty() {
        true => Vec::new(),
        false => async_eval::parse_helpers(ast),
    };
    out.extend(dyn_import_dispatcher::synth_dispatcher(
        ast,
        d.dyn_table,
        d.poisoned,
        &candidate_bodies,
        &d.ns.dyn_ns_shared,
        deps.as_ref(),
        &asyncm.candidates,
    ));
    out
}

/// Per candidate alias, the statements its evaluation function runs and
/// the evaluation functions it calls first. With the switch off
/// (`DynBodies::enabled`), each candidate's own statements and no
/// calls (`None`: every evaluation function as before the import-time
/// bodies); on, the modules below the candidates get theirs first
/// (`dyn_import_eval::synth_module_evals`). Which of them evaluate
/// asynchronously too (`async_eval::plan`).
// the dispatcher inputs the bodies are built from
#[allow(clippy::too_many_arguments)]
fn import_time_bodies(
    ast: &mut Ast,
    injections: &mut Vec<Stmt>,
    dyn_bodies: &DynBodies,
    dyn_table: &[(String, dyn_import::DynTarget)],
    poisoned: &Poisoned,
    graph: &ModuleGraph,
    dyn_roots: &[(PathBuf, String)],
    plan: Option<&Plan>,
) -> (HashMap<String, Vec<Stmt>>, Option<CandidateDeps>, AsyncPlan) {
    let candidate_bodies = dyn_bodies.candidate_bodies(dyn_roots);
    if !dyn_bodies.enabled() {
        let asyncm = async_eval::plan_off(ast, &candidate_bodies);
        return (candidate_bodies, None, asyncm);
    }
    // a module whose link fails never evaluates: its body may read a name never bound
    let below = poisoned.running_modules(ast, dyn_bodies.deferred_modules(), &candidate_bodies);
    let live: HashSet<String> = dyn_table
        .iter()
        .filter_map(|(_, t)| match t {
            dyn_import::DynTarget::Namespace { ns, .. } => Some(ns),
            dyn_import::DynTarget::SyntaxError(_) => None,
        })
        .filter(|ns| poisoned.mints_eval(ns))
        .filter(|ns| {
            candidate_bodies
                .get(ns.as_str())
                .is_some_and(|b| !b.is_empty())
        })
        .cloned()
        .collect();
    let asyncm = async_eval::plan(ast, graph, &below, &candidate_bodies, dyn_roots, &live);
    let module_evals =
        dyn_import_eval::synth_module_evals(ast, injections, &below, &asyncm.modules);
    let deps = candidate_deps(graph, dyn_roots, &live, &module_evals, plan);
    (candidate_bodies, Some(deps), asyncm)
}

/// Prepend the resolver's injected statements to the entry's own.
/// An injected lib decl's recorded span indexes the LIB file's text,
/// but every span consumer downstream (`intern_fn_source` / the
/// class-method registry) slices the MAIN file's `ast.source`: out of
/// bounds when the main file is shorter, silently wrong toString text
/// otherwise. Reset to the (0,0) "no user source" sentinel — toString
/// answers the native form.
pub(super) fn splice_injections(ast: &mut Ast, injections: Vec<Stmt>) {
    if injections.is_empty() {
        return;
    }
    let mut new_stmts = injections;
    for s in &mut new_stmts {
        clear_injected_spans(s);
    }
    new_stmts.extend(std::mem::take(&mut ast.stmts));
    ast.stmts = new_stmts;
}

/// See the injection-splice comment in [`resolve_imports`] — recurse
/// through nested fn bodies so every registry-visible declaration
/// carries the sentinel.
pub(crate) fn clear_injected_spans(s: &mut Stmt) {
    match s {
        Stmt::FnDecl { span, body, .. } => {
            *span = crate::lexer::Span { start: 0, end: 0 };
            for inner in body {
                clear_injected_spans(inner);
            }
        }
        Stmt::ClassDecl {
            methods,
            static_methods,
            ..
        } => {
            for m in methods.iter_mut().chain(static_methods.iter_mut()) {
                m.span = crate::lexer::Span { start: 0, end: 0 };
            }
        }
        _ => {}
    }
}
