//! Queueing one import request for the BFS resolver.

use std::collections::VecDeque;
use std::path::Path;

use crate::modules::{NamedImport, WorkItem, resolve_path};

/// Queue one `import` request for the BFS resolver. A built-in module
/// source (`fs`, `node:fs`, ...) resolves to its virtual path and
/// loads as a synthesized module (`load_builtin`).
// one argument per field of the import clause
#[allow(clippy::too_many_arguments)]
pub(in crate::modules) fn queue_nested_import(
    work: &mut VecDeque<WorkItem>,
    dir: &Path,
    source: &str,
    named: Vec<NamedImport>,
    default: Option<String>,
    namespace: Option<String>,
    deferred: bool,
    conditions: &[&str],
) -> Result<(), String> {
    crate::modules::bench_alias::bench_alias_names(source, &named, default.is_some())?;
    let path = resolve_path(dir, source, conditions)?;
    work.push_back(WorkItem {
        deferred,
        ..WorkItem::clause(path, named, default, namespace)
    });
    Ok(())
}

/// A request that binds nothing (`export * from "m"`, `export {} from
/// "m"`): the module still loads and evaluates.
pub(in crate::modules) fn queue_bare_request(
    work: &mut VecDeque<WorkItem>,
    dir: &Path,
    source: &str,
    conditions: &[&str],
) -> Result<(), String> {
    queue_nested_import(work, dir, source, Vec::new(), None, None, false, conditions)
}
