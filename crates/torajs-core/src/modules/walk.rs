//! One whole walk of the module graph: the worklist [`super::resolve_imports`]
//! drains, each request's module loaded, its requested declarations
//! injected, and the program assembled once it is empty.

use crate::ast::Ast;
use std::collections::VecDeque;
use std::path::Path;

mod class_request;
use class_request::{is_esm_name, is_esm_source};

use super::work_item::WorkItem;
use super::{
    LibRequest, assemble, cjs, deconflict, defer_phase, inject_export, record, repeat_request,
    resolve_state, seed_requests, tsconfig, types_lane, walk_lib_stmt,
};

type WalkResult = Result<Option<(assemble::Walked, bool, bool)>, String>;

/// One whole resolution, `dyn_off` as `dyn_body::resolve` passes it;
/// `sites` are the entry's `require` calls (`cjs::entry::scan`).
pub(super) fn walk(
    ast: &mut Ast,
    sites: &cjs::Sites,
    base_dir: &Path,
    entry: Option<&Path>,
    conditions: &[&str],
    dyn_off: bool,
) -> WalkResult {
    tsconfig::reset();
    let mut st = resolve_state::ResolveState::new(ast, base_dir, entry, conditions, dyn_off);
    st.meta_keys = super::import_meta::entry_keys(ast, base_dir, entry)?;
    (st.cjs).begin(ast, sites, base_dir, (entry, conditions), &mut st.work);
    let (entry_seed, dyn_table) = seed_requests(
        ast,
        base_dir,
        entry,
        &mut st.work,
        &mut st.graph,
        conditions,
    )?;
    // The dynamic-import candidates are the worklist's tail (one per
    // `dyn_roots` entry) — held back until the static closure drains.
    let mut dyn_work = (st.work).split_off(st.work.len() - entry_seed.dyn_roots.len());

    let mut class_request =
        class_request::ClassRequest::new(&st, sites, &entry_seed, &dyn_table, &dyn_work);
    while let Some(item) = st.pop_request(&mut dyn_work) {
        let direct_class_request = class_request.pop(&st, &entry_seed, &dyn_work, base_dir, &item);
        walk_request(
            ast,
            &mut st,
            &entry_seed,
            &dyn_work,
            (base_dir, entry, conditions),
            item,
            direct_class_request,
        )?;
    }
    finish_walk(ast, st, &entry_seed, &dyn_table, (entry, sites))
}

fn walk_request(
    ast: &mut Ast,
    st: &mut resolve_state::ResolveState,
    entry_seed: &super::static_resolution::EntrySeed,
    dyn_work: &VecDeque<WorkItem>,
    from: (&Path, Option<&Path>, &[&str]),
    item: WorkItem,
    direct_class_request: bool,
) -> Result<(), String> {
    let (base_dir, _, conditions) = from;
    let WorkItem {
        path: target_path,
        named,
        default_alias,
        side_effect_only,
        namespace_alias,
        ns_star_feed,
        types_only,
        ..
    } = st.cjs.request(item)?;
    if types_only {
        types_lane::walk_types(ast, st, &target_path, base_dir, conditions)?;
        return Ok(());
    }
    // Repeat-visit alignment + per-path filter + mangle-memory
    // realignment — see [`repeat_request::align_and_filter`].
    let Some((named, mut default_alias, namespace_alias, side_effect_only)) =
        repeat_request::align_and_filter(
            ast,
            &target_path,
            entry_seed.entry_path.as_deref(),
            named,
            default_alias,
            namespace_alias,
            side_effect_only,
            ns_star_feed,
            st,
            conditions,
        )?
    else {
        return Ok(());
    };

    let (mut lib_section, lib_expr_offset, target_dir, mut table_delta) =
        cjs::walk::load(st, ast, &target_path, from)?;

    let closed_class_request = direct_class_request
        && side_effect_only
        && named.is_empty()
        && default_alias.is_none()
        && namespace_alias.is_none()
        && class_request::closed_after_load(
            st,
            ast,
            dyn_work,
            &target_path,
            lib_expr_offset,
            &table_delta,
        );
    let sequence_before_import_renames = st.mangle_seq;
    deconflict::mangle_colliding_import_bindings(
        ast,
        &mut lib_section,
        lib_expr_offset,
        &target_dir,
        &target_path,
        conditions,
        st,
    )?;
    let (role, repeat_default_field, orig_names) = repeat_request::walk_roles(
        st,
        ast,
        entry_seed,
        &target_path,
        &lib_section,
        &namespace_alias,
        &mut default_alias,
        side_effect_only,
        ns_star_feed,
    );
    table_delta.closed_class_request = closed_class_request
        && class_request::unchanged_import_bindings(
            st,
            &target_path,
            sequence_before_import_renames,
        )
        && !role.evaluate
        && !role.defer_body;
    let (want, rename, bare_exports, own_exports, demangle, hidden, other_faces) =
        deconflict::prep_lib_request(
            ast,
            &mut lib_section,
            lib_expr_offset,
            &target_path,
            &named,
            &mut st.seen_names,
            st.mangled_by_path.entry(target_path.clone()).or_default(),
            st.landed_by_path.entry(target_path.clone()).or_default(),
            st.hidden_by_path.entry(target_path.clone()).or_default(),
            &mut st.mangle_seq,
            deconflict::LaneShape {
                has_default_alias: default_alias.is_some(),
                is_ns: namespace_alias.is_some(),
                side_effect_only,
                evaluate: role.evaluate,
                defers_body: role.defer_body,
            },
            &table_delta,
        )?;

    let first_field =
        repeat_request::open_ns_walk(&namespace_alias, &mut st.ns.accums, &mut st.ns.order);
    let mut req = LibRequest {
        side_effect_only,
        ns_star_feed,
        default_alias: &default_alias,
        want: &want,
        rename: &rename,
        ns: namespace_alias
            .as_ref()
            .and_then(|a| st.ns.accums.get_mut(a.as_str())),
        bare_exports: &bare_exports,
        other_faces: &other_faces,
        own_exports: &own_exports,
        // Re-borrowed rather than kept from the filter above —
        // the parse in between needed `ast`, and the walk is the
        // ledger's writer: every decl it injects records here so
        // a later request (any lane) skips it.
        injected: st.injected_names.entry(target_path.clone()).or_default(),
        demangle: &demangle,
        hidden: &hidden,
        landings: inject_export::Landings {
            path: &target_path,
            first: &mut st.landing_first,
            ambiguous: &mut st.ambiguous_locals,
            aliases: &mut st.repeat_aliases,
        },
        ledger: st.ledger.ledger(&target_path),
        deferred: defer_phase::body_slot(
            &mut st.defer,
            &mut st.dyn_bodies,
            role.collect,
            &target_path,
            (ast, &lib_section),
        ),
        evaluate: role.evaluate,
        conditions,
    };

    let mut injections = st
        .injections_by_path
        .remove(&target_path)
        .unwrap_or_default();
    let work_mark = st.work.len();
    let inject_mark = injections.len();
    let landed = st.landed_by_path.entry(target_path.clone()).or_default();
    let mut marked = false;
    for (index, (mut s, orig)) in lib_section.into_iter().zip(orig_names).enumerate() {
        types_lane::note_type_aliases(&mut st.type_aliases, &target_dir, &s, conditions);
        let before = injections.len();
        // only the original carries its members when a request adds alias wrappers
        let restored = table_delta
            .types
            .as_deref_mut()
            .is_some_and(|types| types.restore(index, &mut s));
        walk_lib_stmt(ast, &mut st.work, &target_dir, &mut injections, s, &mut req)?;
        if let Some(orig) = orig {
            repeat_request::bind_repeat_decls(
                ast,
                &mut injections[before..],
                &orig,
                landed,
                req.landings.aliases,
            );
        }
        if restored {
            marked |= types_lane::optional::has_origin(&injections[before..]);
        }
    }
    if marked {
        types_lane::optional::note_path(&mut st.optional_types, target_path.as_path());
    }

    repeat_request::close_walk(
        st,
        &target_path,
        injections,
        inject_mark,
        work_mark,
        &namespace_alias,
        repeat_default_field,
        first_field,
        ns_star_feed,
    );
    Ok(())
}

fn finish_walk(
    ast: &mut Ast,
    st: resolve_state::ResolveState,
    entry_seed: &super::static_resolution::EntrySeed,
    dyn_table: &super::dyn_import::DynTable,
    (entry, sites): (Option<&Path>, &cjs::Sites),
) -> WalkResult {
    let closed = ast.has_console_class_key()
        && !ast.sloppy_script_goal
        && entry.is_some_and(is_esm_name)
        && !ast.dyn_import_present
        && dyn_table.is_empty()
        && st.defer.is_empty()
        && !st.graph.defers()
        && sites.is_empty()
        && st.cjs.is_empty()
        && entry_seed.entry_path.as_deref().is_some_and(is_esm_source)
        && st.closure_paths.iter().all(|p| is_esm_source(p))
        && st.graph.reachable(&entry_seed.static_roots) == st.closure_paths;
    record::settle(ast, &st.graph);
    Ok(assemble::assemble(ast, st, entry_seed, dyn_table)?
        .map(|(walked, wanted)| (walked, wanted, closed)))
}
