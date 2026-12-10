//! The class-touched probe: a class's slot in the class-touched table,
//! raised only once a user write reached a class prototype.

use crate::ssa::{BinOp, GlobalTarget, IPred, InstKind, Operand, RuntimeStatic};

use super::defs::{Defs, value_def};

/// `icmp ne (and (load (global_ref CLASS_TOUCHED) +off), K), 0`: a
/// class's slot in the class-touched table, raised only once a user
/// write reached a class prototype.
pub(super) fn is_class_touched_probe(cond: &InstKind, defs: &Defs) -> bool {
    let InstKind::ICmp(IPred::Ne, masked, Operand::ConstI32(0)) = cond else {
        return false;
    };
    let Some(InstKind::BinOp(BinOp::And, word, Operand::ConstI32(_))) = value_def(masked, defs)
    else {
        return false;
    };
    let Some(InstKind::Load(_, table, _)) = value_def(word, defs) else {
        return false;
    };
    matches!(
        value_def(table, defs),
        Some(InstKind::GlobalRef(GlobalTarget::Runtime(
            RuntimeStatic::ClassTouched
        )))
    )
}
