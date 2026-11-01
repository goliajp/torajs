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
