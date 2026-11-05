//! The per-ExprId marks of suspending bodies and optional calls that
//! ride a specialization clone.

use crate::ast::{Ast, ExprId};

/// An `await` read and the frame-settled return of a suspending body:
/// a clone that lost the first reads the awaited operand's `value`
/// field, one that lost the second returns the settle call's promise.
pub(crate) fn carry_awaits(owned_ast: &mut Ast, id_map: &[(ExprId, ExprId)]) {
    let marks: Vec<(ExprId, bool)> = (id_map.iter())
        .filter_map(|&(old, new)| {
            let read = owned_ast.await_value_reads.contains(&old);
            let ret = owned_ast.async_ssa.return_calls.contains(&old);
            (read || ret).then_some((new, read))
        })
        .collect();
    for (new, read) in marks {
        if read {
            owned_ast.await_value_reads.insert(new);
        } else {
            owned_ast.async_ssa.return_calls.insert(new);
        }
    }
}

/// `optchain_calls` / `paren_optchain_calls` — the guard of an optional
/// call `a?.m()` (§13.3.9): a clone that lost them lowers a plain call,
/// which throws on a nullish `a`. The base is a node under the call, so
/// the clone is guarded by the cloned base.
pub(super) fn carry_optchain(owned_ast: &mut Ast, id_map: &[(ExprId, ExprId)]) {
    let map: std::collections::HashMap<ExprId, ExprId> = id_map.iter().copied().collect();
    for &(old, new) in id_map {
        if let Some(base) = owned_ast.optchain_calls.get(&old).copied() {
            let base = map.get(&base).copied().unwrap_or(base);
            owned_ast.optchain_calls.insert(new, base);
        }
        if owned_ast.paren_optchain_calls.contains(&old) {
            owned_ast.paren_optchain_calls.insert(new);
        }
    }
}
