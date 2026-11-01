//! A later namespace import of a module whose namespace object
//! already exists reads that object.

use std::path::Path;

/// §16.2.1.10 GetModuleNamespace answers one object per module: a
/// later `import * as b` of a path whose namespace object already
/// exists under `a` reads that object by reference. Without this the
/// `__namespace` sentinel filters the request away and `b` is never
/// bound — a module importing its own namespace under a spelling the
/// deconflict pass moved (`__m<k>_ns`) failed to compile.
pub(super) fn share_repeat_namespace(
    target_path: &Path,
    namespace_alias: &mut Option<String>,
    st: &mut super::super::resolve_state::ResolveState,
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
