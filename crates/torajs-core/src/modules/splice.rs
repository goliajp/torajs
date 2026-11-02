//! Injection splice — the final "prepend the resolver's output to the
//! entry" step and its span-reset walk, split from `modules.rs` when
//! the 423-01 deconflict wiring pushed it past the 500-line limit.

use crate::ast::{Ast, Stmt};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use super::defer_phase::{DeferState, Plan, link_dyn_candidates};
use super::dyn_body::{self, DynBodies};
use super::dyn_import;
use super::dyn_import_dispatcher;
use super::dyn_import_eval::{self, DepCall};
use super::dyn_import_poison;
use super::graph::ModuleGraph;
use super::namespace_objlit::{materialize_pending_namespaces, sorted_exports};
use super::ns_tables::NsTables;
use super::{dead_lib_exprs, static_resolution};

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
    let lib_poisoned = static_resolution::finalize(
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
        &lib_poisoned,
        dyn_bodies,
        defer,
        entry_seed,
    );
    dead_lib_exprs::sweep(ast, entry_expr_len);
    Ok(())
}

/// The resolver's final assembly, moved from `resolve_imports` when
/// its function budget ran out: order the per-path injections by
/// dependency post-order (§16.2.1.5), append the dyn-import
/// dispatcher (426-01 poison verdicts computed here — after every
/// injection is known — joined by the nested-ledger verdicts
/// `finalize` handed over), materialize the pending namespace objects,
/// inline the dyn-ns object literals, and splice the lot into the
/// entry.
#[allow(clippy::too_many_arguments)]
pub(super) fn assemble_and_splice(
    ast: &mut Ast,
    graph: &ModuleGraph,
    mut injections_by_path: HashMap<PathBuf, Vec<Stmt>>,
    dyn_table: &[(String, dyn_import::DynTarget)],
    ns: &NsTables,
    ambiguous_locals: &HashSet<String>,
    lib_poisoned: &HashSet<String>,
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
    let mut injections: Vec<Stmt> = Vec::new();
    // where each module's own statements begin — a module's namespace
    // object goes in front of them (`materialize_pending_namespaces`)
    let mut section_start: HashMap<PathBuf, usize> = HashMap::new();
    for path in order {
        if let Some(stmts) = injections_by_path.remove(&path) {
            section_start.insert(path, injections.len());
            injections.extend(stmts);
        }
    }
    if ast.dyn_import_present {
        let dispatcher = dyn_dispatcher(
            ast,
            &mut injections,
            DispatchInputs {
                dyn_table,
                ns,
                ambiguous_locals,
                lib_poisoned,
                dyn_bodies,
                graph,
                plan: plan.as_ref(),
                dyn_roots: &entry_seed.dyn_roots,
            },
        );
        injections.extend(dispatcher);
    }
    materialize_pending_namespaces(ast, &mut injections, ns, &section_start);
    if let Some(plan) = &plan {
        super::defer_phase::land_groups(ast, &mut injections, defer, plan, graph, ns);
    }
    splice_injections(ast, injections);
}

/// What the dyn-import dispatcher is built from.
struct DispatchInputs<'a> {
    dyn_table: &'a [(String, dyn_import::DynTarget)],
    ns: &'a NsTables,
    ambiguous_locals: &'a HashSet<String>,
    lib_poisoned: &'a HashSet<String>,
    dyn_bodies: &'a DynBodies,
    graph: &'a ModuleGraph,
    /// The `import defer` plan, when the program defers a module: a
    /// candidate of a waiting module evaluates it through its unit.
    plan: Option<&'a Plan>,
    dyn_roots: &'a [(PathBuf, String)],
}

/// The dyn-import dispatcher, with the 426-01 poison verdicts computed
/// over every injection the walk made; the module evaluation functions
/// the import-time bodies need land in `injections` first.
fn dyn_dispatcher(ast: &mut Ast, injections: &mut Vec<Stmt>, d: DispatchInputs) -> Vec<Stmt> {
    let mut poisoned = dyn_import_poison::poisoned_candidates(
        d.dyn_table,
        &d.ns.accums,
        injections,
        d.ambiguous_locals,
    );
    // A candidate whose graph carries an unresolvable lib
    // ImportEntry (§16.2.1.6.4 step 7) rejects the same way.
    poisoned.extend(d.lib_poisoned.iter().cloned());
    // Each candidate's sorted export list — from its BFS accum, or
    // (a repeat request of an already-walked module) from the
    // fields remembered per path.
    let mut dyn_ns_fields: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (alias, acc) in &d.ns.accums {
        if alias.starts_with("__dyn_ns_") {
            dyn_ns_fields.insert(alias.clone(), sorted_exports(acc.fields()));
        }
    }
    for (alias, fields) in &d.ns.dyn_ns_repeat {
        dyn_ns_fields.insert(alias.clone(), sorted_exports(fields));
    }
    let (mut candidate_bodies, deps) = import_time_bodies(
        ast,
        injections,
        d.dyn_bodies,
        d.dyn_table,
        &poisoned,
        d.graph,
        d.dyn_roots,
        d.plan,
    );
    if let Some(plan) = d.plan {
        candidate_bodies = link_dyn_candidates(ast, plan, d.dyn_roots, &candidate_bodies);
    }
    dyn_import_dispatcher::synth_dispatcher(
        ast,
        d.dyn_table,
        &poisoned,
        &candidate_bodies,
        &dyn_ns_fields,
        &d.ns.dyn_ns_shared,
        deps.as_ref(),
    )
}

/// Per candidate alias, the evaluations it runs first.
type CandidateDeps = HashMap<String, Vec<DepCall>>;

/// Per candidate alias, the statements its evaluation function runs and
/// the evaluation functions it calls first. With the switch off
/// (`DynBodies::enabled`), each candidate's own statements and no
/// calls (`None`: every evaluation function as before the import-time
/// bodies); on, the modules below the candidates get theirs first
/// (`dyn_import_eval::synth_module_evals`).
// the dispatcher inputs the bodies are built from
#[allow(clippy::too_many_arguments)]
fn import_time_bodies(
    ast: &mut Ast,
    injections: &mut Vec<Stmt>,
    dyn_bodies: &DynBodies,
    dyn_table: &[(String, dyn_import::DynTarget)],
    poisoned: &HashSet<String>,
    graph: &ModuleGraph,
    dyn_roots: &[(PathBuf, String)],
    plan: Option<&Plan>,
) -> (HashMap<String, Vec<Stmt>>, Option<CandidateDeps>) {
    let candidate_bodies = dyn_bodies.candidate_bodies(dyn_roots);
    if !dyn_bodies.enabled() {
        return (candidate_bodies, None);
    }
    let module_evals =
        dyn_import_eval::synth_module_evals(ast, injections, dyn_bodies.deferred_modules());
    let live: HashSet<String> = dyn_table
        .iter()
        .filter_map(|(_, t)| match t {
            dyn_import::DynTarget::Namespace { ns, .. } => Some(ns),
            dyn_import::DynTarget::SyntaxError(_) => None,
        })
        .filter(|ns| !poisoned.contains(ns.as_str()))
        .filter(|ns| {
            candidate_bodies
                .get(ns.as_str())
                .is_some_and(|b| dyn_body::runs_anything(ast, b))
        })
        .cloned()
        .collect();
    let deps = candidate_deps(graph, dyn_roots, &live, &module_evals, plan);
    (candidate_bodies, Some(deps))
}

/// Per candidate alias, the evaluation functions its `__dyn_eval_c<k>`
/// calls before its own body: from the candidate's module, in
/// dependency post-order (`ModuleGraph::post_order_from`), each module
/// that waits for an `import()` — one with a function of its own in
/// `module_evals`, or another candidate in `live` (its body not empty)
/// — or for a deferred namespace's first read too, a group's walk
/// having collected its body (`plan`'s units; §16.2.1.5.3.1 evaluates
/// it with whichever importer comes first). A static module ran at
/// program start and is never among them (`dyn_body`).
fn candidate_deps(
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
