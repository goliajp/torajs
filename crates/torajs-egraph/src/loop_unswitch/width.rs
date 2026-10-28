//! The width family's condition: a branch on a string's Latin-1 bit.

use crate::id_hash::HashMap;

use torajs_core::ssa::{BinOp, Function, IPred, InstKind, Operand, Type, ValueId};

use crate::null_check_fold::str_reads::STR_IS_LATIN1;

/// Some compare of the function is a string's Latin-1 bit test.
pub(super) fn has_width_test(func: &Function) -> bool {
    func.blocks.iter().any(|b| {
        b.insts.iter().any(|i| {
            matches!(
                i.kind,
                InstKind::BinOp(BinOp::And, _, Operand::ConstI64(STR_IS_LATIN1))
            )
        })
    })
}

/// `%c = icmp eq|ne %m, 0; %m = and %h, IS_LATIN1; %h = load i64 %s`
pub(super) fn is_width_test(c: ValueId, defs: &HashMap<ValueId, &InstKind>) -> bool {
    let Some(InstKind::ICmp(IPred::Eq | IPred::Ne, Operand::Value(m), Operand::ConstI64(0))) =
        defs.get(&c)
    else {
        return false;
    };
    let Some(InstKind::BinOp(BinOp::And, Operand::Value(h), Operand::ConstI64(STR_IS_LATIN1))) =
        defs.get(m)
    else {
        return false;
    };
    matches!(defs.get(h), Some(InstKind::Load(Type::I64, _, 0)))
}
