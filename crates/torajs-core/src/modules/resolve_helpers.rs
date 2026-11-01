//! BFS-resolver helpers carved out of [`super::resolve_imports`]:
//! request filtering against per-path injected state, nested-import
//! queueing, `export <decl>` injection, P13-S4 re-export translation
//! and the §16.2.3 star re-export translation. What a namespace alias
//! BECOMES lives in the `namespace_objlit` sibling.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

use super::static_resolution::RequestLedger;
use super::{NamedImport, WorkItem, is_builtin_module_source, resolve_path};

mod star_reexport;
pub(super) use star_reexport::queue_star_reexport;

/// Field accumulator for one namespace alias (`import * as ns from …`).
///
/// Fields accumulate per ALIAS, not per module: a lib's
/// `export * from "m"` re-exports m's names into the SAME namespace
/// object, and m is a separate BFS work item popped later. Claiming is
/// first-writer-wins, and BFS order puts the module closest to the
/// importer first — which is §16.2.3's rule that a module's own export
/// shadows one reached through a star.
pub(super) struct NsAccum {
    alias: String,
    /// (importer-visible field spelling, injected local binding) —
    /// the two differ when the deconflict pass mangled a colliding
    /// decl (423-01): the FIELD keeps the export name, the value
    /// Ident references the mangled top-level binding.
    order: Vec<(String, String)>,
    seen: HashSet<String>,
}

impl NsAccum {
    pub(super) fn new(alias: String) -> Self {
        Self {
            alias,
            order: Vec::new(),
            seen: HashSet::new(),
        }
    }

    /// The importer-visible binding this object will be assigned to.
    pub(super) fn alias(&self) -> &str {
        &self.alias
    }

    pub(super) fn fields(&self) -> &[(String, String)] {
        &self.order
    }

    /// Claim the FIELD spelling `name` for this namespace, backed by
    /// the top-level binding `local`. `false` = another module
    /// already contributed the field, so this occurrence is shadowed
    /// and its declaration must NOT inject — a second top-level decl
    /// of the same name is a redeclaration, not an override.
    pub(super) fn claim(&mut self, name: &str, local: &str) -> bool {
        if self.seen.insert(name.to_string()) {
            self.order.push((name.to_string(), local.to_string()));
            true
        } else {
            false
        }
    }
}

/// Filter one worklist request against the per-path injected-name
/// state. The same path may legitimately appear multiple times in
/// the queue (e.g., transitive re-export bringing a new name from a
/// lib we already loaded for a different name); the per-name filter
/// de-duplicates injections without forcing first-encounter wins.
/// Reserves the names about to inject so a sibling queue entry for
/// the same path skips them. Returns `None` when nothing is left to
/// inject.
///
/// A named request is keyed by what it asks the module for AND the
/// spelling it lands under — not the spelling alone. A re-export
/// chain forwards the importer's spelling unchanged while the name
/// asked of each module changes at every hop (`export { c as b } from
/// "./m"` forwards a request for `b` as one for `c`, still landing as
/// the importer's `a`), so keying on the spelling let the second hop
/// back into a module collide with the first request's reservation
/// and the chain died as "does not resolve". A true cycle repeats the
/// same (name, spelling) at the same module and still stops here.
/// An import request: (named, default alias, namespace alias,
/// side-effect only).
pub(super) type ImportRequest = (Vec<NamedImport>, Option<String>, Option<String>, bool);

pub(super) fn filter_request(
    entry: &mut HashSet<String>,
    named: Vec<NamedImport>,
    default_alias: Option<String>,
    namespace_alias: Option<String>,
    side_effect_only: bool,
) -> Option<ImportRequest> {
    // A request is answered when the same (name, spelling) was asked
    // before, or when a declaration already landed under the spelling
    // (the walks record a landing by its bare name); a request that
    // was only forwarded onward left no declaration and answers
    // nothing here.
    let mut effective_named: Vec<NamedImport> = Vec::new();
    for (orig, alias) in &named {
        let visible = alias.as_deref().unwrap_or(orig);
        if !entry.contains(&named_key(orig, alias.as_deref())) && !entry.contains(visible) {
            effective_named.push((orig.clone(), alias.clone()));
        }
    }
    let want_default = default_alias.is_some() && !entry.contains("__default");
    let want_namespace = namespace_alias.is_some() && !entry.contains("__namespace");
    // `__eval`: an earlier static request's walk already ran the body.
    let want_se = side_effect_only && !entry.contains("__se") && !entry.contains("__eval");
    if effective_named.is_empty() && !want_default && !want_namespace && !want_se {
        return None;
    }
    for (orig, alias) in &effective_named {
        entry.insert(named_key(orig, alias.as_deref()));
    }
    if want_default {
        entry.insert("__default".into());
    }
    if want_namespace {
        entry.insert("__namespace".into());
    }
    if want_se {
        entry.insert("__se".into());
    }
    Some((
        effective_named,
        if want_default { default_alias } else { None },
        if want_namespace {
            namespace_alias
        } else {
            None
        },
        want_se,
    ))
}

/// The per-path ledger key of one named request: the export asked
/// for and the spelling it lands under (`alias ?? orig`).
fn named_key(orig: &str, alias: Option<&str>) -> String {
    format!("{orig}\u{1}{}", alias.unwrap_or(orig))
}

/// Queue one `import` request for the BFS resolver. Built-in module
/// sources (`fs`, `node:fs`, ...) skip filesystem resolution —
/// `desugar_builtin_imports` rewrites their imported names into
/// namespace-method calls before downstream passes run.
// one argument per field of the import clause
#[allow(clippy::too_many_arguments)]
pub(super) fn queue_nested_import(
    work: &mut VecDeque<WorkItem>,
    dir: &Path,
    source: &str,
    named: Vec<NamedImport>,
    default: Option<String>,
    namespace: Option<String>,
    deferred: bool,
    conditions: &[&str],
) -> Result<(), String> {
    if is_builtin_module_source(source) {
        return Ok(());
    }
    let path = resolve_path(dir, source, conditions)?;
    work.push_back(WorkItem {
        deferred,
        ..WorkItem::clause(path, named, default, namespace)
    });
    Ok(())
}

/// A request that binds nothing (`export * from "m"`, `export {} from
/// "m"`): the module still loads and evaluates.
pub(super) fn queue_bare_request(
    work: &mut VecDeque<WorkItem>,
    dir: &Path,
    source: &str,
    conditions: &[&str],
) -> Result<(), String> {
    queue_nested_import(work, dir, source, Vec::new(), None, None, false, conditions)
}

/// P13-S4 — `export { a, b as c } from "./other"` re-export.
/// Translate into a transitive BFS load of `./other` with the lib's
/// selected names, BUT swap each name's importer-visible alias so
/// the caller (one level up) sees the same names it requested.
///
/// `default` can sit on either side of a specifier, and each side
/// means a different lane. As the EXPOSED name (`export { V as
/// default }`, `export { default }`) the clause answers the
/// importer's default binding, so the request that selects it is
/// `default_alias`, not `want`. As the SOURCE name (`export
/// { default as X }`, `export { default }`) the nested load has to
/// fetch the other module's default export — a named request for a
/// binding literally called `default` would miss it — so it queues on
/// the default lane under the final caller-visible name.
///
/// Every face the clause names has to resolve whether or not anyone
/// asked for it (§16.2.1.6.4 step 9 runs per module): a forwarded
/// face records the binding its lane queued, and the rest queue a
/// synthetic `__reex_lie<k>_<face>` request the post-BFS judgment
/// checks like any other ([`queue_indirect_export_checks`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn queue_reexport(
    work: &mut VecDeque<WorkItem>,
    target_dir: &Path,
    lib_named: &[NamedImport],
    lib_source: &str,
    want: &HashSet<&str>,
    rename: &HashMap<&str, Vec<&str>>,
    default_alias: &Option<String>,
    ns: Option<&mut NsAccum>,
    ledger: &mut RequestLedger<'_>,
    conditions: &[&str],
) -> Result<(), String> {
    if is_builtin_module_source(lib_source) {
        return Ok(());
    }
    let path = resolve_path(target_dir, lib_source, conditions)?;
    if lib_named.is_empty() {
        // `export {} from "m"` — nothing to forward, but m is still a
        // requested module (§16.2.2.5): it loads and evaluates.
        work.push_back(WorkItem::side_effect(path));
        return Ok(());
    }
    // The faces this lane forwarded; the rest go through the
    // synthetic check below.
    let mut forwarded: HashSet<&str> = HashSet::new();
    // A namespace request sees each re-exported FACE as one of this
    // lib's own exports (§16.2.3): the field claims the face spelling
    // and binds to a synthetic `__reex_<ns>_<face>` the nested load
    // materializes — a face spelled by the source module's own name
    // would collide across libs, and named-requested spellings are
    // census-exempt on purpose.
    if let Some(ns) = ns {
        for (orig, alias) in lib_named {
            let face = alias.as_deref().unwrap_or(orig);
            let binding = format!("__reex_{}_{}", ns.alias(), face);
            forwarded.insert(face);
            if !ns.claim(face, &binding) {
                continue; // an earlier walk already owns (and recorded) this field
            }
            ledger.record(orig, &binding);
            if orig == "default" {
                // The source's default export only answers on the
                // default lane — a named request for a binding
                // literally called `default` would miss it.
                work.push_back(WorkItem::default(path.clone(), binding));
            } else {
                work.push_back(WorkItem::named(
                    path.clone(),
                    vec![(orig.clone(), Some(binding))],
                ));
            }
        }
        queue_indirect_export_checks(work, &path, lib_named, &forwarded, ledger);
        return Ok(());
    }
    // For each (orig, alias) in the lib's re-export
    // clause, the lib exposes `alias` (or `orig` if no
    // alias). We only need to actually load the names
    // the caller asked for via `want` / `default_alias` —
    // one nested request per importer-visible spelling
    // (421-04: `import { x, x as y }` wants BOTH).
    let mut nested_named: Vec<NamedImport> = Vec::new();
    for (orig, alias) in lib_named {
        let lib_visible = alias.as_deref().unwrap_or(orig);
        let final_names: Vec<String> = if lib_visible == "default" {
            let Some(da) = default_alias else {
                continue;
            };
            vec![da.clone()]
        } else if want.contains(lib_visible) {
            rename
                .get(lib_visible)
                .map(|vs| vs.iter().map(|s| (*s).to_string()).collect())
                .unwrap_or_else(|| vec![lib_visible.to_string()])
        } else {
            continue;
        };
        forwarded.insert(lib_visible);
        for final_name in final_names {
            ledger.record(orig, &final_name);
            if orig == "default" {
                work.push_back(WorkItem::default(path.clone(), final_name));
                continue;
            }
            // Re-export's nested load fetches `orig` from
            // the source file. The transitive rename
            // alias is `Some(final_name)` when the final
            // name differs from the source-side `orig`;
            // the lib walk's rename map will pick it up.
            let nested_alias = if final_name == *orig {
                None
            } else {
                Some(final_name)
            };
            nested_named.push((orig.clone(), nested_alias));
        }
    }
    if !nested_named.is_empty() {
        work.push_back(WorkItem::named(path.clone(), nested_named));
    }
    queue_indirect_export_checks(work, &path, lib_named, &forwarded, ledger);
    Ok(())
}

/// §16.2.1.6.4 step 9 for the faces no lane forwarded: each queues
/// its own load under a synthetic binding (the default lane when the
/// source-side name is `default`) and records the request, so a
/// `export { x } from "m"` whose x never lands is the module's
/// SyntaxError even when nobody imported x.
fn queue_indirect_export_checks(
    work: &mut VecDeque<WorkItem>,
    path: &Path,
    lib_named: &[NamedImport],
    forwarded: &HashSet<&str>,
    ledger: &mut RequestLedger<'_>,
) {
    for (orig, alias) in lib_named {
        let face = alias.as_deref().unwrap_or(orig);
        if forwarded.contains(face) {
            continue;
        }
        let Some(binding) = ledger.synth_binding(face) else {
            continue;
        };
        ledger.record(orig, &binding);
        if orig == "default" {
            work.push_back(WorkItem::default(path.to_path_buf(), binding));
        } else {
            work.push_back(WorkItem::named(
                path.to_path_buf(),
                vec![(orig.clone(), Some(binding))],
            ));
        }
    }
}

/// `export { … } from "m"` met under a side-effect walk: m loads and
/// evaluates (§16.2.2.5), and every forwarded face resolves
/// (§16.2.1.6.4 step 9) — no lane forwarded any of them.
pub(super) fn queue_side_effect_reexport(
    work: &mut VecDeque<WorkItem>,
    target_dir: &Path,
    lib_named: &[NamedImport],
    lib_source: &str,
    ledger: &mut RequestLedger<'_>,
    conditions: &[&str],
) -> Result<(), String> {
    if is_builtin_module_source(lib_source) {
        return Ok(());
    }
    let path = resolve_path(target_dir, lib_source, conditions)?;
    work.push_back(WorkItem::side_effect(path.clone()));
    queue_indirect_export_checks(work, &path, lib_named, &HashSet::new(), ledger);
    Ok(())
}
