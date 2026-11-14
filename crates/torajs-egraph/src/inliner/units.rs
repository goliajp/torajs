//! The callees a direct call never splices whatever the budget.

use super::SkipReason;
use torajs_core::ssa::{FuncId, Function, InstKind, Module};

/// Whether `func` parks anywhere (an `InstKind::Suspend` in its body).
pub(super) fn suspends(func: &Function) -> bool {
    (func.blocks.iter().flat_map(|b| &b.insts)).any(|i| matches!(i.kind, InstKind::Suspend(..)))
}

/// Why a direct call of `callee_id` stays a call whatever the budget:
/// there is no body (or the body is a linked unit's), it parks, or it
/// is a unit kept whole on purpose.
pub(super) fn never_inlined(
    module: &Module,
    callee_id: FuncId,
    parks: &[bool],
) -> Option<SkipReason> {
    let callee = &module.funcs[callee_id.0 as usize];
    // a unit's function compiled in its place stands for the
    // declaration a program linking the unit holds
    if callee.is_declaration() || module.unit_code.contains(&callee_id) {
        Some(SkipReason::CalleeIsDeclaration)
    } else if parks[callee_id.0 as usize] {
        Some(SkipReason::Suspends)
    } else if callee.name == torajs_core::ast::CLASS_PROLOGUE_FN {
        Some(SkipReason::LinkJudgedUnit)
    } else if callee.name.starts_with(torajs_core::ssa::TAIL_COPY_PREFIX) {
        Some(SkipReason::TailUnit)
    } else if module.class_drop_fns.contains(&callee_id) {
        Some(SkipReason::ClassDropUnit)
    } else if torajs_core::ast::is_dyn_init_raise_fn(&callee.name) {
        Some(SkipReason::RaiseUnit)
    } else {
        None
    }
}
