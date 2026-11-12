//! Which request the BFS loop walks next.

use std::collections::VecDeque;

use crate::modules::WorkItem;
use crate::modules::resolve_state::ResolveState;

/// The next request to walk: any named / default / namespace request
/// before any side-effect-only load, FIFO within each. A side-effect
/// walk mangles every decl whose spelling collides with a reserved
/// name, so a requested spelling that reached the same module later
/// would meet its own decl already renamed — the census's loud
/// reject — purely because of the order the clauses happened to
/// queue in. Evaluation order is the graph's (`ModuleGraph`), not
/// the walk's, so the reordering changes what gets a name, never
/// when a module runs.
pub(super) fn pop_next(work: &mut VecDeque<WorkItem>) -> Option<WorkItem> {
    let i = work.iter().position(|w| !w.side_effect_only).unwrap_or(0);
    work.remove(i)
}

/// [`pop_next`] over the entry's static closure first; the dynamic-
/// import candidates join the worklist only once it drains. Every
/// module walked while `ResolveState::static_phase` holds is statically reachable
/// from the entry, so its body runs at program start
/// (`repeat_request::evaluation_role`); one first met after that
/// belongs to an `import()` alone.
///
/// An `import defer` request met during the static phase is held back
/// (`defer_phase::admit`), and its walks drain before the candidates
/// join: a candidate of a module a deferred namespace reaches then finds
/// the module's body already waiting there.
pub(in crate::modules) fn pop_phased(
    st: &mut ResolveState,
    dyn_work: &mut VecDeque<WorkItem>,
) -> Option<WorkItem> {
    loop {
        if st.work.is_empty() {
            st.static_phase = false;
            st.work.append(&mut st.defer.held);
            if st.work.is_empty() {
                st.defer.candidates_joined |= !dyn_work.is_empty();
                st.work.append(dyn_work);
            }
        }
        let item = pop_next(&mut st.work)?;
        if let Some(item) = crate::modules::defer_phase::admit(st, item) {
            return Some(item);
        }
    }
}
