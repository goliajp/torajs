//! What [`super::resolve_imports`] does once its worklist has drained:
//! the injected statements go into the program in dependency order,
//! and the bindings that point across modules are settled.

use crate::ast::Ast;
use std::path::PathBuf;

use super::{dyn_import, resolve_state, static_resolution};

/// Answers the files the walk visited.
pub(super) fn assemble(
    ast: &mut Ast,
    mut st: resolve_state::ResolveState,
    entry_seed: &static_resolution::EntrySeed,
    dyn_table: &dyn_import::DynTable,
) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    super::types_lane::inject_ambient_classes(ast, &mut st);
    super::module_scope::mark_foreign_reads(ast, &st, entry_seed);
    st.repeat_aliases.append(&mut st.ns.shared);
    // §16.2.1.5/.6 post-BFS judgment + final assembly + dead-copy
    // sweep — see `splice::settle_and_splice`.
    super::splice::settle_and_splice(
        ast,
        &st.graph,
        st.injections_by_path,
        dyn_table,
        &st.ns,
        &st.ambiguous_locals,
        entry_seed,
        &st.ledger.nested,
        &st.dyn_eval_bodies,
        &st.entry_self_bindings,
        &st.defer,
    )?;
    // The namespace read lands on whatever spelling the field claimed,
    // which may be a repeat's alias binding — so it goes first, and
    // the alias follow carries the new references to the binding.
    super::namespace_objlit::read_through_namespace(ast);
    super::repeat_request::follow_aliases(ast, &st.repeat_aliases);
    super::types_lane::inject_type_aliases(ast, &st.type_aliases, &st.landed_by_path);
    super::declaration::land_faces(ast, &st.declared_faces, &st.landed_by_path);
    Ok(st.closure_files)
}
