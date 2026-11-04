//! Which walk of a module runs its body, read before the walk starts.

use crate::ast::{Ast, Stmt};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::super::default_binding;
use super::super::dyn_body::Role;

/// What a walk is, read before it starts: whether it runs the module
/// body and where a body it defers goes (`dyn_body::evaluation_role`),
/// the namespace `default` field it owes (§16.2.1.10 ns `default`
/// field, and §16.2.1.5 the evaluating walk's own `export default
/// <expr>` — see `default_binding.rs`), and each statement's
/// declaration name before the census renames it — what
/// [`super::bind_repeat_decls`] keys on.
// the request fields plus the resolver state
#[allow(clippy::too_many_arguments)]
pub(in crate::modules) fn walk_roles(
    st: &mut super::super::resolve_state::ResolveState,
    ast: &Ast,
    entry_seed: &super::super::static_resolution::EntrySeed,
    target_path: &Path,
    lib_section: &[Stmt],
    namespace_alias: &Option<String>,
    default_alias: &mut Option<String>,
    side_effect_only: bool,
    ns_star_feed: bool,
) -> (Role, Option<String>, Vec<Option<String>>) {
    let dyn_alias = candidate_alias(st, entry_seed, namespace_alias, target_path);
    // a body an `import()` candidate already holds evaluates through its
    // eval fn, a deferred namespace's included (`defer_phase::land`)
    let held_by_dyn = st.defer.dyn_owned.contains_key(target_path);
    let deferred_group = st.defer.walking.is_some() && !held_by_dyn;
    let role = if ns_star_feed && poured_before(st, target_path, namespace_alias) {
        // the namespace-shaped walk before this pour ran or holds the body
        Role {
            evaluate: false,
            defer_body: false,
            collect: super::super::dyn_body::Collect::None,
        }
    } else {
        super::super::dyn_body::evaluation_role(
            st,
            ast,
            lib_section,
            target_path,
            entry_seed,
            side_effect_only,
            namespace_alias,
            deferred_group,
        )
    };
    let (evaluate, defer_body) = (role.evaluate, role.defer_body);
    if let Some(alias) = dyn_alias.filter(|_| defer_body) {
        st.defer
            .dyn_owned
            .insert(target_path.to_path_buf(), alias.clone());
    }
    let repeat_default_field = default_binding::settle_walk_default(
        lib_section,
        namespace_alias,
        default_alias,
        &mut st.default_bound_as,
        target_path,
        ns_star_feed,
        evaluate,
    );
    let orig_names: Vec<Option<String>> = (lib_section.iter().enumerate())
        .map(|(i, s)| repeat_key(ast, i, s))
        .collect();
    (role, repeat_default_field, orig_names)
}

/// What identifies a statement's declaration across the walks of one
/// module. Each walk parses the module again, and the names the
/// parser mints for a destructuring's temporaries (`__destr_src_<n>`,
/// `__dv_<n>`) carry a counter that differs every time, so a minted
/// name is keyed by the statement's position instead, which the same
/// text parses to every time. Keyed by its name, a later walk's copy of
/// the temporary never matched the first, and its initializer ran
/// again. Nothing looks a minted name up in `landed` by that name.
fn repeat_key(ast: &Ast, at: usize, s: &Stmt) -> Option<String> {
    use crate::ast::source_dunder_idents::is_program_binding;
    let name = super::super::deconflict::top_value_decl_name(s)?;
    Some(if is_program_binding(ast, &name) {
        name
    } else {
        format!("\u{1}{at}")
    })
}

/// Whether a namespace walk of `target_path` came before this pour:
/// m's own namespace import, or a pour of m into an importer other
/// than `alias`.
fn poured_before(
    st: &super::super::resolve_state::ResolveState,
    target_path: &Path,
    alias: &Option<String>,
) -> bool {
    let own = alias.as_ref().map(|a| format!("__star\u{1}{a}"));
    st.injected_names.get(target_path).is_some_and(|l| {
        l.iter().any(|k| {
            k == "__namespace" || (k.starts_with("__star\u{1}") && Some(k) != own.as_ref())
        })
    })
}

/// The `import()` candidate whose body a walk collects: the one whose
/// namespace alias the walk carries. With the switch on
/// (`dyn_body::DynBodies::enabled`) only the candidate's own module's
/// walk is that: a module its `export *` reaches under the alias is
/// one of its own, evaluated by its own function before the
/// candidate's (§16.2.1.5.3 InnerModuleEvaluation), so another
/// candidate whose graph reaches it runs it too; with it off the
/// candidate collects it, as the build before the import-time bodies.
pub(in crate::modules) fn candidate_alias<'a>(
    st: &super::super::resolve_state::ResolveState,
    entry_seed: &super::super::static_resolution::EntrySeed,
    namespace_alias: &'a Option<String>,
    target_path: &Path,
) -> Option<&'a String> {
    let on = st.dyn_bodies.enabled();
    namespace_alias.as_ref().filter(|a| {
        (entry_seed.dyn_roots.iter()).any(|(p, n)| n == *a && (!on || p == target_path))
    })
}

/// §16.2.1.5 — which walk runs a module's body. The first request of
/// the entry's static closure to reach it does (`__eval` joins the
/// path's ledger, and a later side-effect request filters to
/// nothing); a side-effect walk already ran it (`__se`); the entry is
/// the program itself. A dynamic-import candidate defers its body to
/// the `import()` — unless a static walk already ran it, when the
/// second answer is `false` and the candidate collects nothing
/// (§16.2.1.5.3: an evaluated module is not evaluated again). A walk
/// of an `import defer` group collects the body for the module's own
/// evaluation the first time any walk reaches it (a side-effect
/// walk is only ever the first: the request filter drops the others).
pub(in crate::modules) fn evaluation_role(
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
