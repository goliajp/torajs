//! The §16.2.3 star re-export translation.

use crate::ast::ExportStar;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

use super::NsAccum;
use crate::modules::{NamedImport, WorkItem, resolve_path};

/// §16.2.3 — a `export * from "m"` / `export * as ns from "m"` clause
/// met while walking a lib.
///
/// `All` forwards the importer's own request on to `m`: a star
/// preserves names, so the wanted set translates unchanged — minus
/// whatever this lib exports itself, because a local export shadows
/// the star's. Under a namespace request there is no wanted set, so
/// `m` walks as a namespace load under the SAME alias and its exports
/// land in the same accumulator.
///
/// `AsNamespace` exposes exactly one name (the namespace object), so
/// it queues `m` as a namespace load — under the importer's alias when
/// the importer asked for that name, under the exported spelling when
/// it is a field of an outer namespace. `default` is a legal
/// ModuleExportName here, and then the name it answers is the
/// importer's default binding.
///
/// Either form still evaluates `m` when no name passes through it: `m`
/// is then queued as a side-effect load.
#[allow(clippy::too_many_arguments)]
pub(in crate::modules) fn queue_star_reexport(
    work: &mut VecDeque<WorkItem>,
    target_dir: &Path,
    star: &ExportStar,
    lib_source: &str,
    want: &HashSet<&str>,
    rename: &HashMap<&str, Vec<&str>>,
    default_alias: &Option<String>,
    own_exports: &HashSet<String>,
    ns: Option<&mut NsAccum>,
    conditions: &[&str],
) -> Result<(), String> {
    let path = resolve_path(target_dir, lib_source, conditions)?;
    match star {
        ExportStar::AsNamespace(exported) => {
            // One namespace load per importer-visible spelling
            // (421-04) — each alias gets its own accumulator.
            let locals = star_ns_locals(exported, want, rename, default_alias, ns);
            if locals.is_empty() {
                work.push_back(WorkItem::side_effect(path.clone()));
            }
            for local in locals {
                work.push_back(WorkItem::namespace(path.clone(), local));
            }
        }
        ExportStar::All => match ns {
            Some(ns) => {
                // `export * from` pour — §16.2.3 excludes `default`; the
                // flag keeps the ns default-field synthesis off this walk.
                work.push_back(WorkItem {
                    ns_star_feed: true,
                    ..WorkItem::namespace(path, ns.alias().to_string())
                })
            }
            None => {
                let forwarded: Vec<NamedImport> = want
                    .iter()
                    .filter(|n| !own_exports.contains(**n))
                    .flat_map(|n| match rename.get(*n) {
                        Some(vs) => vs
                            .iter()
                            .map(|a| ((*n).to_string(), (a != n).then(|| (*a).to_string())))
                            .collect::<Vec<_>>(),
                        None => vec![((*n).to_string(), None)],
                    })
                    .collect();
                // m is a requested module whether or not any name
                // passes through it (§16.2.1.5.3.1), so it evaluates
                if forwarded.is_empty() {
                    work.push_back(WorkItem::side_effect(path));
                } else {
                    work.push_back(WorkItem::named(path, forwarded));
                }
            }
        },
    }
    Ok(())
}

/// The local bindings an `export * as <exported> from "m"` clause has
/// to produce for THIS request — empty when the request never asked
/// for that name, one per importer-visible spelling otherwise
/// (421-04). Under an outer namespace request the field keeps its
/// exported spelling; a named request applies the importer's aliases;
/// `export * as default` answers the importer's default binding.
fn star_ns_locals(
    exported: &str,
    want: &HashSet<&str>,
    rename: &HashMap<&str, Vec<&str>>,
    default_alias: &Option<String>,
    ns: Option<&mut NsAccum>,
) -> Vec<String> {
    if let Some(ns) = ns {
        // Star-forwarded names re-enter the BFS as NAMED requests, so
        // the remote decl keeps its exported spelling (the deconflict
        // census never mangles a requested name) — field == local.
        return ns
            .claim(exported, exported)
            .then(|| exported.to_string())
            .into_iter()
            .collect();
    }
    if exported == "default" {
        return default_alias.clone().into_iter().collect();
    }
    if !want.contains(exported) {
        return Vec::new();
    }
    rename
        .get(exported)
        .map(|vs| vs.iter().map(|a| (*a).to_string()).collect())
        .unwrap_or_else(|| vec![exported.to_string()])
}
