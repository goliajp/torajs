//! A nested `import` clause met while walking a lib.

use crate::ast::Stmt;
use std::collections::VecDeque;
use std::path::Path;

use super::LibRequest;
use crate::modules::resolve_helpers::queue_nested_import;
use crate::modules::{NamedImport, WorkItem};

/// A nested `import` clause: the request ledger records it, the
/// namespace object claims the bindings it exports, and its module
/// request queues.
pub(super) fn walk_import_clause(
    work: &mut VecDeque<WorkItem>,
    target_dir: &Path,
    s: Stmt,
    req: &mut LibRequest<'_>,
) -> Result<(), String> {
    let Stmt::ImportDecl {
        source,
        named,
        default,
        namespace,
        deferred,
        ..
    } = s
    else {
        unreachable!("walk_import_clause takes an import declaration");
    };
    req.ledger.import_clause(&source, &named, &default);
    claim_exported_import_bindings(req, &named, &default, &namespace);
    let (forward_named, forward_defaults) = forwarded_requests(req, &named, &default);
    let mut named = named;
    named.extend(forward_named);
    for d in forward_defaults {
        queue_nested_import(
            work,
            target_dir,
            &source,
            Vec::new(),
            Some(d),
            None,
            false,
            req.conditions,
        )?;
    }
    queue_nested_import(
        work,
        target_dir,
        &source,
        named,
        default,
        namespace,
        deferred,
        req.conditions,
    )
}

/// §16.2.1.6.2 ParseModule step 10.b.ii — a local export of an
/// imported binding (`import { f } from "m"; export { f as g }`) is an
/// indirect export of m's `f`: an importer asking for `g` under its own
/// spelling gets m's binding under that spelling. The import itself
/// lands only the local name, so each requested spelling that differs
/// from it is asked of m directly — named, or on the default lane when
/// m's side is its default export. Answers the extra named requests and
/// the extra default-lane bindings.
fn forwarded_requests(
    req: &LibRequest<'_>,
    named: &[NamedImport],
    default: &Option<String>,
) -> (Vec<NamedImport>, Vec<String>) {
    let mut out_named: Vec<NamedImport> = Vec::new();
    let mut out_defaults: Vec<String> = Vec::new();
    // a namespace request reads a named face's local binding through its
    // field (`claim_exported_import_bindings`), but its default binding —
    // the importer's own, or the synthetic one the field and a later
    // `import d` bind to — still has to land
    let ns = req.ns.is_some();
    let imports = named
        .iter()
        .map(|(orig, alias)| (orig.as_str(), alias.as_deref().unwrap_or(orig)))
        .chain(default.as_deref().map(|d| ("default", d)));
    for (orig, local) in imports {
        let Some(face) = req.bare_exports.get(local) else {
            continue;
        };
        let others = req.other_faces.get(face).into_iter().flatten();
        for f in std::iter::once(face).chain(others) {
            let finals: Vec<&str> = if f == "default" {
                req.default_alias.as_deref().into_iter().collect()
            } else if !ns && req.want.contains(f.as_str()) {
                req.rename
                    .get(f.as_str())
                    .cloned()
                    .unwrap_or_else(|| vec![f.as_str()])
            } else {
                Vec::new()
            };
            for fin in finals.into_iter().filter(|fin| *fin != local) {
                if orig == "default" {
                    out_defaults.push(fin.to_string());
                } else {
                    let alias = (fin != orig).then(|| fin.to_string());
                    out_named.push((orig.to_string(), alias));
                }
            }
        }
    }
    (out_named, out_defaults)
}

/// §16.2.1.6.2 ParseModule step 10.b — a local export of an import
/// binding (`import { f } from "m"; export { f }`, or a namespace
/// import, deferred or not, exported by name) is one of the module's
/// exports: the namespace object's field reads the binding the import
/// landed under at the top level.
fn claim_exported_import_bindings(
    req: &mut LibRequest<'_>,
    named: &[NamedImport],
    default: &Option<String>,
    namespace: &Option<String>,
) {
    let Some(ns) = req.ns.as_deref_mut() else {
        return;
    };
    // §16.2.3 — an `export * from` pour forwards no `default`
    let skip = |face: &str| face == "default" && req.ns_star_feed;
    let bindings = named
        .iter()
        .map(|(orig, alias)| alias.as_ref().unwrap_or(orig))
        .chain(default)
        .chain(namespace);
    for local in bindings {
        let Some(face) = req.bare_exports.get(local) else {
            continue;
        };
        let others = req.other_faces.get(face).into_iter().flatten();
        for f in std::iter::once(face).chain(others) {
            if !skip(f) {
                ns.claim(f, local);
            }
        }
    }
}
