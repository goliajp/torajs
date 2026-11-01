//! Which walk of a module runs its body, read before the walk starts.

use crate::ast::Stmt;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::super::default_binding;

/// What a walk is, read before it starts: whether it runs the module
/// body ([`evaluation_role`]), the namespace `default` field it owes
/// (§16.2.1.10 ns `default` field, and §16.2.1.5 the evaluating walk's
/// own `export default <expr>` — see `default_binding.rs`), and each
/// statement's declaration name before the census renames it — what
/// [`super::bind_repeat_decls`] keys on.
// the request fields plus the resolver state
#[allow(clippy::too_many_arguments)]
pub(in crate::modules) fn walk_roles(
    st: &mut super::super::resolve_state::ResolveState,
    entry_seed: &super::super::static_resolution::EntrySeed,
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
        .map(super::super::deconflict::top_value_decl_name)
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
