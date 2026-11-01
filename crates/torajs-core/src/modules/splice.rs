//! Injection splice — the final "prepend the resolver's output to the
//! entry" step and its span-reset walk, split from `modules.rs` when
//! the 423-01 deconflict wiring pushed it past the 500-line limit.

use crate::ast::{Ast, Stmt};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use super::defer_phase::link_dyn_candidates;
use super::dyn_import;
use super::dyn_import_dispatcher;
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
    dyn_eval_bodies: &HashMap<String, Vec<Stmt>>,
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
        dyn_eval_bodies,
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
    dyn_eval_bodies: &HashMap<String, Vec<Stmt>>,
    defer: &super::defer_phase::DeferState,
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
        let linked = plan
            .as_ref()
            .map(|p| link_dyn_candidates(ast, p, &entry_seed.dyn_roots, dyn_eval_bodies));
        let dispatcher = dyn_dispatcher(
            ast,
            &injections,
            dyn_table,
            ns,
            ambiguous_locals,
            lib_poisoned,
            linked.as_ref().unwrap_or(dyn_eval_bodies),
        );
        injections.extend(dispatcher);
    }
    materialize_pending_namespaces(ast, &mut injections, ns, &section_start);
    if let Some(plan) = &plan {
        super::defer_phase::land_groups(ast, &mut injections, defer, plan, graph, ns);
    }
    splice_injections(ast, injections);
}

/// The dyn-import dispatcher, with the 426-01 poison verdicts computed
/// over every injection the walk made.
fn dyn_dispatcher(
    ast: &mut Ast,
    injections: &[Stmt],
    dyn_table: &[(String, dyn_import::DynTarget)],
    ns: &NsTables,
    ambiguous_locals: &HashSet<String>,
    lib_poisoned: &HashSet<String>,
    dyn_eval_bodies: &HashMap<String, Vec<Stmt>>,
) -> Vec<Stmt> {
    let mut poisoned =
        dyn_import_poison::poisoned_candidates(dyn_table, &ns.accums, injections, ambiguous_locals);
    // A candidate whose graph carries an unresolvable lib
    // ImportEntry (§16.2.1.6.4 step 7) rejects the same way.
    poisoned.extend(lib_poisoned.iter().cloned());
    // Each candidate's sorted export list — from its BFS accum, or
    // (a repeat request of an already-walked module) from the
    // fields remembered per path.
    let mut dyn_ns_fields: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (alias, acc) in &ns.accums {
        if alias.starts_with("__dyn_ns_") {
            dyn_ns_fields.insert(alias.clone(), sorted_exports(acc.fields()));
        }
    }
    for (alias, fields) in &ns.dyn_ns_repeat {
        dyn_ns_fields.insert(alias.clone(), sorted_exports(fields));
    }
    dyn_import_dispatcher::synth_dispatcher(
        ast,
        dyn_table,
        &poisoned,
        dyn_eval_bodies,
        &dyn_ns_fields,
        &ns.dyn_ns_shared,
    )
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
