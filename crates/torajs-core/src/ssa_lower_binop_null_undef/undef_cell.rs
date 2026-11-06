//! The immortal cell each slot type spells `undefined` with. Moved out
//! of [`super`].

use super::UNDEF_CELL_SYM;
use crate::ssa::{BinOp, BlockId, Function, IPred, InstKind, Operand, Type, ValueId};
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

/// An `any` value tested against the `undefined` box ([`undef_box_cell`]).
pub(crate) struct UndefBox {
    /// The box's bits.
    pub(crate) bits: Operand,
    /// The bits are the `undefined` box's.
    pub(crate) is_undef: Operand,
    /// The word of the slot's undefined cell.
    pub(crate) cell: Operand,
}

/// In block `b`: the `any` value `v` tested against the `undefined`
/// box, beside the word of the cell a `slot_ty` slot spells
/// `undefined` with; `None`, before anything is emitted, for a slot
/// that has no such cell. The callers taking an `any` value into a
/// pointer slot pick that word for the `undefined` box.
pub(crate) fn undef_box_cell(
    f: &mut Function,
    b: BlockId,
    slot_ty: Type,
    v: Operand,
) -> Option<UndefBox> {
    let sym = undef_cell_sym(slot_ty)?;
    let bits = f.append_inst(b, InstKind::PtrToInt(v), Type::I64, None);
    let undef = torajs_abi::nanbox::VALUE_UNDEFINED as i64;
    let is_undef = f.append_inst(
        b,
        InstKind::ICmp(IPred::Eq, Operand::Value(bits), Operand::ConstI64(undef)),
        Type::Bool,
        None,
    );
    let cell = f.append_inst(b, InstKind::GlobalRef(sym.to_string()), slot_ty, None);
    let cell = f.append_inst(b, InstKind::PtrToInt(Operand::Value(cell)), Type::I64, None);
    Some(UndefBox {
        bits: Operand::Value(bits),
        is_undef: Operand::Value(is_undef),
        cell: Operand::Value(cell),
    })
}

/// The pointer word of a slot of type `slot_ty` for an `any` value `v`
/// that unboxed to `raw`. The unbox kernel answers 0 for both `null` and
/// `undefined`; a slot that spells `undefined` with an undefined cell
/// takes that cell for the `undefined` box, as a typed call passing
/// `undefined` does, so `x === undefined`, `typeof` and a default's
/// guard in the body still see it. That holds whatever the parameter's
/// annotation admits: no annotation is checked at the `any` boundary,
/// and the body's member reads, calls and iteration throw on the cell
/// as they do on `null`. Branchless, in `b`.
pub(crate) fn undef_or_raw(
    f: &mut Function,
    b: BlockId,
    slot_ty: Type,
    v: Operand,
    raw: ValueId,
) -> Operand {
    let Some(u) = undef_box_cell(f, b, slot_ty, v) else {
        return Operand::Value(raw);
    };
    let pick = f.append_inst(b, InstKind::ZExtBoolToI64(u.is_undef), Type::I64, None);
    // `raw` is 0 exactly when the value is `undefined` or `null`
    let add = f.append_inst(
        b,
        InstKind::BinOp(BinOp::Mul, Operand::Value(pick), u.cell),
        Type::I64,
        None,
    );
    Operand::Value(f.append_inst(
        b,
        InstKind::BinOp(BinOp::Or, Operand::Value(raw), Operand::Value(add)),
        Type::I64,
        None,
    ))
}
