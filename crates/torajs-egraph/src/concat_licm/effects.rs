//! What a hoisted header may hold in front of its concats.

use torajs_core::ssa::{FuncId, Function, InstKind};

use crate::optimize::is_pure;

/// Whether some block opens with effect-free instructions and then a
/// concat into a value: the shape every hoisted header has, so a
/// function without one is not analyzed.
pub(super) fn opens_with_concat(func: &Function, borrowing: &[FuncId]) -> bool {
    func.blocks.iter().any(|b| {
        for inst in &b.insts {
            match (&inst.kind, inst.result) {
                (InstKind::Call(fid, _), Some(_)) if borrowing.contains(fid) => return true,
                (kind, _) if effect_free(kind) => {}
                _ => return false,
            }
        }
        false
    })
}

/// Nothing the program can observe: no store, no call, no release.
pub(super) fn effect_free(kind: &InstKind) -> bool {
    is_pure(kind)
        || matches!(
            kind,
            InstKind::Load(..)
                | InstKind::LoadDyn(..)
                | InstKind::LoadDynScaled8(..)
                | InstKind::LoadU8Dyn(..)
                | InstKind::LoadU16Dyn(..)
                | InstKind::GlobalRef(_)
                | InstKind::StaticStrRef(_)
                | InstKind::Copy(..)
                | InstKind::RcInc(_)
                | InstKind::RcIncAny(_)
        )
}
