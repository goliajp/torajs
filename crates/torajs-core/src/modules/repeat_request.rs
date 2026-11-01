//! What a repeat visit of an already-walked path remembers — split
//! from `resolve_imports` when the 426 knives pushed it past the
//! 200-line limit. The parent drives the BFS; this file answers how
//! a request aligns itself to the walks that came before it (the
//! dyn-namespace field shortcut, the mangle-memory realignment) and
//! what a namespace walk leaves behind for the next one.

use crate::ast::{Ast, Stmt};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::resolve_helpers::{NsAccum, filter_request};
use super::{NamedImport, default_binding};

mod follow_aliases;
pub(super) use follow_aliases::{follow_aliases, rebound};

/// The whole pre-walk alignment for one dequeued request: the
/// repeat-visit shortcuts, the per-path injected-state filter, and
/// the mangle-memory realignment of the named list. `None` = the
/// request filtered to nothing (everything it wants already landed)
/// — or a side-effect request for the ENTRY itself (`import
/// "./self"`, a lib's `export { x } from "./entry"`), which
/// evaluates nothing extra: the entry is the program, and a walk
/// would splice a second copy of its whole body in front of it.
// the import request fields plus the resolver state
#[allow(clippy::too_many_arguments)]
pub(super) fn align_and_filter(
    ast: &mut Ast,
    target_path: &Path,
    entry_path: Option<&Path>,
    mut named: Vec<NamedImport>,
    mut default_alias: Option<String>,
    mut namespace_alias: Option<String>,
    side_effect_only: bool,
    st: &mut super::resolve_state::ResolveState,
    conditions: &[&str],
) -> Result<Option<super::resolve_helpers::ImportRequest>, String> {
    if side_effect_only && entry_path == Some(target_path) {
        return Ok(None);
    }
    // The entry's own named exports and default bind by reference; a
    // walk of the entry would inject a second copy of each declaration
    // and point the imports at the copies.
    if entry_path == Some(target_path) && (!named.is_empty() || default_alias.is_some()) {
        (named, default_alias) = super::entry_namespace::bind_entry_self_imports(
            ast,
            target_path,
            named,
            default_alias,
            st,
            conditions,
        )?;
        if named.is_empty() && default_alias.is_none() && namespace_alias.is_none() {
            return Ok(None);
        }
    }
    if let Some(alias) = namespace_alias.as_deref()
        && entry_path == Some(target_path)
    {
        super::entry_namespace::claim_entry_namespace(
            ast,
            alias,
            target_path,
            &mut st.ns,
            &mut st.work,
            &mut st.ledger,
            conditions,
        )?;
        namespace_alias = None;
        if named.is_empty() && default_alias.is_none() {
            return Ok(None);
        }
    }
    align_repeat_request(
        ast,
        target_path,
        &mut default_alias,
        &mut namespace_alias,
        &mut st.ns,
        &st.default_bound_as,
        &mut st.injections_by_path,
    );
    share_repeat_namespace(target_path, &mut namespace_alias, st);
    let entry = st
        .injected_names
        .entry(target_path.to_path_buf())
        .or_default();
    let Some((mut named, default_alias, namespace_alias, side_effect_only)) = filter_request(
        entry,
        named,
        default_alias,
        namespace_alias,
        side_effect_only,
    ) else {
        return Ok(None);
    };
    realign_named_to_mangles(&mut named, st.mangled_by_path.get(target_path));
    Ok(Some((
        named,
        default_alias,
        namespace_alias,
        side_effect_only,
    )))
}

/// The pre-filter half: a dyn-import namespace revisiting a path
/// whose fields are already known binds them without re-walking,
/// and a repeat default request binds by reference (see
/// `default_binding::shortcut_repeat_default`).
#[allow(clippy::too_many_arguments)]
pub(super) fn align_repeat_request(
    ast: &mut Ast,
    target_path: &Path,
    default_alias: &mut Option<String>,
    namespace_alias: &mut Option<String>,
    tables: &mut super::ns_tables::NsTables,
    default_bound_as: &HashMap<PathBuf, String>,
    injections_by_path: &mut HashMap<PathBuf, Vec<Stmt>>,
) {
    if let Some(ns) = namespace_alias
        .as_ref()
        .filter(|n| n.starts_with("__dyn_ns_"))
        && let Some(fields) = tables.fields_by_path.get(target_path)
    {
        tables.dyn_ns_repeat.push((ns.clone(), fields.clone()));
        if let Some(earlier) = tables.alias_by_path.get(target_path) {
            tables.dyn_ns_shared.insert(ns.clone(), earlier.clone());
        }
        *namespace_alias = None;
    }
    default_binding::shortcut_repeat_default(
        ast,
        target_path,
        default_alias,
        default_bound_as,
        injections_by_path,
    );
}

/// §16.2.1.10 GetModuleNamespace answers one object per module: a
/// later `import * as b` of a path whose namespace object already
/// exists under `a` reads that object by reference. Without this the
/// `__namespace` sentinel filters the request away and `b` is never
/// bound — a module importing its own namespace under a spelling the
/// deconflict pass moved (`__m<k>_ns`) failed to compile.
fn share_repeat_namespace(
    target_path: &Path,
    namespace_alias: &mut Option<String>,
    st: &mut super::resolve_state::ResolveState,
) {
    let Some(alias) = namespace_alias.as_deref() else {
        return;
    };
    let walked = st
        .injected_names
        .get(target_path)
        .is_some_and(|l| l.contains("__namespace"));
    let Some(first) = st.ns.alias_by_path.get(target_path).filter(|_| walked) else {
        return;
    };
    // a candidate's object is bound inside its eval fn, not at the top;
    // a deferred namespace's own object is minted when filtered
    // (`defer_phase::land_groups`)
    if first == alias
        || first.starts_with("__dyn_ns_")
        || alias.starts_with("__dyn_ns_")
        || alias.starts_with("__defer_src_")
    {
        return;
    }
    let first = first.clone();
    st.ns.shared.push((alias.to_string(), first));
    *namespace_alias = None;
}

/// A named request that ALIASES its binding follows this path's
/// mangle memory: the source-side decl an earlier walk renamed
/// re-mangles to the same spelling, and the alias is what the
/// importer sees anyway (the `__reex_` fetches ride this). A
/// plain-spelling request keeps the orig — the importer wants the
/// very name the mangle took away, and the census's loud reject
/// stays right for it.
pub(super) fn realign_named_to_mangles(
    named: &mut [NamedImport],
    prior: Option<&HashMap<String, String>>,
) {
    let Some(prior) = prior else { return };
    for (orig, alias) in named.iter_mut() {
        if let Some(m) = prior.get(orig)
            && alias.as_ref().is_some_and(|a| a != orig)
        {
            *orig = m.clone();
        }
    }
}

/// For P13-S2 namespace import: make sure the alias owns an
/// accumulator (the collector of every value-export injected) and
/// answer where THIS lib's own contribution starts, so the dyn-ns
/// revisit shortcut still records per-path fields.
pub(super) fn open_ns_walk(
    namespace_alias: &Option<String>,
    ns_accums: &mut HashMap<String, NsAccum>,
    ns_order: &mut Vec<String>,
) -> usize {
    let Some(alias) = namespace_alias else {
        return 0;
    };
    if !ns_accums.contains_key(alias) {
        ns_order.push(alias.clone());
        ns_accums.insert(alias.clone(), NsAccum::new(alias.clone()));
    }
    ns_accums[alias].fields().len()
}

/// What one walk leaves behind for the requests after it: the
/// spellings it landed join the committed-name seed (`inject_mark`
/// is where this walk's statements start in the path's injections),
/// the imports it queued become the graph's edges from this path
/// (`work_mark` is the worklist length before the walk), the
/// injections go back to the path's slot, and a namespace walk
/// records its fields.
#[allow(clippy::too_many_arguments)]
pub(super) fn close_walk(
    st: &mut super::resolve_state::ResolveState,
    target_path: &Path,
    injections: Vec<Stmt>,
    inject_mark: usize,
    work_mark: usize,
    namespace_alias: &Option<String>,
    repeat_default_field: Option<String>,
    first_field: usize,
    ns_star_feed: bool,
) {
    super::deconflict::extend_seen_with_lib(&injections[inject_mark..], &mut st.seen_names);
    st.graph.record(
        target_path.to_path_buf(),
        st.graph.edges_since(&st.work, work_mark),
        st.graph.eval_edges_since(&st.work, work_mark),
    );
    super::defer_phase::join_walk_group(&st.defer, &mut st.work, work_mark);
    st.injections_by_path
        .insert(target_path.to_path_buf(), injections);
    record_ns_walk(
        namespace_alias,
        repeat_default_field,
        &mut st.ns.accums,
        first_field,
        target_path,
        &mut st.ns.fields_by_path,
        &mut st.ns.alias_by_path,
        ns_star_feed,
    );
}

/// The post-walk half: settle the repeat side of the ns `default`
/// field (the binding already exists, only the claim is owed) and
/// snapshot this walk's fields so a dyn revisit can inline them —
/// claim before snapshot, so the snapshot carries the field.
// per-walk facts plus separate resolver maps updated together
#[allow(clippy::too_many_arguments)]
fn record_ns_walk(
    namespace_alias: &Option<String>,
    repeat_default_field: Option<String>,
    ns_accums: &mut HashMap<String, NsAccum>,
    first_field: usize,
    target_path: &Path,
    ns_fields_by_path: &mut HashMap<PathBuf, Vec<(String, String)>>,
    ns_alias_by_path: &mut HashMap<PathBuf, String>,
    ns_star_feed: bool,
) {
    let Some(alias) = namespace_alias else { return };
    if let Some(binding) = repeat_default_field
        && let Some(accum) = ns_accums.get_mut(alias.as_str())
    {
        accum.claim("default", &binding);
    }
    let fields = ns_accums[alias].fields()[first_field..].to_vec();
    ns_fields_by_path.insert(target_path.to_path_buf(), fields);
    if !ns_star_feed {
        ns_alias_by_path
            .entry(target_path.to_path_buf())
            .or_insert_with(|| alias.clone());
    }
}

/// What a walk is, read before it starts: whether it runs the module
/// body ([`evaluation_role`]), the namespace `default` field it owes
/// (§16.2.1.10 ns `default` field, and §16.2.1.5 the evaluating walk's
/// own `export default <expr>` — see `default_binding.rs`), and each
/// statement's declaration name before the census renames it — what
/// [`bind_repeat_decls`] keys on.
// the request fields plus the resolver state
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_roles(
    st: &mut super::resolve_state::ResolveState,
    entry_seed: &super::static_resolution::EntrySeed,
    target_path: &Path,
    lib_section: &[Stmt],
    namespace_alias: &Option<String>,
    default_alias: &mut Option<String>,
    side_effect_only: bool,
    static_phase: bool,
    ns_star_feed: bool,
) -> ((bool, bool), Option<String>, Vec<Option<String>>) {
    let (evaluate, defer_body) = evaluation_role(
        &mut st.injected_names,
        target_path,
        entry_seed.entry_path.as_deref(),
        side_effect_only,
        static_phase,
        namespace_alias
            .as_ref()
            .is_some_and(|a| entry_seed.dyn_roots.iter().any(|(_, n)| n == a)),
        st.defer.walking.is_some(),
    );
    let repeat_default_field = default_binding::settle_walk_default(
        lib_section,
        namespace_alias,
        default_alias,
        &mut st.default_bound_as,
        target_path,
        ns_star_feed,
        evaluate,
    );
    let orig_names: Vec<Option<String>> = lib_section
        .iter()
        .map(super::deconflict::top_value_decl_name)
        .collect();
    ((evaluate, defer_body), repeat_default_field, orig_names)
}

/// §16.2.1.5 — which walk runs a module's body. The first request of
/// the entry's static closure to reach it does (`__eval` joins the
/// path's ledger, and a later side-effect request filters to
/// nothing); a side-effect walk already ran it (`__se`); the entry is
/// the program itself. A dynamic-import candidate defers its body to
/// the `import()` — unless a static walk already ran it, when the
/// second answer is `false` and the candidate collects nothing
/// (§16.2.1.5.3: an evaluated module is not evaluated again). A walk
/// of an `import defer` group collects the body for the group's
/// evaluation the first time any walk reaches the module (a side-effect
/// walk is only ever the first: the request filter drops the others).
fn evaluation_role(
    injected_names: &mut HashMap<PathBuf, HashSet<String>>,
    target_path: &Path,
    entry_path: Option<&Path>,
    side_effect_only: bool,
    static_phase: bool,
    dyn_candidate: bool,
    deferred_group: bool,
) -> (bool, bool) {
    let ledger = injected_names.entry(target_path.to_path_buf()).or_default();
    if dyn_candidate {
        return (false, !ledger.contains("__eval"));
    }
    if deferred_group {
        let first =
            side_effect_only || (!ledger.contains("__se") && ledger.insert("__eval".into()));
        return (false, first);
    }
    let evaluate = static_phase
        && !side_effect_only
        && entry_path != Some(target_path)
        && !ledger.contains("__se")
        && ledger.insert("__eval".into());
    (evaluate, false)
}

/// §16.2.1 — a module's declaration is ONE binding however many
/// requests reach it. Each request re-parses the module and its census
/// may land the same declaration under another spelling (a mangle for a
/// namespace walk, an alias for a named one), so a later walk would
/// inject a second copy: `a === m.a` answered false, and an object
/// literal was evaluated twice. `pushed` is what one source statement
/// injected in this walk, `orig` its declaration's own name in the
/// module; the first spelling it ever landed under is remembered in
/// `landed`, and every later one binds to it by reference. That also
/// covers a function asked for under two spellings in one request.
/// Each `(later, first)` pair goes to `aliases` for
/// [`follow_aliases`].
pub(super) fn bind_repeat_decls(
    ast: &mut Ast,
    pushed: &mut [Stmt],
    orig: &str,
    landed: &mut HashMap<String, String>,
    aliases: &mut Vec<(String, String)>,
) {
    for s in pushed.iter_mut() {
        // `var` included: a second request of an `export var r = f()`
        // otherwise re-injected the declaration and ran `f` twice
        let name = match s {
            Stmt::FnDecl { name, .. }
            | Stmt::ClassDecl { name, .. }
            | Stmt::LetDecl { name, .. } => name.clone(),
            _ => continue,
        };
        let Some(first) = landed.get(orig) else {
            landed.insert(orig.to_string(), name);
            continue;
        };
        if *first == name {
            continue;
        }
        let init = ast.add_expr(crate::ast::Expr::Ident(first.clone()));
        aliases.push((name.clone(), first.clone()));
        *s = Stmt::LetDecl {
            mutable: false,
            name,
            type_ann: None,
            init,
            is_var: false,
        };
    }
}
