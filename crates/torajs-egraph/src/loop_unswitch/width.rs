//! The width family's condition: a branch on a string's Latin-1 bit,
//! or on a closure's receiver-first bit.
//!
//! A higher-order lane whose callback it cannot resolve statically
//! reads the cell's receiver-first bit once, ahead of its loop, and
//! each step calls the native entry or, for a cell that takes a
//! receiver, the boxed kernel. The callback is the same at every step,
//! so the copy that knows the answer runs the step with no test.

use torajs_core::ssa::{BinOp, Function, IPred, InstKind, Operand, Type, ValueId};

use super::defs::Defs;
use crate::null_check_fold::str_reads::STR_IS_LATIN1;

/// The receiver-first bit of a closure cell's header word.
const CLOSURE_RECV_FIRST: i64 = (torajs_abi::FLAG_CLOSURE_RECV_FIRST as i64) << 48;

/// `and %h, IS_LATIN1` or `and %h, RECV_FIRST`: the function may hold
/// a test of either.
pub(super) fn is_width_mask(kind: &InstKind) -> bool {
    matches!(
        kind,
        InstKind::BinOp(
            BinOp::And,
            _,
            Operand::ConstI64(STR_IS_LATIN1 | CLOSURE_RECV_FIRST)
        )
    )
}

/// `%c = icmp eq|ne %m, 0; %m = and %h, IS_LATIN1; %h = load i64 %s`,
/// or the same on a closure cell's receiver-first bit.
pub(super) fn is_width_test(func: &Function, defs: &Defs, c: ValueId) -> bool {
    width_test_mask(func, defs, c).is_some()
}

/// A receiver-first test: a loop deciding only these may sit in another
/// loop and may be of any size (`plan_function`).
pub(super) fn is_recv_test(func: &Function, defs: &Defs, c: ValueId) -> bool {
    width_test_mask(func, defs, c) == Some(CLOSURE_RECV_FIRST)
}

fn width_test_mask(func: &Function, defs: &Defs, c: ValueId) -> Option<i64> {
    let Some(InstKind::ICmp(IPred::Eq | IPred::Ne, Operand::Value(m), Operand::ConstI64(0))) =
        defs.kind(func, c)
    else {
        return None;
    };
    let Some(InstKind::BinOp(BinOp::And, Operand::Value(h), Operand::ConstI64(k))) =
        defs.kind(func, *m)
    else {
        return None;
    };
    let Some(InstKind::Load(Type::I64, base, 0)) = defs.kind(func, *h) else {
        return None;
    };
    match *k {
        STR_IS_LATIN1 => Some(*k),
        CLOSURE_RECV_FIRST => match base {
            Operand::Value(cell) => {
                matches!(func.value_type(*cell), Type::Closure(_)).then_some(*k)
            }
            _ => None,
        },
        _ => None,
    }
}
