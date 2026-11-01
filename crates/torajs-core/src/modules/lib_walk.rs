//! One lib-section statement through the injection walk.
//!
//! [`super::resolve_imports`] answers "which modules load, and in what
//! order"; this file answers the narrower question it has to settle for
//! every statement it meets — does this statement inject, queue a
//! further load, or drop? Split out of `modules.rs` when the
//! `export * from` arm arrived.

use crate::ast::{Ast, Stmt};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

use super::inject_export::Landings;
use super::resolve_helpers::queue_nested_import;
use super::static_resolution::RequestLedger;
use super::{
    NsAccum, WorkItem, decl_name, inject_bare_exported_decl, inject_export_inner, queue_reexport,
    queue_star_reexport,
};

mod defer_init;
mod side_effect;
use side_effect::inject_side_effect_stmt;

/// Everything the walk needs about the request that reached this lib:
/// which names the importer asked for, how it wants them spelled, and
/// the namespace accumulator when the request was `import * as ns`.
pub(super) struct LibRequest<'a> {
    pub(super) side_effect_only: bool,
    /// An `export * from` pour into another module's namespace:
    /// §16.2.3 forwards no `default`, so the default binding this
    /// walk lands (the evaluating walk's own) claims no field.
    pub(super) ns_star_feed: bool,
    pub(super) default_alias: &'a Option<String>,
    pub(super) want: &'a HashSet<&'a str>,
    pub(super) rename: &'a HashMap<&'a str, Vec<&'a str>>,
    pub(super) ns: Option<&'a mut NsAccum>,
    pub(super) bare_exports: &'a HashMap<String, String>,
    /// The other faces of each bare export, keyed by its primary face.
    pub(super) other_faces: &'a HashMap<String, Vec<String>>,
    pub(super) own_exports: &'a HashSet<String>,
    /// The path's injected-name ledger (importer-visible names plus
    /// the request sentinels — see `resolve_imports`). The walk both
    /// reads it (a decl an earlier request injected must not inject
    /// again, whichever lane asks) and writes it (so a later NAMED
    /// request for a name this walk injected filters to nothing).
    pub(super) injected: &'a mut HashSet<String>,
    /// 423-01 deconflict — mangled local name → original export
    /// spelling, for the decls this walk's census renamed. The
    /// namespace accumulator claims FIELDS by the original spelling
    /// while referencing the mangled binding.
    pub(super) demangle: &'a HashMap<String, String>,
    /// 423-01 knife C — the hidden-dependency injection set: decls no
    /// request asked for but which an injected decl's free variables
    /// reach. Spellings are post-census (mangled, or the original
    /// name on a no-collision decline); they inject as plain
    /// top-level decls, never importer-visible.
    pub(super) hidden: &'a HashSet<String>,
    /// §16.2.1.6.3 ambiguity ledger — see [`Landings`].
    pub(super) landings: Landings<'a>,
    /// §16.2.1.6.4 steps 7 and 9 — this lib's own `import` clauses
    /// and indirect exports, judged after the BFS like the entry's
    /// (see [`RequestLedger`]).
    pub(super) ledger: RequestLedger<'a>,
    /// A walk of a module only an `import()` reaches collects its
    /// non-declaration top-level statements here instead of dropping
    /// them: the dispatcher runs them — once, in a job, an abrupt
    /// completion rejecting the promise — when the `import()` is
    /// evaluated (§16.2.1.5.3; `dyn_import_eval`, `dyn_body`). A
    /// static request's walk injects them in place instead (see
    /// `evaluate`). A candidate's declarations land as usual, and with
    /// the switch on their initializations wait here too (`defer_init`).
    pub(super) deferred: Option<super::dyn_body::Deferred<'a>>,
    /// This walk runs the module body (see `LaneShape::evaluate`):
    /// its non-declaration statements inject in source order.
    pub(super) evaluate: bool,
    /// The `exports` / `imports` conditions the walk's nested requests
    /// resolve under (see `resolve_imports`).
    pub(super) conditions: &'a [&'a str],
}

/// Side-effect imports forward whole statements, nested imports /
/// re-exports queue, export forms inject (see each arm).
pub(super) fn walk_lib_stmt(
    ast: &mut Ast,
    work: &mut VecDeque<WorkItem>,
    target_dir: &Path,
    injections: &mut Vec<Stmt>,
    s: Stmt,
    req: &mut LibRequest<'_>,
) -> Result<(), String> {
    // An erased type-only clause reaches its module on the type lane.
    if let Stmt::ImportDecl {
        source,
        type_only: true,
        ..
    }
    | Stmt::ExportDecl {
        source: Some(source),
        type_only: true,
        ..
    } = &s
    {
        return super::types_lane::queue_types(work, target_dir, source, req.conditions);
    }
    // Side-effect-only import — see [`inject_side_effect_stmt`].
    if req.side_effect_only {
        return inject_side_effect_stmt(work, target_dir, injections, s, req);
    }
    let waiting = defer_init::waiting_init(ast, &req.deferred, &s);
    let before = injections.len();
    walk_value_stmt(ast, work, target_dir, injections, s, req)?;
    if let (Some(init), Some(deferred)) = (waiting, req.deferred.as_mut()) {
        defer_init::defer(ast, &injections[before..], init, deferred);
    }
    Ok(())
}

/// One statement of a walk that is not a side-effect walk.
fn walk_value_stmt(
    ast: &mut Ast,
    work: &mut VecDeque<WorkItem>,
    target_dir: &Path,
    injections: &mut Vec<Stmt>,
    s: Stmt,
    req: &mut LibRequest<'_>,
) -> Result<(), String> {
    match s {
        Stmt::ImportDecl {
            source,
            named,
            default,
            namespace,
            ..
        } => {
            req.ledger.import_clause(&source, &named, &default);
            queue_nested_import(
                work,
                target_dir,
                &source,
                named,
                default,
                namespace,
                req.conditions,
            )?;
        }
        Stmt::ExportDecl {
            inner: None,
            default_expr: Some(eid),
            ..
        } => {
            // `export default <expr>` form. Inject as a synthetic
            // `let <binding> = <expr>` if the importer used the
            // default-binding form (`import x from ...`) — or if a
            // namespace request synthesized a `__nsdefault_<alias>`
            // binding for its `default` field (§16.2.1.10; minted in
            // `resolve_imports` when the lib has a default export).
            if let Some(alias) = req.default_alias {
                // `any`: a namespace's `default` field reads the
                // binding as a global cell from the object's position
                // ahead of the module's statements, whatever the
                // initializer (`export default null` has no slot shape
                // to infer, and an unregistered binding would be a
                // dead-zone copy) — the entry's own default binding
                // is spelled the same way
                let type_ann = alias.starts_with("__nsdefault_").then(|| "any".to_string());
                injections.push(Stmt::LetDecl {
                    mutable: false,
                    name: alias.clone(),
                    type_ann,
                    init: eid,
                    is_var: false,
                });
                if let Some(ns) = req.ns.as_deref_mut()
                    && !req.ns_star_feed
                {
                    ns.claim("default", alias);
                }
            }
        }
        Stmt::ExportDecl {
            inner: Some(boxed), ..
        } => {
            let decl = *boxed;
            // A declaration a bare clause also exports under other
            // names lands the way a plain declaration with those faces
            // does — under the face the request picked.
            if decl_name(&decl).is_some_and(|n| req.bare_exports.contains_key(&n)) {
                inject_bare_exported_decl(
                    ast,
                    injections,
                    decl,
                    req.bare_exports,
                    req.other_faces,
                    req.want,
                    req.rename,
                    req.default_alias,
                    req.ns.as_deref_mut(),
                    req.ns_star_feed,
                    req.injected,
                    req.demangle,
                    req.hidden,
                    &mut req.landings,
                );
                return Ok(());
            }
            inject_export_inner(
                ast,
                injections,
                decl,
                req.want,
                req.rename,
                req.ns.as_deref_mut(),
                req.injected,
                req.demangle,
                req.hidden,
                &mut req.landings,
            );
        }
        Stmt::ExportDecl {
            inner: None,
            star: Some(star),
            source: Some(lib_source),
            ..
        } => {
            queue_star_reexport(
                work,
                target_dir,
                &star,
                &lib_source,
                req.want,
                req.rename,
                req.default_alias,
                req.own_exports,
                req.ns.as_deref_mut(),
                req.conditions,
            )?;
        }
        Stmt::ExportDecl {
            inner: None,
            named: lib_named,
            source: Some(lib_source),
            ..
        } => {
            queue_reexport(
                work,
                target_dir,
                &lib_named,
                &lib_source,
                req.want,
                req.rename,
                req.default_alias,
                req.ns.as_deref_mut(),
                &mut req.ledger,
                req.conditions,
            )?;
        }
        Stmt::ExportDecl { inner: None, .. } => {
            // P13-S4b — the bare named export FACE: its
            // (orig, exported) pairs were collected before
            // the walk; the decls themselves inject below.
        }
        other => {
            // A statement that declares nothing is module EVALUATION,
            // not a binding: a candidate's runs at its `import()`; a
            // `Multi` (a destructuring declaration's spelling) binds
            // and stays with the decl lane.
            if !matches!(other, Stmt::Multi(_))
                && decl_name(&other).is_none()
                && let Some(deferred) = req.deferred.as_mut()
            {
                deferred.stmts.push(other);
                return Ok(());
            }
            if req.evaluate && decl_name(&other).is_none() {
                injections.push(other);
                return Ok(());
            }
            inject_bare_exported_decl(
                ast,
                injections,
                other,
                req.bare_exports,
                req.other_faces,
                req.want,
                req.rename,
                req.default_alias,
                req.ns.as_deref_mut(),
                req.ns_star_feed,
                req.injected,
                req.demangle,
                req.hidden,
                &mut req.landings,
            );
        }
    }
    Ok(())
}
