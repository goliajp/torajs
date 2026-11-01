//! The callees a direct call never splices whatever the budget.

use super::SkipReason;
use torajs_core::ssa::{FuncId, Function, InstKind, Module};

/// Whether `func` parks anywhere (an `InstKind::Suspend` in its body).
pub(super) fn suspends(func: &Function) -> bool {
    (func.blocks.iter().flat_map(|b| &b.insts)).any(|i| matches!(i.kind, InstKind::Suspend(..)))
}

/// Why a direct call of `callee_id` stays a call whatever the budget:
/// there is no body, it parks, or it is a unit kept whole on purpose.
pub(super) fn never_inlined(
    module: &Module,
    callee_id: FuncId,
    parks: &[bool],
) -> Option<SkipReason> {
    let callee = &module.funcs[callee_id.0 as usize];
    if callee.is_declaration() {
        Some(SkipReason::CalleeIsDeclaration)
    } else if parks[callee_id.0 as usize] {
        Some(SkipReason::Suspends)
    } else if callee.name == torajs_core::ast::CLASS_PROLOGUE_FN {
        Some(SkipReason::LinkJudgedUnit)
    } else if callee.name.starts_with(torajs_core::ssa::TAIL_COPY_PREFIX) {
        Some(SkipReason::TailUnit)
    } else if module.class_drop_fns.contains(&callee_id) {
        Some(SkipReason::ClassDropUnit)
    } else if callee.name.starts_with(torajs_core::ast::DYN_INIT_RAISE_FN) {
        Some(SkipReason::RaiseUnit)
    } else {
        None
    }
}
