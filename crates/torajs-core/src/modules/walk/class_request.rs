use std::{collections::VecDeque, path::Path};

use crate::ast::Ast;

use super::super::{
    cjs::Sites, deconflict::LibTableDelta, dyn_import::DynTable, resolve_state::ResolveState,
    static_resolution::EntrySeed, work_item::WorkItem,
};

pub(super) struct ClassRequest {
    pending: bool,
}

impl ClassRequest {
    pub(super) fn new(
        state: &ResolveState,
        sites: &Sites,
        seed: &EntrySeed,
        dynamic: &DynTable,
        dynamic_work: &VecDeque<WorkItem>,
    ) -> Self {
        Self {
            pending: state.work.len() == 1
                && seed.entry_path.as_deref().is_some_and(is_esm_source)
                && sites.is_empty()
                && seed.static_roots.len() == 1
                && dynamic_work.is_empty()
                && dynamic.is_empty()
                && seed.dyn_roots.is_empty()
                && seed.entry_expr_len == 0
                && state.cjs.is_empty()
                && !state.graph.defers()
                && state.defer.is_empty(),
        }
    }

    pub(super) fn pop(
        &mut self,
        state: &ResolveState,
        seed: &EntrySeed,
        dynamic_work: &VecDeque<WorkItem>,
        base_dir: &Path,
        item: &WorkItem,
    ) -> bool {
        // Consume the opportunity before the ordinary request filter runs.
        std::mem::take(&mut self.pending)
            && item.side_effect_only
            && item.named.is_empty()
            && item.default_alias.is_none()
            && item.namespace_alias.is_none()
            && !item.ns_star_feed
            && !item.types_only
            && !item.deferred
            && item.group.is_none()
            && item
                .from
                .as_ref()
                .is_some_and(|source| !source.real && !source.javascript && source.dir == base_dir)
            && seed.static_roots.first() == Some(&item.path)
            && is_esm_source(&item.path)
            && state.work.is_empty()
            && dynamic_work.is_empty()
            && state.closure_paths.is_empty()
    }
}

pub(super) fn closed_after_load(
    state: &ResolveState,
    ast: &Ast,
    dynamic_work: &VecDeque<WorkItem>,
    target: &Path,
    offset: usize,
    delta: &LibTableDelta,
) -> bool {
    state.work.is_empty()
        && dynamic_work.is_empty()
        && state.cjs.is_empty()
        && state.defer.is_empty()
        && !state.graph.defers()
        && state.closure_paths.len() == 1
        && state.closure_paths.contains(target)
        && !ast.dyn_import_present
        && state.declarations.file(target).is_none()
        && state.declared_faces.is_empty()
        && state.ambient_classes.is_empty()
        && state.undeclared.is_empty()
        && delta.types.is_none()
        && !delta.non_class_body
        && offset == 0
}

pub(super) fn unchanged_import_bindings(
    state: &ResolveState,
    target: &Path,
    sequence_before: usize,
) -> bool {
    state.mangle_seq == sequence_before
        && state
            .import_mangles_by_path
            .get(target)
            .is_some_and(|map| map.is_empty())
}

pub(super) fn is_esm_source(path: &Path) -> bool {
    path.is_absolute() && is_esm_name(path)
}

pub(super) fn is_esm_name(path: &Path) -> bool {
    matches!(
        path.extension().and_then(std::ffi::OsStr::to_str),
        Some("ts" | "mts")
    ) && path
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|n| !n.ends_with(".d.ts") && !n.ends_with(".d.mts"))
}

#[cfg(all(test, unix))]
mod tests {
    use super::{Path, is_esm_name};
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    #[test]
    fn k1_each_unrecognized_entry_name_is_not_esm() {
        assert!(!is_esm_name(Path::new(OsStr::from_bytes(b"\xff.d.ts"))));
    }
}
