//! The width family's condition: a branch on a string's Latin-1 bit.

use torajs_core::ssa::{BinOp, Function, IPred, InstKind, Operand, Type, ValueId};

use super::defs::Defs;
use crate::null_check_fold::str_reads::STR_IS_LATIN1;

/// `and %h, IS_LATIN1`: the function may hold a width test.
pub(super) fn is_width_mask(kind: &InstKind) -> bool {
    matches!(
        kind,
        InstKind::BinOp(BinOp::And, _, Operand::ConstI64(STR_IS_LATIN1))
    )
}

/// `%c = icmp eq|ne %m, 0; %m = and %h, IS_LATIN1; %h = load i64 %s`
pub(super) fn is_width_test(func: &Function, defs: &Defs, c: ValueId) -> bool {
    let Some(InstKind::ICmp(IPred::Eq | IPred::Ne, Operand::Value(m), Operand::ConstI64(0))) =
        defs.kind(func, c)
    else {
        return false;
    };
    let Some(InstKind::BinOp(BinOp::And, Operand::Value(h), Operand::ConstI64(STR_IS_LATIN1))) =
        defs.kind(func, *m)
    else {
        return false;
    };
    matches!(defs.kind(func, *h), Some(InstKind::Load(Type::I64, _, 0)))
}
