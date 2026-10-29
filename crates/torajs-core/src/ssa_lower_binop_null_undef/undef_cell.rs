//! The immortal cell each slot type spells `undefined` with. Moved out
//! of [`super`].

use super::UNDEF_CELL_SYM;
use crate::ssa::Type;
use crate::ssa_lower_intrinsics_str_b::STR_UNDEF_CELL_SYM;
use crate::ssa_lower_intrinsics_substr::SUBSTR_UNDEF_CELL_SYM;

/// The immortal cell a slot of type `slot_ty` spells `undefined` with;
/// `None` for a slot that has none.
pub(crate) fn undef_cell_sym(slot_ty: Type) -> Option<&'static str> {
    Some(match slot_ty {
        Type::Str => STR_UNDEF_CELL_SYM,
        Type::Substr => SUBSTR_UNDEF_CELL_SYM,
        // A bare function slot spells undefined as a closure slot
        // does, so the two cross into each other unchanged: the
        // default of an optional `F` parameter is built for the
        // closure slot and lands in whichever one the parameter is.
        // The slot is Copy and the cell immortal, so no rc traffic.
        Type::FnSig(_) => UNDEF_CELL_SYM,
        // RFC 20260710 C2b — refcounted pointer slots take the
        // generic Tag::Undefined cell: the drop stations guard
        // on it (nullish, not just NULL), strict-eq compares
        // the address, print/JSON probe identity, and the any
        // boundary re-encodes it as ANY_UNDEF.
        t if t.spells_undef_with_generic_cell() => UNDEF_CELL_SYM,
        _ => return None,
    })
}
